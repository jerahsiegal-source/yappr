//! Microphone and speaker capture (ports of yappr/audio.py `MicRecorder`, yappr/meeting.py `Capture`,
//! `FileCapture`, `default_devices_signature`, and settings_ui.input_devices).
//!
//! Capture uses WASAPI shared mode through raw COM. The mic stream is open only while recording, so
//! Windows shows the mic-in-use icon only then. Audio stays in memory as 16 kHz mono f32.
//!
//! `find_cut` and `Resampler` are private exact ports kept here until yappr-core::dsp lands; the app
//! should switch to the core versions then (same maths).
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use crossbeam_channel::bounded;
use parking_lot::Mutex;
use windows::core::GUID;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, waveInGetDevCapsW, waveInGetNumDevs, EDataFlow,
    IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    DEVICE_STATE_ACTIVE, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVEINCAPSW,
};
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};

pub const SR: usize = 16_000;
/// 100 ms.
pub const BLOCK: usize = 1600;

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len() as f64).sqrt() as f32
}

/// numpy.percentile(x, q) with linear interpolation.
fn percentile(mut v: Vec<f32>, q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let pos = (v.len() - 1) as f64 * q / 100.0;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(v.len() - 1);
    let frac = pos - lo as f64;
    v[lo] as f64 + (v[hi] as f64 - v[lo] as f64) * frac
}

/// Port of audio.find_cut: a sample index in the middle of a real pause near the end of `audio`,
/// or None. Only cuts after `min_len` samples; looks for runs of quiet 50 ms windows lasting at least
/// `min_pause_s` in the last `search_s` seconds, picks the longest, and cuts in its middle.
pub(crate) fn find_cut(
    audio: &[f32],
    min_len: usize,
    search_s: f64,
    min_pause_s: f64,
    silence: Option<f64>,
) -> Option<usize> {
    let n = audio.len();
    let hop = SR / 20;
    if n < min_len + hop {
        return None;
    }
    let start = (min_len as i64 - (min_pause_s * SR as f64) as i64 / 2)
        .max(n as i64 - (search_s * SR as f64) as i64);
    let start = start.max(0) as usize;
    let mut levels: Vec<(f64, usize)> = Vec::new();
    let mut i = start;
    while i + hop <= n {
        levels.push((rms(&audio[i..i + hop]) as f64, i));
        i += hop;
    }
    if levels.is_empty() {
        return None;
    }
    let threshold = match silence {
        Some(s) => s,
        None => {
            let loud = percentile(audio.iter().step_by(4).map(|v| v.abs()).collect(), 95.0);
            0.004f64.max(0.12 * loud)
        }
    };
    let mut best: Option<Vec<usize>> = None;
    let mut run: Vec<usize> = Vec::new();
    levels.push((1e9, n));
    for (lv, i) in levels {
        if lv <= threshold {
            run.push(i);
            continue;
        }
        if !run.is_empty()
            && (run.len() * hop) as f64 >= min_pause_s * SR as f64
            && best.as_ref().is_none_or(|b| run.len() > b.len())
        {
            best = Some(std::mem::take(&mut run));
        }
        run.clear();
    }
    let best = best?;
    let cut = (best[0] + best[best.len() - 1] + hop) / 2;
    (cut >= min_len / 2).then_some(cut)
}

// ------------------------------------------------------------------ resampling

/// Port of meeting.Resampler: streaming 63-tap windowed-sinc low-pass + linear interpolation to 16 kHz.
pub struct Resampler {
    ratio: f64,
    passthrough: bool,
    h: Vec<f32>,
    hist: Vec<f32>,
    buf: Vec<f32>,
    t: f64,
}

impl Resampler {
    pub fn new(rate: u32) -> Self {
        Self::with(rate, SR as u32, 63)
    }

    pub fn with(rate: u32, out: u32, taps: usize) -> Self {
        use std::f64::consts::PI;
        let fc = 0.45 * out as f64 / rate as f64;
        let m = taps as f64;
        let h: Vec<f64> = (0..taps)
            .map(|i| {
                let n = i as f64 - (m - 1.0) / 2.0;
                let x = 2.0 * fc * n;
                let sinc = if x == 0.0 {
                    1.0
                } else {
                    (PI * x).sin() / (PI * x)
                };
                let hamming = if taps == 1 {
                    1.0
                } else {
                    0.54 - 0.46 * (2.0 * PI * i as f64 / (m - 1.0)).cos()
                };
                sinc * hamming
            })
            .collect();
        let sum: f64 = h.iter().sum();
        Self {
            ratio: rate as f64 / out as f64,
            passthrough: rate == out,
            h: h.iter().map(|v| (v / sum) as f32).collect(),
            hist: vec![0.0; taps - 1],
            buf: Vec::new(),
            t: 0.0,
        }
    }

    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        if self.passthrough {
            return x.to_vec();
        }
        let k = self.h.len();
        let mut xx = std::mem::take(&mut self.hist);
        xx.extend_from_slice(x);
        // np.convolve(xx, h, "valid")
        if xx.len() >= k {
            for j in 0..=(xx.len() - k) {
                let mut acc = 0.0f32;
                for (q, hv) in self.h.iter().enumerate() {
                    acc += hv * xx[j + k - 1 - q];
                }
                self.buf.push(acc);
            }
        }
        self.hist = xx[xx.len().saturating_sub(k - 1)..].to_vec();
        if self.buf.is_empty() {
            return Vec::new();
        }
        let last = (self.buf.len() - 1) as f64;
        if last < self.t {
            return Vec::new();
        }
        let n_out = ((last - self.t) / self.ratio).floor() as usize + 1;
        let mut out = Vec::with_capacity(n_out);
        let mut pos = self.t;
        for i in 0..n_out {
            pos = self.t + i as f64 * self.ratio;
            let i0 = pos.floor() as usize;
            let v = if i0 + 1 < self.buf.len() {
                let f = pos - i0 as f64;
                self.buf[i0] as f64 + (self.buf[i0 + 1] as f64 - self.buf[i0] as f64) * f
            } else {
                self.buf[self.buf.len() - 1] as f64
            };
            out.push(v as f32);
        }
        let nt = pos + self.ratio;
        let drop = nt.floor() as usize;
        self.buf.drain(..drop.min(self.buf.len()));
        self.t = nt - drop as f64;
        out
    }
}

// ------------------------------------------------------------------ COM + devices

struct ComInit(bool);
impl ComInit {
    fn new() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for ComInit {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

fn enumerator() -> anyhow::Result<IMMDeviceEnumerator> {
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?)
}

fn device_name(d: &IMMDevice) -> String {
    unsafe {
        d.OpenPropertyStore(STGM_READ)
            .and_then(|s| s.GetValue(&PKEY_Device_FriendlyName))
    }
    .map(|v| v.to_string())
    .unwrap_or_default()
}

fn device_id(d: &IMMDevice) -> Option<String> {
    unsafe {
        let p = d.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Active endpoints of one direction: (friendly name, device).
fn endpoints(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<(String, IMMDevice)> {
    let mut out = Vec::new();
    unsafe {
        if let Ok(c) = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) {
            for i in 0..c.GetCount().unwrap_or(0) {
                if let Ok(d) = c.Item(i) {
                    out.push((device_name(&d), d));
                }
            }
        }
    }
    out
}

/// Friendly names of the active microphones (WASAPI endpoints).
pub fn capture_endpoint_names() -> Vec<String> {
    let _com = ComInit::new();
    enumerator()
        .map(|e| {
            endpoints(&e, eCapture)
                .into_iter()
                .map(|(n, _)| n)
                .collect()
        })
        .unwrap_or_default()
}

/// The name part of a saved device ("Microphone (Realtek(R) Audio), MME" -> "Microphone (Realtek(R) Audio)"),
/// as meeting.Capture did: up to the first comma, trimmed.
pub fn saved_device_name(saved: &str) -> String {
    saved.split(',').next().unwrap_or("").trim().to_string()
}

/// Pick the endpoint for a saved mic name: the first whose friendly name starts with the saved
/// name's first 31 characters (MME truncates names to 31). None = use the default.
pub(crate) fn match_mic<'a, T>(saved: &str, devices: &'a [(String, T)]) -> Option<&'a (String, T)> {
    let name = saved_device_name(saved);
    if name.is_empty() {
        return None;
    }
    let prefix: String = name.chars().take(31).collect();
    let lower = prefix.to_lowercase();
    devices
        .iter()
        .find(|(n, _)| n.starts_with(&prefix))
        .or_else(|| {
            devices
                .iter()
                .find(|(n, _)| n.to_lowercase().starts_with(&lower))
        })
}

fn is_another_mic(saved: &str, used: &str) -> bool {
    // "Microsoft Sound Mapper" is MME's name for the default
    !saved_device_name(saved).is_empty() && !saved.starts_with("Microsoft Sound Mapper") && match_mic(saved, &[(used.to_string(), ())]).is_none()
}

/// Microphones, named the way the Python app saved them ("<name>, MME", names as MME reports them,
/// i.e. at most 31 characters), sorted and de-duplicated, so existing settings keep working.
pub fn input_devices() -> Vec<String> {
    let n = unsafe { waveInGetNumDevs() };
    let mut names: Vec<String> = Vec::new();
    if n > 0 {
        names.push("Microsoft Sound Mapper - Input, MME".into()); // PortAudio lists the mapper too
    }
    for i in 0..n {
        let mut caps = WAVEINCAPSW::default();
        if unsafe {
            waveInGetDevCapsW(
                i as usize,
                &mut caps,
                std::mem::size_of::<WAVEINCAPSW>() as u32,
            )
        } == 0
        {
            let raw = caps.szPname;
            let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
            names.push(format!("{}, MME", String::from_utf16_lossy(&raw[..end])));
        }
    }
    names.sort();
    names.dedup();
    names
}

/// Identity of Windows' current default playback and recording devices (endpoint ids). Used to
/// notice a mid-call switch (headset plugged in, Bluetooth connecting) so capture can follow it.
pub fn default_devices_signature() -> anyhow::Result<(Option<String>, Option<String>)> {
    let _com = ComInit::new();
    let e = enumerator()?;
    let id = |flow| {
        unsafe { e.GetDefaultAudioEndpoint(flow, eConsole) }
            .ok()
            .and_then(|d| device_id(&d))
    };
    Ok((id(eRender), id(eCapture)))
}

// ------------------------------------------------------------------ WASAPI stream

#[derive(Clone)]
enum Source {
    /// A capture endpoint: the saved mic name ("" = default).
    Mic(String),
    /// Loopback of the default render device.
    Loopback,
}

/// One running WASAPI capture on its own thread. The sink gets mono f32 at the device rate.
struct Stream {
    stop: Arc<AtomicBool>,
    healthy: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    name: String,
}

#[derive(Clone, Copy)]
enum SampleKind {
    F32,
    I16,
    I24,
    I32,
}

struct Format {
    rate: u32,
    channels: usize,
    kind: SampleKind,
    block_align: usize,
}

unsafe fn parse_format(p: *const WAVEFORMATEX) -> anyhow::Result<Format> {
    let f = std::ptr::read_unaligned(p);
    let tag = f.wFormatTag as u32;
    let bits = f.wBitsPerSample;
    let float = if tag == WAVE_FORMAT_EXTENSIBLE {
        let x = std::ptr::read_unaligned(p as *const WAVEFORMATEXTENSIBLE);
        let sub: GUID = x.SubFormat;
        sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
    } else {
        tag == WAVE_FORMAT_IEEE_FLOAT
    };
    let kind = match (float, bits) {
        (true, 32) => SampleKind::F32,
        (false, 16) => SampleKind::I16,
        (false, 24) => SampleKind::I24,
        (false, 32) => SampleKind::I32,
        _ => anyhow::bail!("unsupported capture format ({bits}-bit, float={float})"),
    };
    let (rate, channels, block_align) = (
        f.nSamplesPerSec,
        f.nChannels.max(1) as usize,
        f.nBlockAlign as usize,
    );
    Ok(Format {
        rate,
        channels,
        kind,
        block_align,
    })
}

fn to_mono(data: &[u8], frames: usize, f: &Format, out: &mut Vec<f32>) {
    let bps = f.block_align / f.channels;
    out.clear();
    for fr in 0..frames {
        let mut acc = 0.0f32;
        for c in 0..f.channels {
            let o = fr * f.block_align + c * bps;
            let b = &data[o..o + bps];
            acc += match f.kind {
                SampleKind::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                SampleKind::I16 => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
                SampleKind::I24 => {
                    (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0
                }
                SampleKind::I32 => {
                    i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0
                }
            };
        }
        out.push(acc / f.channels as f32);
    }
}

type RawSink = Box<dyn FnMut(&[f32], u32) + Send>;

fn open_client(
    source: &Source,
) -> anyhow::Result<(String, IAudioClient, IAudioCaptureClient, Format)> {
    let e = enumerator()?;
    let (name, dev) = match source {
        Source::Loopback => {
            let d = unsafe { e.GetDefaultAudioEndpoint(eRender, eConsole) }?;
            (device_name(&d), d)
        }
        Source::Mic(saved) => {
            let all = endpoints(&e, eCapture);
            match match_mic(saved, &all) {
                Some((n, d)) => (n.clone(), d.clone()),
                None => {
                    if !saved_device_name(saved).is_empty() {
                        log::info!("saved microphone not found; using the default");
                    }
                    let d = unsafe { e.GetDefaultAudioEndpoint(eCapture, eConsole) }?;
                    (device_name(&d), d)
                }
            }
        }
    };
    unsafe {
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        let pf = client.GetMixFormat()?;
        let fmt = parse_format(pf);
        let flags = if matches!(source, Source::Loopback) {
            AUDCLNT_STREAMFLAGS_LOOPBACK
        } else {
            0
        };
        // 200 ms shared-mode buffer, drained every 10 ms
        let init = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, pf, None);
        CoTaskMemFree(Some(pf as *const _));
        let fmt = fmt?;
        init?;
        let cap: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        Ok((name, client, cap, fmt))
    }
}

fn pump(
    cap: &IAudioCaptureClient,
    fmt: &Format,
    stop: &AtomicBool,
    sink: &mut RawSink,
) -> anyhow::Result<()> {
    let mut mono = Vec::new();
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(10));
        loop {
            let n = unsafe { cap.GetNextPacketSize() }?;
            if n == 0 {
                break;
            }
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut::<u8>(), 0u32, 0u32);
            unsafe { cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }?;
            let frames_us = frames as usize;
            if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                mono.clear();
                mono.resize(frames_us, 0.0);
            } else {
                let bytes =
                    unsafe { std::slice::from_raw_parts(data, frames_us * fmt.block_align) };
                to_mono(bytes, frames_us, fmt, &mut mono);
            }
            let _ = unsafe { cap.ReleaseBuffer(frames) };
            sink(&mono, fmt.rate);
        }
    }
    Ok(())
}

impl Stream {
    fn open(source: Source, mut sink: RawSink) -> anyhow::Result<Stream> {
        let stop = Arc::new(AtomicBool::new(false));
        let healthy = Arc::new(AtomicBool::new(true));
        let (ready_tx, ready_rx) = bounded::<Result<String, String>>(1);
        let (st, he) = (stop.clone(), healthy.clone());
        let label = if matches!(source, Source::Loopback) {
            "loopback-capture"
        } else {
            "mic-capture"
        };
        let thread = std::thread::Builder::new()
            .name(label.into())
            .spawn(move || {
                let _com = ComInit::new();
                let (client, cap, fmt) = match open_client(&source) {
                    Ok((name, client, cap, fmt)) => {
                        let _ = ready_tx.send(Ok(name));
                        (client, cap, fmt)
                    }
                    Err(e) => {
                        he.store(false, Ordering::SeqCst);
                        let _ = ready_tx.send(Err(e.to_string()));
                        return;
                    }
                };
                if let Err(e) = pump(&cap, &fmt, &st, &mut sink) {
                    log::warn!("audio capture stopped: {e}");
                    he.store(false, Ordering::SeqCst);
                }
                unsafe {
                    let _ = client.Stop();
                }
            })?;
        match ready_rx.recv() {
            Ok(Ok(name)) => Ok(Stream {
                stop,
                healthy,
                thread: Some(thread),
                name,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                anyhow::bail!("could not open audio device: {e}")
            }
            Err(_) => anyhow::bail!("audio capture thread ended"),
        }
    }

    fn healthy(&self) -> bool {
        self.healthy.load(Ordering::SeqCst)
            && self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    fn close(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.close();
    }
}

/// Feeds a stream's device-rate audio through a `Resampler` (created at the first block) into `out`.
fn resampling_sink(mut out: impl FnMut(Vec<f32>) + Send + 'static) -> RawSink {
    let mut rs: Option<Resampler> = None;
    Box::new(move |x, rate| {
        let r = rs.get_or_insert_with(|| Resampler::new(rate));
        let y = r.process(x);
        if !y.is_empty() {
            out(y);
        }
    })
}

// ------------------------------------------------------------------ dictation recorder

type LevelFn = Box<dyn Fn(f32) + Send + Sync>;
type SegmentFn = Box<dyn Fn(Vec<f32>) + Send + Sync>;

#[derive(Default)]
struct RecState {
    n: usize,
    /// Whole dictation (a few MB per minute).
    all: Vec<f32>,
    /// Audio not yet handed to on_segment.
    pending: Vec<f32>,
}

struct RecInner {
    on_level: LevelFn,
    on_segment: SegmentFn,
    segment_min: usize,
    state: Mutex<RecState>,
    running: AtomicBool,
}

impl RecInner {
    fn push(&self, block: &[f32]) {
        if !self.running.load(Ordering::SeqCst) {
            return;
        }
        (self.on_level)(rms(block));
        let mut seg = None;
        {
            let mut s = self.state.lock();
            s.n += block.len();
            s.all.extend_from_slice(block);
            s.pending.extend_from_slice(block);
            if s.pending.len() >= self.segment_min {
                let mut cut = find_cut(&s.pending, self.segment_min, 2.5, 0.6, None);
                if cut.is_none() && s.pending.len() > 4 * self.segment_min {
                    cut = Some(s.pending.len()); // very long breathless run: cut anyway
                }
                if let Some(cut) = cut {
                    let rest = s.pending.split_off(cut);
                    seg = Some(std::mem::replace(&mut s.pending, rest));
                }
            }
        }
        if let Some(seg) = seg {
            (self.on_segment)(seg);
        }
    }

    /// Test hook: play a 16 kHz WAV in real time as if it were the microphone, then silence.
    fn fake_feed(&self, audio: Vec<f32>) {
        let t0 = crate::monotonic();
        let mut i = 0;
        while i < audio.len() {
            if !self.running.load(Ordering::SeqCst) {
                return;
            }
            self.push(&audio[i..(i + BLOCK).min(audio.len())]);
            crate::sleep_s(t0 + (i + BLOCK) as f64 / SR as f64 - crate::monotonic());
            i += BLOCK;
        }
        let zeros = vec![0.0f32; BLOCK];
        while self.running.load(Ordering::SeqCst) {
            self.push(&zeros);
            crate::sleep_s(BLOCK as f64 / SR as f64);
        }
    }
}

/// Mono f32 samples of a WAV file (channels averaged), read a block at a time.
struct WavBlocks {
    r: hound::WavReader<std::io::BufReader<std::fs::File>>,
}

impl WavBlocks {
    fn open(path: &Path) -> anyhow::Result<Self> {
        Ok(Self { r: hound::WavReader::open(path)? })
    }

    /// Length in samples per channel.
    fn len(&self) -> usize {
        self.r.duration() as usize
    }

    /// The next `n` samples; fewer (or none) at the end.
    fn next(&mut self, n: usize) -> anyhow::Result<Vec<f32>> {
        let spec = self.r.spec();
        let ch = spec.channels.max(1) as usize;
        let raw: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => self.r.samples::<f32>().take(n * ch).collect::<Result<_, _>>()?,
            hound::SampleFormat::Int => {
                let scale = (1i64 << (spec.bits_per_sample - 1)) as f32;
                self.r.samples::<i32>().take(n * ch).map(|s| s.map(|v| v as f32 / scale)).collect::<Result<_, _>>()?
            }
        };
        Ok(raw.chunks(ch).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect())
    }
}

/// Mono f32 samples of a whole WAV file (channels averaged) and its rate.
pub fn read_wav(path: &Path) -> anyhow::Result<(Vec<f32>, u32)> {
    let mut w = WavBlocks::open(path)?;
    let n = w.len();
    Ok((w.next(n)?, w.r.spec().sample_rate))
}

/// Records one dictation at a time (port of audio.MicRecorder).
///
/// While recording, completed phrases (split at pauses) are handed to `on_segment` so they can be
/// transcribed before the user stops talking; at stop, only the tail is left. Audio arrives in 100 ms
/// blocks of 16 kHz mono f32; `on_level` gets each block's RMS (and 0.0 at stop). Callbacks run on the
/// capture thread.
pub struct MicRecorder {
    inner: Arc<RecInner>,
    device: Mutex<Option<String>>,
    stream: Mutex<Option<Stream>>,
    fake: Mutex<Option<JoinHandle<()>>>,
    started_at: Mutex<f64>,
}

impl MicRecorder {
    /// `device`: the saved microphone ("Name, MME" style; None or "" = system default).
    pub fn new(
        on_level: impl Fn(f32) + Send + Sync + 'static,
        on_segment: impl Fn(Vec<f32>) + Send + Sync + 'static,
        device: Option<String>,
        segment_min_s: f64,
    ) -> Self {
        Self {
            inner: Arc::new(RecInner {
                on_level: Box::new(on_level),
                on_segment: Box::new(on_segment),
                segment_min: (segment_min_s * SR as f64) as usize,
                state: Mutex::new(RecState::default()),
                running: AtomicBool::new(false),
            }),
            device: Mutex::new(device.filter(|d| !d.is_empty())),
            stream: Mutex::new(None),
            fake: Mutex::new(None),
            started_at: Mutex::new(0.0),
        }
    }

    pub fn set_device(&self, device: Option<String>) {
        *self.device.lock() = device.filter(|d| !d.is_empty());
    }

    pub fn device(&self) -> Option<String> {
        self.device.lock().clone()
    }

    /// The microphone chosen in Settings isn't there, so this recording uses another one.
    pub fn using_another_mic(&self) -> bool {
        let saved = self.device().unwrap_or_default();
        self.stream.lock().as_ref().is_some_and(|s| is_another_mic(&saved, &s.name))
    }

    /// Monotonic time (seconds, crate clock) of the last start.
    pub fn started_at(&self) -> f64 {
        *self.started_at.lock()
    }

    pub fn start(&self) -> anyhow::Result<()> {
        *self.inner.state.lock() = RecState::default();
        if let Some(fake) = yappr_core::config::getenv("YAPPR_FAKE_MIC") {
            let (audio, sr) = read_wav(Path::new(&fake))?;
            if sr as usize != SR {
                anyhow::bail!("fake mic file must be 16 kHz");
            }
            self.inner.running.store(true, Ordering::SeqCst);
            *self.started_at.lock() = crate::monotonic();
            let inner = self.inner.clone();
            *self.fake.lock() = Some(std::thread::spawn(move || inner.fake_feed(audio)));
            return Ok(());
        }
        self.inner.running.store(true, Ordering::SeqCst);
        *self.started_at.lock() = crate::monotonic();
        let inner = self.inner.clone();
        let mut block: Vec<f32> = Vec::with_capacity(BLOCK * 2);
        let sink = resampling_sink(move |y| {
            block.extend_from_slice(&y);
            while block.len() >= BLOCK {
                let rest = block.split_off(BLOCK);
                let b = std::mem::replace(&mut block, rest);
                inner.push(&b);
            }
        });
        match Stream::open(Source::Mic(self.device().unwrap_or_default()), sink) {
            Ok(s) => {
                *self.stream.lock() = Some(s);
                Ok(())
            }
            Err(e) => {
                self.inner.running.store(false, Ordering::SeqCst);
                Err(e)
            }
        }
    }

    /// Stop and return the audio not yet handed off as a segment.
    pub fn stop(&self) -> Vec<f32> {
        self.inner.running.store(false, Ordering::SeqCst);
        let stream = self.stream.lock().take();
        if let Some(mut s) = stream {
            s.close();
        }
        let fake = self.fake.lock().take();
        if let Some(t) = fake {
            let _ = t.join();
        }
        let tail = std::mem::take(&mut self.inner.state.lock().pending);
        (self.inner.on_level)(0.0);
        tail
    }

    pub fn full_audio(&self) -> Vec<f32> {
        self.inner.state.lock().all.clone()
    }

    pub fn duration(&self) -> f64 {
        self.inner.state.lock().n as f64 / SR as f64
    }

    /// True while recording.
    pub fn running(&self) -> bool {
        self.inner.running.load(Ordering::SeqCst)
    }

    #[cfg(test)]
    pub(crate) fn push_for_test(&self, block: &[f32]) {
        self.inner.running.store(true, Ordering::SeqCst);
        self.inner.push(block)
    }
}

impl Drop for MicRecorder {
    fn drop(&mut self) {
        if self.running() {
            self.stop();
        }
    }
}

// ------------------------------------------------------------------ meetings

/// Where a meeting track's 16 kHz mono audio goes (the meeting's `Track`).
pub trait TrackSink: Send + Sync {
    fn write(&self, samples: &[f32]);
}

/// A meeting audio source: real devices (`MeetingCapture`) or recorded files (`FileCapture`).
pub trait MeetingSource: Send {
    fn start(&mut self) -> anyhow::Result<()>;
    fn stop(&mut self);
    fn healthy(&self) -> bool;
    /// {"mic": name, "sys": name}
    fn devices(&self) -> HashMap<String, String>;
}

/// Mic + speaker loopback for meetings (port of meeting.Capture). Each is resampled to 16 kHz mono
/// and written to its track in ~100 ms pieces.
pub struct MeetingCapture {
    tracks: [Arc<dyn TrackSink>; 2],
    mic_name: String,
    streams: Vec<Stream>,
    devices: HashMap<String, String>,
}

impl MeetingCapture {
    /// `mic_name`: the saved microphone (settings store "Name, MME"; "" = default).
    pub fn new(mic: Arc<dyn TrackSink>, sys: Arc<dyn TrackSink>, mic_name: &str) -> Self {
        Self {
            tracks: [mic, sys],
            mic_name: mic_name.to_string(),
            streams: Vec::new(),
            devices: HashMap::new(),
        }
    }
}

fn track_sink(track: Arc<dyn TrackSink>) -> RawSink {
    let mut buf: Vec<f32> = Vec::new();
    resampling_sink(move |y| {
        buf.extend_from_slice(&y);
        if buf.len() >= BLOCK {
            track.write(&buf);
            buf.clear();
        }
    })
}

impl MeetingSource for MeetingCapture {
    fn start(&mut self) -> anyhow::Result<()> {
        let r = (|| -> anyhow::Result<()> {
            let mic = Stream::open(
                Source::Mic(self.mic_name.clone()),
                track_sink(self.tracks[0].clone()),
            )?;
            let mic_name = mic.name.clone();
            self.streams.push(mic);
            let sys = Stream::open(Source::Loopback, track_sink(self.tracks[1].clone()))?;
            self.devices = HashMap::from([
                ("mic".to_string(), mic_name),
                ("sys".to_string(), sys.name.clone()),
            ]);
            self.streams.push(sys);
            Ok(())
        })();
        if r.is_err() {
            self.stop(); // don't leave a half-open capture writing to disk
            return r;
        }
        log::info!(
            "meeting capture: mic={}, speakers={}",
            self.devices["mic"],
            self.devices["sys"]
        );
        Ok(())
    }

    fn healthy(&self) -> bool {
        self.streams.len() == 2 && self.streams.iter().all(Stream::healthy)
    }

    fn stop(&mut self) {
        for mut s in self.streams.drain(..) {
            s.close();
        }
    }

    fn devices(&self) -> HashMap<String, String> {
        self.devices.clone()
    }
}

impl Drop for MeetingCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Stands in for `MeetingCapture` in end-to-end tests (YAPPR_FAKE_MEETING=<folder with mic.wav and
/// sys.wav>): plays the two recorded 16 kHz tracks into the meeting at `speed` x real time.
pub struct FileCapture {
    tracks: [Arc<dyn TrackSink>; 2],
    files: Option<[WavBlocks; 2]>, // read as it plays: a long call must not count as the app's memory
    speed: f64,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl FileCapture {
    pub fn new(
        mic: Arc<dyn TrackSink>,
        sys: Arc<dyn TrackSink>,
        folder: &Path,
        speed: f64,
    ) -> anyhow::Result<Self> {
        let files = [WavBlocks::open(&folder.join("mic.wav"))?, WavBlocks::open(&folder.join("sys.wav"))?];
        Ok(Self {
            tracks: [mic, sys],
            files: Some(files),
            speed,
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
        })
    }

    /// True once every sample has been written (or the capture was stopped).
    pub fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }
}

impl MeetingSource for FileCapture {
    fn start(&mut self) -> anyhow::Result<()> {
        let mut files = self.files.take().ok_or_else(|| anyhow::anyhow!("already started"))?;
        let (tracks, speed, stop) = (self.tracks.clone(), self.speed, self.stop.clone());
        self.thread = Some(
            std::thread::Builder::new()
                .name("file-capture".into())
                .spawn(move || {
                    let blk = SR / 10;
                    let n = files.iter().map(WavBlocks::len).max().unwrap_or(0);
                    let t0 = crate::monotonic();
                    let mut i = 0;
                    while i < n {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        for (k, tr) in tracks.iter().enumerate() {
                            tr.write(&files[k].next(blk).unwrap_or_default());
                        }
                        crate::sleep_s(
                            t0 + (i + blk) as f64 / SR as f64 / speed - crate::monotonic(),
                        );
                        i += blk;
                    }
                })?,
        );
        Ok(())
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    fn healthy(&self) -> bool {
        true
    }

    fn devices(&self) -> HashMap<String, String> {
        HashMap::from([
            ("mic".into(), "test recording".into()),
            ("sys".into(), "test recording".into()),
        ])
    }
}

#[cfg(test)]
mod tests;
