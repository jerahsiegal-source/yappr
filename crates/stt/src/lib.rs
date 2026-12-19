//! Local CPU transcription for mono 16 kHz audio.
mod audio;
mod features;
mod model;
mod vad;
use anyhow::Result;
pub use audio::*;
use model::Model;
pub use model::MODEL;
use parking_lot::{Mutex, MutexGuard};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

pub fn fix_spacing(s: &str) -> String {
    let mut text = String::new();
    let mut letter = false;
    for c in s.trim().chars() {
        if letter && matches!(c, '$' | '€' | '£') {
            text.push(' ')
        }
        text.push(c);
        letter = c.is_ascii_alphabetic();
    }
    text
}

type Report = Box<dyn Fn(String) + Send + Sync>;
struct State {
    model: Option<Model>,
    users: usize,
    idle_minutes: f64,
    report: Option<Report>,
    last: Instant,
}
struct Inner {
    name: String,
    q: String,
    threads: usize,
    state: Mutex<State>,
}
#[derive(Clone)]
pub struct Transcriber(Arc<Inner>);
pub type Segment = (f64, f64, String);
impl State {
    fn unload_if_idle(&mut self) {
        if self.users == 0
            && self.idle_minutes > 0.
            && self.last.elapsed().as_secs_f64() > self.idle_minutes * 60.
        {
            self.unload();
        }
    }
    fn unload(&mut self) {
        if self.model.take().is_some() {
            self.report("STT model unloaded (idle)".into());
        }
    }
    fn report(&self, message: String) {
        if let Some(f) = &self.report {
            f(message)
        }
    }
}
impl Transcriber {
    pub fn new(
        model: impl Into<String>,
        quantization: impl Into<String>,
        threads: usize,
        idle_unload_min: f64,
    ) -> Self {
        let inner = Arc::new(Inner {
            name: model.into(),
            q: quantization.into(),
            threads,
            state: Mutex::new(State {
                model: None,
                users: 0,
                idle_minutes: idle_unload_min,
                report: None,
                last: Instant::now(),
            }),
        });
        {
            let weak = Arc::downgrade(&inner);
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(15));
                let Some(inner) = weak.upgrade() else { break };
                inner.state.lock().unload_if_idle();
            });
        }
        Self(inner)
    }
    fn with_model<T>(&self, f: impl FnOnce(&mut Model) -> Result<T>) -> Result<T> {
        let mut state = self.0.state.lock();
        if state.model.is_none() {
            let start = Instant::now();
            state.model = Some(Model::load(&self.0.name, &self.0.q, self.0.threads)?);
            state.report(format!(
                "STT model loaded in {:.1}s",
                start.elapsed().as_secs_f64()
            ));
        }
        let out = f(state.model.as_mut().unwrap());
        state.last = Instant::now();
        MutexGuard::unlock_fair(state);
        out
    }
    pub fn ensure_loaded(&self) -> Result<()> {
        self.with_model(|_| Ok(()))
    }
    pub fn preload_async(&self) -> thread::JoinHandle<Result<()>> {
        let this = self.clone();
        thread::spawn(move || this.ensure_loaded())
    }
    /// Receive one line when the model is loaded or released. Called under the
    /// model lock, so it must not call back into this transcriber.
    pub fn on_lifecycle(&self, report: impl Fn(String) + Send + Sync + 'static) {
        self.0.state.lock().report = Some(Box::new(report));
    }
    pub fn set_idle(&self, minutes: f64) {
        self.0.state.lock().idle_minutes = minutes;
    }
    pub fn loaded(&self) -> bool {
        self.0.state.lock().model.is_some()
    }
    pub fn pin(&self) {
        self.0.state.lock().users += 1;
    }
    pub fn unpin(&self) {
        let mut state = self.0.state.lock();
        state.users = state.users.saturating_sub(1);
        state.last = Instant::now();
    }
    pub fn unload(&self) {
        self.0.state.lock().unload();
    }
    pub fn transcribe(&self, x: &[f32]) -> Result<String> {
        let x = trim_silence(x);
        if x.len() < SR / 4 {
            return Ok(String::new());
        }
        // Meeting inference lowers the process (including the ORT pool).
        // Restore its normal scheduling while a dictation waits or runs.
        let _foreground = Priority::enter(false);
        self.with_model(|m| m.run(x))
    }
    pub fn transcribe_segments(&self, x: &[f32]) -> Result<Vec<Segment>> {
        if x.len() < SR / 4 {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for (a, b) in vad::boundaries(self, x)? {
            let text = self.with_model(|m| m.run(&x[a..b.min(x.len())]))?;
            if !text.is_empty() {
                out.push((a as f64 / SR as f64, b as f64 / SR as f64, text));
            }
        }
        Ok(out)
    }
}

static DEPTH: Mutex<[usize; 2]> = Mutex::new([0, 0]);
#[must_use]
pub struct Priority(usize);
pub fn background_priority() -> Priority {
    Priority::enter(true)
}
impl Priority {
    fn enter(background: bool) -> Self {
        let guard = Self(usize::from(background));
        guard.adjust(|n| n + 1);
        guard
    }
    fn adjust(&self, f: impl FnOnce(usize) -> usize) {
        let mut depth = DEPTH.lock();
        let low = |d: &[usize; 2]| d[0] == 0 && d[1] > 0;
        let was = low(&depth);
        depth[self.0] = f(depth[self.0]);
        if was != low(&depth) {
            set_priority(if was { 0x20 } else { 0x4000 })
        }
    }
}
impl Drop for Priority {
    fn drop(&mut self) {
        self.adjust(|n| n - 1)
    }
}

fn set_priority(_class: u32) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass};
        if SetPriorityClass(GetCurrentProcess(), _class) == 0 {
            eprintln!("STT priority: {}", std::io::Error::last_os_error());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spacing() {
        assert_eq!(fix_spacing(" we agreed on$42,000 "), "we agreed on $42,000");
        assert_eq!(fix_spacing("x£3 y€5 4$"), "x £3 y €5 4$");
    }
    #[test]
    fn skips_short_and_silent_audio() -> Result<()> {
        let t = Transcriber::new(MODEL, "int8", 4, 0.);
        assert_eq!(t.transcribe(&[0.1; 3999])?, "");
        assert_eq!(t.transcribe(&[0.; 16000])?, "");
        assert!(t.transcribe_segments(&[0.; 3999])?.is_empty());
        assert!(!t.loaded());
        Ok(())
    }
    #[test]
    fn model_lifecycle() -> Result<()> {
        let asr = model::cache(model::ASR)?;
        if !yappr_ort::dll()?.is_file()
            || !model::cache(model::VAD)?.join("silero_vad.onnx").is_file()
            || [
                "encoder-model.int8.onnx",
                "decoder_joint-model.int8.onnx",
                "vocab.txt",
            ]
            .iter()
            .any(|f| !asr.join(f).is_file())
        {
            eprintln!("Skipping lifecycle test: cached Parakeet, Silero, or ONNX Runtime missing");
            return Ok(());
        }
        let t = Transcriber::new(MODEL, "int8", 4, 0.);
        let lines = Arc::new(Mutex::new(vec![]));
        let sink = lines.clone();
        t.on_lifecycle(move |line| sink.lock().push(line));
        t.pin();
        t.preload_async().join().unwrap()?;
        assert!(t.loaded());
        assert!(t.transcribe_segments(&[0.; 16000])?.is_empty());
        let dictation = t.clone();
        {
            let mut s = t.0.state.lock();
            s.idle_minutes = 1.;
            s.last = Instant::now() - Duration::from_secs(61);
            s.unload_if_idle();
        }
        assert!(dictation.loaded());
        dictation.ensure_loaded()?;
        t.unpin();
        {
            let mut s = t.0.state.lock();
            s.last = Instant::now() - Duration::from_secs(61);
            s.unload_if_idle();
        }
        assert!(!dictation.loaded());
        t.unpin();
        t.unload();
        assert!(!t.loaded());
        let lines = lines.lock();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].starts_with("STT model loaded in "));
        assert_eq!(lines[1], "STT model unloaded (idle)");
        Ok(())
    }
    #[test]
    fn numpy_features() {
        let read = |path| {
            std::fs::read(path).map(|v| {
                v.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b))
                    .collect::<Vec<_>>()
            })
        };
        let Ok(reference) = read("../../target/reference_features.f32") else {
            eprintln!("Skipping NumPy check: run tests/features.py");
            return;
        };
        let actual = features::features(&read("../../target/corpus/005.f32").unwrap());
        assert_eq!(actual.len(), reference.len());
        let max = actual
            .iter()
            .zip(reference)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        eprintln!("Max absolute feature error {max}");
        assert!(max < 0.0001);
    }
}

#[cfg(all(windows, test))]
#[test]
fn nested_priority() {
    use windows_sys::Win32::System::Threading::*;
    let priority = || unsafe { GetPriorityClass(GetCurrentProcess()) };
    let outer = background_priority();
    assert_eq!(priority(), BELOW_NORMAL_PRIORITY_CLASS);
    {
        let _inner = background_priority();
        assert_eq!(priority(), BELOW_NORMAL_PRIORITY_CLASS);
    }
    assert_eq!(priority(), BELOW_NORMAL_PRIORITY_CLASS);
    {
        let _dictation = Priority::enter(false);
        assert_eq!(priority(), NORMAL_PRIORITY_CLASS);
        let _another = background_priority();
        assert_eq!(priority(), NORMAL_PRIORITY_CLASS);
    }
    assert_eq!(priority(), BELOW_NORMAL_PRIORITY_CLASS);
    drop(outer);
    assert_eq!(priority(), NORMAL_PRIORITY_CLASS);
}
