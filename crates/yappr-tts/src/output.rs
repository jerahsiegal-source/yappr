//! Audio output: WASAPI shared mode on the *current* default render device, opened per read (so a
//! headset plugged in after start-up is used), event-driven with a 20 ms buffer.
//!
//! First choice: a 24 kHz mono float stream with AUTOCONVERTPCM (Windows resamples, like PortAudio's
//! `auto_convert=True` in the Python app). If the device refuses it, the stream is opened in the
//! device's own mix format and resampled here (the Python app's MME fallback plays the same role).
//! Each stream owns one audio thread (COM MTA) that opens, starts, feeds, stops and releases it.

use crate::reader::{FillFn, FinishedFn, OutputStream};
use anyhow::{anyhow, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub struct WasapiStream {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl OutputStream for WasapiStream {
    fn abort(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
    fn close(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            if t.thread().id() != std::thread::current().id() {
                let _ = t.join();
            }
        }
    }
}

impl Drop for WasapiStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // never join from drop: a finished stream may be dropped on its own audio thread
    }
}

/// Times the sound device ran out of samples since the current reading started (for the log).
pub static UNDERFLOWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Opens a stream and blocks until it is playing (or failed), like `sd.OutputStream(...).start()`.
pub fn open_wasapi(fill: FillFn, finished: FinishedFn) -> Result<Box<dyn OutputStream>> {
    UNDERFLOWS.store(0, Ordering::Relaxed);
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel::<Result<()>>();
    let stop2 = stop.clone();
    let thread = std::thread::Builder::new()
        .name("tts-audio".into())
        .spawn(move || imp::run(fill, finished, stop2, tx))?;
    match rx.recv_timeout(std::time::Duration::from_secs(10)) {
        Ok(Ok(())) => Ok(Box::new(WasapiStream { stop, thread: Some(thread) })),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => {
            stop.store(true, Ordering::SeqCst);
            Err(anyhow!("audio output did not start within 10 s"))
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
    use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Threading::*;

    const SR: u32 = crate::SR;
    const BUFFER_HNS: i64 = 200_000; // 20 ms

    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    enum Sample {
        F32,
        I16,
    }

    struct Opened {
        client: IAudioClient,
        render: IAudioRenderClient,
        event: HANDLE,
        frames: u32,
        channels: usize,
        rate: u32,
        sample: Sample,
    }

    unsafe fn open(native: bool) -> Result<Opened> {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
        let (channels, rate, sample);
        if !native {
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
                nChannels: 1,
                nSamplesPerSec: SR,
                nAvgBytesPerSec: SR * 4,
                nBlockAlign: 4,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                BUFFER_HNS,
                0,
                &fmt,
                None,
            )?;
            channels = 1;
            rate = SR;
            sample = Sample::F32;
        } else {
            let mix = client.GetMixFormat()?;
            let m = &*mix;
            channels = m.nChannels as usize;
            rate = m.nSamplesPerSec;
            let tag = m.wFormatTag as u32;
            let is_float = if tag == WAVE_FORMAT_EXTENSIBLE {
                let ext = &*(mix as *const WAVEFORMATEXTENSIBLE);
                let sub = ext.SubFormat;
                sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && sub != KSDATAFORMAT_SUBTYPE_PCM
            } else {
                tag == WAVE_FORMAT_IEEE_FLOAT
            };
            sample = if is_float && m.wBitsPerSample == 32 {
                Sample::F32
            } else if !is_float && m.wBitsPerSample == 16 {
                Sample::I16
            } else {
                CoTaskMemFree(Some(mix as *const _));
                return Err(anyhow!("unsupported mix format"));
            };
            let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_HNS, 0, mix, None);
            CoTaskMemFree(Some(mix as *const _));
            r?;
        }
        let event = CreateEventW(None, false, false, None)?;
        client.SetEventHandle(event)?;
        let frames = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        Ok(Opened { client, render, event, frames, channels, rate, sample })
    }

    /// Pulls 24 kHz mono audio from `fill` and converts it to the device format.
    struct Source {
        fill: FillFn,
        buf: Vec<f32>,
        // resampling state (only when the device rate differs)
        hist: Vec<f32>,
        pos: f64,
        more: bool,
    }

    impl Source {
        fn pull(&mut self, frames: usize, rate: u32) -> (Vec<f32>, bool) {
            if rate == SR {
                self.buf.resize(frames, 0.0);
                let more = (self.fill)(&mut self.buf[..frames]);
                return (self.buf[..frames].to_vec(), more);
            }
            let step = SR as f64 / rate as f64;
            let mut out = Vec::with_capacity(frames);
            for _ in 0..frames {
                while self.pos + 1.0 >= self.hist.len() as f64 {
                    let n = 240;
                    let mut b = vec![0f32; n];
                    if self.more {
                        self.more = (self.fill)(&mut b);
                    }
                    let keep = self.pos.floor() as usize;
                    self.hist.drain(..keep.min(self.hist.len()));
                    self.pos -= keep as f64;
                    self.hist.extend_from_slice(&b);
                }
                let i = self.pos.floor() as usize;
                let f = (self.pos - i as f64) as f32;
                out.push(self.hist[i] * (1.0 - f) + self.hist[i + 1] * f);
                self.pos += step;
            }
            (out, self.more)
        }
    }

    unsafe fn write(o: &Opened, src: &mut Source, n: u32) -> Result<bool> {
        if n == 0 {
            return Ok(true);
        }
        let (mono, more) = src.pull(n as usize, o.rate);
        let p = o.render.GetBuffer(n)?;
        match o.sample {
            Sample::F32 => {
                let d = std::slice::from_raw_parts_mut(p as *mut f32, n as usize * o.channels);
                for (i, s) in mono.iter().enumerate() {
                    for c in 0..o.channels {
                        d[i * o.channels + c] = *s;
                    }
                }
            }
            Sample::I16 => {
                let d = std::slice::from_raw_parts_mut(p as *mut i16, n as usize * o.channels);
                for (i, s) in mono.iter().enumerate() {
                    let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                    for c in 0..o.channels {
                        d[i * o.channels + c] = v;
                    }
                }
            }
        }
        o.render.ReleaseBuffer(n, 0)?;
        Ok(more)
    }

    pub fn run(fill: FillFn, finished: FinishedFn, stop: Arc<AtomicBool>, ready: std::sync::mpsc::Sender<Result<()>>) {
        unsafe {
            if let Err(e) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() {
                let _ = ready.send(Err(anyhow!("COM init: {e}")));
                return;
            }
            let _com = Com;
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let o = match open(false) {
                Ok(o) => o,
                Err(e) => {
                    log::warn!("audio output (24 kHz WASAPI) failed: {e:#}; trying the device format");
                    match open(true) {
                        Ok(o) => o,
                        Err(e2) => {
                            let _ = ready.send(Err(e2.context(format!("{e:#}"))));
                            return;
                        }
                    }
                }
            };
            let mut src = Source { fill, buf: Vec::new(), hist: vec![0.0], pos: 0.0, more: true };
            let mut draining = false;
            let start = (|| -> Result<()> {
                draining = !write(&o, &mut src, o.frames)?;
                o.client.Start()?;
                Ok(())
            })();
            if let Err(e) = start {
                let _ = CloseHandle(o.event);
                let _ = ready.send(Err(e));
                return;
            }
            let _ = ready.send(Ok(()));
            let mut ended = false;
            loop {
                let w = WaitForSingleObject(o.event, 100);
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let padding = match o.client.GetCurrentPadding() {
                    Ok(p) => p,
                    Err(e) => {
                        log::warn!("audio device lost: {e}");
                        ended = true;
                        break;
                    }
                };
                if draining {
                    if padding == 0 || w != WAIT_OBJECT_0 {
                        ended = true;
                        break;
                    }
                    continue;
                }
                if padding == 0 {
                    super::UNDERFLOWS.fetch_add(1, Ordering::Relaxed); // ran dry: a click or gap the user may hear
                }
                match write(&o, &mut src, o.frames - padding) {
                    Ok(more) => draining = !more,
                    Err(e) => {
                        log::warn!("audio write failed: {e:#}");
                        ended = true;
                        break;
                    }
                }
            }
            let _ = o.client.Stop();
            let _ = CloseHandle(o.event);
            drop(o);
            if ended && !stop.load(Ordering::SeqCst) {
                finished();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn run(_f: FillFn, _d: FinishedFn, _s: Arc<AtomicBool>, ready: std::sync::mpsc::Sender<Result<()>>) {
        let _ = ready.send(Err(anyhow!("audio output is only implemented on Windows")));
    }
}

/// Tries each opener in turn (first WASAPI 24 kHz, then the device format happen inside
/// `open_wasapi`); exposed for tests of the fallback order.
pub fn open_first(
    openers: &[&dyn Fn(FillFn, FinishedFn) -> Result<Box<dyn OutputStream>>],
    fill: FillFn,
    finished: impl Fn() + Send + Sync + 'static,
) -> Result<Box<dyn OutputStream>> {
    let finished = Arc::new(finished);
    let mut last = anyhow!("no audio output");
    for o in openers {
        let f = finished.clone();
        match o(fill.clone(), Box::new(move || f())) {
            Ok(s) => return Ok(s),
            Err(e) => {
                log::warn!("audio output failed: {e:#}");
                last = e;
            }
        }
    }
    Err(last)
}
