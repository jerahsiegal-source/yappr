use anyhow::{ensure, Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, Stream,
};
use std::{
    f32::consts::PI,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, RecvTimeoutError, Sender},
        Arc, Mutex, Once,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
pub const SR: usize = 16000;
const BLOCK: usize = 1600;
pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}
fn loud(x: &[f32]) -> f32 {
    let mut v: Vec<_> = x.iter().step_by(4).map(|a| a.abs()).collect();
    if v.is_empty() {
        return 0.0;
    }
    let rank = (v.len() - 1) * 95;
    let (_, p, hi) = v.select_nth_unstable_by(rank / 100, f32::total_cmp);
    *p + (hi.iter().copied().reduce(f32::min).unwrap_or(*p) - *p) * (rank % 100) as f32 / 100.
}
pub fn find_cut(x: &[f32], min: usize) -> Option<usize> {
    if x.len() < min + 800 {
        return None;
    }
    let start = min.saturating_sub(4800).max(x.len().saturating_sub(40000));
    let threshold = (0.12 * loud(x)).max(0.004);
    let (mut best, mut run, mut cut) = (11, 0, None);
    for (i, b) in x[start..].chunks_exact(800).enumerate() {
        if rms(b) <= threshold {
            run += 1;
            if run > best {
                best = run;
                cut = Some(start + (i + 1) * 800 - run * 400)
            }
        } else {
            run = 0
        }
    }
    cut.filter(|&p| p >= min / 2)
}
pub fn trim_silence(x: &[f32]) -> &[f32] {
    let l = loud(x);
    if l < 0.01 {
        return &[];
    }
    let mut frames = x
        .chunks_exact(800)
        .enumerate()
        .filter(|(_, b)| rms(b) > (0.1 * l).max(0.004))
        .map(|(i, _)| i * 800);
    let Some(first) = frames.next() else {
        return &[];
    };
    let last = frames.next_back().unwrap_or(first);
    &x[first.saturating_sub(4000)..(last + 4800).min(x.len())]
}
struct Resampler {
    rate: usize,
    phase: usize,
    filter: [f32; 63],
    history: Vec<f32>,
    previous: f32,
}
impl Resampler {
    fn new(rate: usize) -> Self {
        let fc = 0.45 * SR as f32 / rate as f32;
        let mut filter = std::array::from_fn(|i| {
            let n = (i as f32 - 31.) * PI;
            (if i == 31 {
                2. * fc
            } else {
                (2. * fc * n).sin() / n
            }) * (0.54 - 0.46 * (2. * PI * i as f32 / 62.).cos())
        });
        let sum = filter.iter().sum::<f32>();
        for v in &mut filter {
            *v /= sum
        }
        Self {
            rate,
            phase: SR,
            filter,
            history: vec![0.; 62],
            previous: 0.,
        }
    }
    fn process(&mut self, x: &[f32]) -> Vec<f32> {
        if self.rate == SR {
            return x.to_vec();
        }
        self.history.extend_from_slice(x);
        let mut out = Vec::with_capacity(x.len() * SR / self.rate + 1);
        for window in self.history.windows(63) {
            let y = window
                .iter()
                .zip(self.filter.iter())
                .map(|(x, h)| x * h)
                .sum::<f32>();
            while self.phase <= SR {
                out.push(self.previous + (y - self.previous) * self.phase as f32 / SR as f32);
                self.phase += self.rate
            }
            self.phase -= SR;
            self.previous = y;
        }
        self.history.drain(..x.len());
        out
    }
}
pub fn microphones() -> Result<Vec<String>> {
    use windows_sys::Win32::Media::Audio::*;
    let mut devices = Vec::new();
    // PortAudio uses WinMM's own (sometimes truncated) product names,
    // including the localized default mapper, in the MME host API.
    unsafe {
        for id in std::iter::once(u32::MAX).chain(0..waveInGetNumDevs()) {
            let mut caps = WAVEINCAPSW::default();
            if waveInGetDevCapsW(id as usize, &mut caps, size_of::<WAVEINCAPSW>() as u32) == 0
                && caps.wChannels > 0
            {
                let name = caps.szPname;
                let n = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                devices.push(mme_label(
                    &String::from_utf16_lossy(&name[..n]),
                    id == u32::MAX,
                ));
            }
        }
    }
    devices.sort();
    devices.dedup();
    Ok(devices)
}
fn mme_label(name: &str, mapper: bool) -> String {
    // PortAudio disambiguates its input and output mapper entries.
    if mapper {
        format!("{name} - Input, MME")
    } else {
        format!("{name}, MME")
    }
}
fn matches_mic(saved: &str, endpoint: &str) -> bool {
    let name = saved.strip_suffix(", MME").unwrap_or(saved);
    !name.is_empty()
        && (endpoint == name || (name.encode_utf16().count() == 31 && endpoint.starts_with(name)))
}
#[test]
fn python_mme_capture() {
    // f8eef60 input_devices() and sounddevice.query_devices(), Windows 11.
    let saved = "Microphone Array (Intel\u{ae} Smart , MME";
    let endpoint = "Microphone Array (Intel\u{ae} Smart Sound Technology for Digital Microphones)";
    assert_eq!(
        mme_label("Microsoft Sound Mapper", true),
        "Microsoft Sound Mapper - Input, MME"
    );
    assert_eq!(
        mme_label(&endpoint.chars().take(31).collect::<String>(), false),
        saved
    );
    assert!(matches_mic(saved, endpoint));
    assert!(!matches_mic(saved, "Headset"));
    assert!(!matches_mic(
        "Microsoft Sound Mapper - Input, MME",
        endpoint
    ));
    assert!(!matches_mic("Mic, MME", endpoint));
}
fn device(name: &str, output: bool) -> Result<Device> {
    // cpal keeps one COM object for the whole process. Without this, Windows can
    // unload its DLL when the last COM thread ends, and the next call crashes.
    static COM: Once = Once::new();
    COM.call_once(|| {
        let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
    });
    let host = cpal::default_host();
    if output {
        return host.default_output_device().context("no default speakers");
    }
    if !name.is_empty() {
        if let Some(d) = host
            .input_devices()?
            .find(|d| d.name().is_ok_and(|n| matches_mic(name, &n)))
        {
            return Ok(d);
        }
    }
    host.default_input_device().context("no default microphone")
}
#[test]
fn devices_survive_the_last_com_thread() {
    // Alone in its own process, because other tests keep COM loaded.
    if std::env::var_os("YAPPR_COM_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "audio::devices_survive_the_last_com_thread"])
            .env("YAPPR_COM_CHILD", "1")
            .status()
            .unwrap();
        assert!(status.success(), "child process: {status}");
        return;
    }
    // A PC without sound devices returns an error here, which is fine.
    for _ in 0..3 {
        thread::spawn(|| drop(device("", false))).join().unwrap();
    }
}
enum Packet {
    Audio(usize, Vec<f32>),
    Failed(String),
    Stop,
}
fn open(name: &str, index: usize, tx: Sender<Packet>) -> Result<(Stream, String)> {
    let d = device(name, index == 1)?;
    let label = d.name()?;
    let cfg = if index == 1 {
        d.default_output_config()?
    } else {
        d.default_input_config()?
    };
    let channels = cfg.channels() as usize;
    let mut rs = Resampler::new(cfg.sample_rate().0 as usize);
    let err = tx.clone();
    // CPAL opens render endpoints with AUDCLNT_STREAMFLAGS_LOOPBACK on WASAPI.
    let stream = d.build_input_stream(
        &cfg.config(),
        move |data: &[f32], _| {
            let mono: Vec<_> = data
                .chunks_exact(channels)
                .map(|x| x.iter().sum::<f32>() / channels as f32)
                .collect();
            let _ = tx.send(Packet::Audio(index, rs.process(&mono)));
        },
        move |e| {
            let _ = err.send(Packet::Failed(e.to_string()));
        },
        None,
    )?;
    stream.play()?;
    Ok((stream, label))
}
struct Wav {
    samples: Box<dyn Iterator<Item = Result<f32, hound::Error>> + Send>,
    channels: usize,
}
impl Wav {
    fn new(path: impl AsRef<Path>) -> Result<Self> {
        let r = hound::WavReader::open(path)?;
        let s = r.spec();
        ensure!(s.sample_rate == 16000, "expected 16 kHz WAV");
        let scale = 2f32.powi(i32::from(s.bits_per_sample) - 1);
        Ok(Self {
            channels: s.channels as usize,
            samples: match s.sample_format {
                hound::SampleFormat::Float => Box::new(r.into_samples::<f32>()),
                _ => Box::new(
                    r.into_samples::<i32>()
                        .map(move |v| v.map(|i| i as f32 / scale)),
                ),
            },
        })
    }
    fn block(&mut self) -> Result<Vec<f32>> {
        let x = self
            .samples
            .by_ref()
            .take(BLOCK * self.channels)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(x.chunks_exact(self.channels)
            .map(|b| b.iter().sum::<f32>() / self.channels as f32)
            .collect())
    }
}
struct Worker {
    tx: Sender<Packet>,
    join: Option<JoinHandle<Result<()>>>,
}
impl Worker {
    fn start(
        run: impl FnOnce(Sender<Packet>, mpsc::Receiver<Packet>, Sender<()>) -> Result<()>
            + Send
            + 'static,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let (ready, wait) = mpsc::channel();
        let sender = tx.clone();
        let mut w = Self {
            tx,
            join: Some(thread::spawn(move || run(sender, rx, ready))),
        };
        if wait.recv().is_err() {
            w.stop()?;
            anyhow::bail!("capture failed to start")
        }
        Ok(w)
    }
    fn stop(&mut self) -> Result<()> {
        if let Some(t) = self.join.take() {
            let _ = self.tx.send(Packet::Stop);
            t.join()
                .map_err(|_| anyhow::anyhow!("capture worker panicked"))??
        }
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
pub struct MicRecorder {
    worker: Worker,
    all: Arc<Mutex<Vec<f32>>>,
    offset: Arc<Mutex<usize>>,
}
fn segment_cut(pending: &[f32]) -> Option<usize> {
    find_cut(pending, 15 * SR).or_else(|| (pending.len() > 60 * SR).then_some(pending.len()))
}
impl MicRecorder {
    pub fn start(
        name: String,
        level: impl Fn(f32) + Send + 'static,
        segment: impl Fn(Vec<f32>) + Send + 'static,
    ) -> Result<Self> {
        let all = Arc::new(Mutex::new(vec![]));
        let audio = all.clone();
        let offset = Arc::new(Mutex::new(0));
        let cursor = offset.clone();
        let worker = Worker::start(move |tx, rx, ready| {
            let mut fake = yappr_core::config::getenv("YAPPR_FAKE_MIC")
                .map(Wav::new)
                .transpose()?;
            let _stream = if fake.is_none() {
                Some(open(&name, 0, tx)?)
            } else {
                None
            };
            ready.send(())?;
            let mut deadline = Instant::now();
            let mut buf = vec![];
            let result = loop {
                let data = match rx.recv_timeout(if fake.is_some() {
                    deadline.saturating_duration_since(Instant::now())
                } else {
                    Duration::from_secs(60)
                }) {
                    Ok(Packet::Audio(_, v)) => v,
                    Ok(Packet::Failed(e)) => break Err(anyhow::anyhow!(e)),
                    Err(RecvTimeoutError::Timeout) => {
                        let Some(f) = fake.as_mut() else { continue };
                        deadline += Duration::from_millis(100);
                        let v = match f.block() {
                            Ok(v) => v,
                            Err(e) => break Err(e),
                        };
                        if v.is_empty() {
                            vec![0.; BLOCK]
                        } else {
                            v
                        }
                    }
                    _ => break Ok(()),
                };
                buf.extend(data);
                if buf.len() < BLOCK && fake.is_none() {
                    continue;
                }
                level(rms(&buf));
                let mut full = audio.lock().unwrap();
                full.append(&mut buf);
                let mut pos = cursor.lock().unwrap();
                let pending = &full[*pos..];
                let cut = segment_cut(pending);
                if let Some(n) = cut {
                    let part = pending[..n].to_vec();
                    *pos += n;
                    drop(pos);
                    drop(full);
                    segment(part)
                }
            };
            audio.lock().unwrap().append(&mut buf);
            level(0.);
            result
        })?;
        Ok(Self {
            worker,
            all,
            offset,
        })
    }
    pub fn duration(&self) -> f64 {
        self.all.lock().unwrap().len() as f64 / SR as f64
    }
    pub fn full_audio(&self) -> Vec<f32> {
        self.all.lock().unwrap().clone()
    }
    pub fn stop(&mut self) -> Result<Vec<f32>> {
        self.worker.stop()?;
        Ok(self.tail())
    }
    pub(crate) fn tail(&self) -> Vec<f32> {
        self.all.lock().unwrap()[*self.offset.lock().unwrap()..].to_vec()
    }
}
pub(crate) mod track;
use track::Track;
#[derive(Debug)]
pub enum MeetingEvent {
    Level(f32),
    Chunk(usize),
    Devices(String, String),
    Note(f64, String),
    DeviceError,
    WriteError,
}
struct DeviceMonitor {
    signature: [Option<String>; 2],
    checked: Instant,
    retry: Instant,
    broken: bool,
}
impl DeviceMonitor {
    fn new(signature: [Option<String>; 2], now: Instant) -> Self {
        Self {
            signature,
            checked: now,
            retry: now,
            broken: false,
        }
    }
    fn poll<T>(
        &mut self,
        now: Instant,
        start: Instant,
        streams: &mut Option<[(T, String); 2]>,
        signature: impl FnOnce() -> [Option<String>; 2],
        connect: impl FnOnce() -> Result<[(T, String); 2]>,
        emit: impl Fn(MeetingEvent),
    ) {
        if now.duration_since(self.checked) < Duration::from_secs(3) {
            return;
        }
        self.checked = now;
        let current = signature();
        let changed = current != self.signature;
        if !changed && (!self.broken || now < self.retry) {
            return;
        }
        let note = changed || streams.is_some();
        self.signature = current;
        drop(streams.take());
        let message = match connect() {
            Ok(pair) => {
                let a = pair[0].1.clone();
                let b = pair[1].1.clone();
                *streams = Some(pair);
                self.broken = false;
                self.retry = now;
                emit(MeetingEvent::Devices(a.clone(), b.clone()));
                format!("_(audio device changed: now recording {a} and {b})_")
            }
            Err(e) => {
                self.broken = true;
                self.retry = now + Duration::from_secs(30);
                emit(MeetingEvent::DeviceError);
                format!("_(audio device changed and could not be reopened: {e}; part of the call may be missing)_")
            }
        };
        if note {
            emit(MeetingEvent::Note(
                now.duration_since(start).as_secs_f64(),
                message,
            ))
        }
    }
}
pub struct Meeting(Worker);
impl Meeting {
    pub fn start(
        dir: PathBuf,
        name: String,
        chunk_s: usize,
        emit: impl Fn(MeetingEvent) + Send + 'static,
    ) -> Result<Self> {
        ensure!(chunk_s > 0, "empty chunk");
        std::fs::create_dir_all(&dir)?;
        Ok(Self(Worker::start(move |tx, rx, ready| {
            let mut tracks = [
                Track::new(&dir, "mic", chunk_s),
                Track::new(&dir, "sys", chunk_s),
            ];
            let mut fake = yappr_core::config::getenv("YAPPR_FAKE_MEETING")
                .map(|d| {
                    let d = PathBuf::from(d);
                    Ok::<_, anyhow::Error>([
                        Wav::new(d.join("mic.wav"))?,
                        Wav::new(d.join("sys.wav"))?,
                    ])
                })
                .transpose()?;
            let connect =
                || Ok::<_, anyhow::Error>([open(&name, 0, tx.clone())?, open("", 1, tx.clone())?]);
            let signature =
                || [false, true].map(|out| device("", out).ok().and_then(|d| d.name().ok()));
            let sig = signature();
            let mut streams = if fake.is_none() {
                Some(connect()?)
            } else {
                None
            };
            if let Some(s) = &streams {
                emit(MeetingEvent::Devices(s[0].1.clone(), s[1].1.clone()))
            } else {
                emit(MeetingEvent::Devices(
                    "test recording".into(),
                    "test recording".into(),
                ))
            }
            let start = Instant::now();
            let mut next = start;
            let speed = yappr_core::config::getenv("YAPPR_FAKE_MEETING_SPEED")
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.)
                .unwrap_or(1.);
            let block_time = Duration::from_secs_f64((0.1 / speed).clamp(0.000001, 3600.));
            let mut monitor = start + Duration::from_millis(500);
            let mut devices = DeviceMonitor::new(sig, start);
            let mut sent = 0;
            let mut last_warning = None;
            let mut check_write = |result: Result<()>| {
                if result.is_err()
                    && last_warning.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(30))
                {
                    last_warning = Some(Instant::now());
                    emit(MeetingEvent::WriteError);
                    emit(MeetingEvent::Note(
                        start.elapsed().as_secs_f64(),
                        "_(could not save audio; part of the call may be missing)_".into(),
                    ));
                }
            };
            ready.send(())?;
            loop {
                let deadline = if fake.is_some() {
                    next.min(monitor)
                } else {
                    monitor
                };
                match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(Packet::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(Packet::Audio(i, v)) => check_write(tracks[i].write(&v)),
                    Ok(Packet::Failed(_)) => devices.broken = true,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if let Some(files) = fake.as_mut() {
                    if Instant::now() >= next {
                        for (track, wav) in tracks.iter_mut().zip(files) {
                            check_write(wav.block().and_then(|v| track.write(&v)))
                        }
                        next += block_time
                    }
                }
                if Instant::now() >= monitor {
                    monitor += Duration::from_millis(500);
                    let target = ((start.elapsed().as_secs_f64() - 0.5) * SR as f64) as usize;
                    for t in &mut tracks {
                        check_write(t.pad(target))
                    }
                    while sent < tracks[0].finished.min(tracks[1].finished) {
                        emit(MeetingEvent::Chunk(sent));
                        sent += 1
                    }
                    if fake.is_none() {
                        devices.poll(
                            Instant::now(),
                            start,
                            &mut streams,
                            signature,
                            connect,
                            &emit,
                        );
                    }
                }
                emit(MeetingEvent::Level(tracks[0].peak.max(tracks[1].peak)));
            }
            drop(streams);
            for i in sent..close_tracks(&mut tracks, check_write) {
                emit(MeetingEvent::Chunk(i))
            }
            Ok(())
        })?))
    }
    pub fn stop(&mut self) -> Result<()> {
        self.0.stop()
    }
}
/// Ends both tracks. A write error on one is reported and does not stop the other.
fn close_tracks(tracks: &mut [Track; 2], mut check: impl FnMut(Result<()>)) -> usize {
    let end = tracks[0].pos.max(tracks[1].pos);
    for t in tracks.iter_mut() {
        check(t.pad(end));
        check(t.close());
    }
    tracks[0].finished.max(tracks[1].finished)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_last_write_keeps_the_other_track() -> Result<()> {
        let d = tempfile::tempdir()?;
        let missing = d.path().join("missing");
        let mut tracks = [
            Track::new(&missing, "mic", 1),
            Track::new(d.path(), "sys", 1),
        ];
        tracks[1].write(&[0.25; 500])?;
        let mut errors = 0;
        let chunks = close_tracks(&mut tracks, |r| errors += usize::from(r.is_err()));
        assert_eq!((errors, chunks), (1, 1));
        let mut r = claxon::FlacReader::open(d.path().join("sys_0000.flac"))?;
        assert_eq!(r.samples().count(), 500);
        Ok(())
    }
    #[test]
    fn reconnect_deadlines() {
        use std::cell::RefCell;
        let start = Instant::now();
        let mut devices = DeviceMonitor::new([None, None], start);
        let pair = || [((), "mic".into()), ((), "speakers".into())];
        let mut streams = Some(pair());
        let events = RefCell::new(Vec::new());
        let emit = |e| events.borrow_mut().push(e);
        let signature = || [Some("new".into()), None];
        let at = |sec| start + Duration::from_secs(sec);
        devices.poll(at(2), start, &mut streams, || panic!(), || panic!(), emit);
        devices.poll(at(3), start, &mut streams, signature, || Ok(pair()), emit);
        assert!(
            matches!(&events.take()[..],[MeetingEvent::Devices(a,b),MeetingEvent::Note(3.,msg)] if a=="mic" && b=="speakers" && msg.contains("now recording mic and speakers"))
        );
        devices.broken = true;
        devices.poll(
            at(6),
            start,
            &mut streams,
            signature,
            || anyhow::bail!("test"),
            emit,
        );
        assert!(streams.is_none());
        assert!(
            matches!(&events.take()[..],[MeetingEvent::DeviceError,MeetingEvent::Note(6.,msg)] if msg.contains("could not be reopened: test"))
        );
        for t in (9..36).step_by(3) {
            devices.poll(at(t), start, &mut streams, signature, || panic!(), emit);
        }
        devices.poll(at(36), start, &mut streams, signature, || Ok(pair()), emit);
        assert!(streams.is_some() && !devices.broken);
        assert!(matches!(&events.take()[..], [MeetingEvent::Devices(_, _)]));
    }
    #[test]
    fn pauses() {
        let continuous = vec![0.3; 60 * SR + 1];
        assert_eq!(segment_cut(&continuous[..60 * SR]), None);
        assert_eq!(segment_cut(&continuous), Some(continuous.len()));
        for (before, gap, expected) in [(11, 12800, true), (11, 3200, false), (3, 16000, false)] {
            let mut x = vec![0.3; before * SR];
            x.extend(vec![0.; gap]);
            x.extend(vec![0.3; SR]);
            let cut = find_cut(&x, 10 * SR);
            assert_eq!(cut.is_some(), expected);
            if let Some(n) = cut {
                assert!((11 * SR..11 * SR + gap).contains(&n))
            }
        }
        let mut x = vec![0.3; 13 * SR];
        x[168000..176000].fill(0.);
        x[184000..200000].fill(0.);
        assert!((184000..200000).contains(&find_cut(&x, 10 * SR).unwrap()))
    }
    #[test]
    fn trim() {
        let mut x = vec![0.001; 6 * SR];
        assert!(trim_silence(&x).is_empty());
        x[2 * SR..3 * SR].fill(0.3);
        assert_eq!(trim_silence(&x).len(), 24000)
    }
    #[test]
    fn rates() {
        for rate in [48000, 44100] {
            let mut r = Resampler::new(rate);
            let x: Vec<_> = (0..rate * 2)
                .map(|i| (i as f32 * 880. * PI / rate as f32).sin())
                .collect();
            let y: Vec<_> = x.chunks(rate / 10).flat_map(|b| r.process(b)).collect();
            assert!(y.len().abs_diff(32000) < 3);
            assert!(
                y[1000..17000]
                    .windows(2)
                    .filter(|v| v[0] < 0. && v[1] >= 0.)
                    .count()
                    .abs_diff(440)
                    < 3
            )
        }
    }
}

#[test]
fn fixes2_whole() {
    let mut x = vec![0.3; 16 * SR];
    x[168000..184000].fill(0.);
    for i in [12, 15] {
        assert_eq!(segment_cut(&x[..i * SR]), None);
    }
    x[15 * SR..].fill(0.);
    assert!(segment_cut(&x).is_some());
}
#[test]
fn fixes2_wav() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("bad.wav");
    hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 1,
            sample_rate: 44100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap()
    .finalize()
    .unwrap();
    assert_eq!(
        Wav::new(path).err().unwrap().to_string(),
        "expected 16 kHz WAV"
    );
}
