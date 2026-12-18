use anyhow::Result;
use std::time::Instant;
pub type Segment = (f32, f32, String);
pub trait Speech: Send + Sync {
    fn ensure_loaded(&self) -> Result<()>;
    fn preload_async(&self);
    fn loaded(&self) -> bool;
    fn pin(&self);
    fn unpin(&self);
    fn unload(&self);
    fn set_idle(&self, minutes: f64);
    fn transcribe(&self, a: &[f32]) -> Result<String>;
    fn transcribe_segments(&self, a: &[f32]) -> Result<Vec<Segment>>;
}
pub trait Reader: Send + Sync {
    fn error_reported(&self) -> bool {
        false
    }
    fn attach(&self, _app: Weak<App>) {}
    fn interrupt(&self) {
        self.stop()
    }
    fn preload_async(&self);
    fn loaded(&self) -> bool;
    fn active(&self) -> bool;
    fn stop(&self);
    fn toggle_pause(&self) -> bool;
    fn set_speed(&self, speed: f64);
    fn clean(&self, text: &str) -> String;
    fn speak(&self, text: &str, voice: &str, start: Instant) -> Result<()>;
    fn stats(&self) -> serde_json::Value;
}
// Only selected explicitly in disposable profiles.
#[derive(Default)]
pub struct Fixture(pub String, pub std::sync::atomic::AtomicBool);
impl Speech for Fixture {
    fn ensure_loaded(&self) -> Result<()> {
        anyhow::ensure!(!self.0.is_empty(), "Speech engine unavailable");
        Ok(())
    }
    fn preload_async(&self) {}
    fn loaded(&self) -> bool {
        !self.0.is_empty()
    }
    fn pin(&self) {}
    fn unpin(&self) {}
    fn unload(&self) {}
    fn set_idle(&self, _: f64) {}
    fn transcribe(&self, a: &[f32]) -> Result<String> {
        self.ensure_loaded()?;
        Ok(if a.is_empty() {
            String::new()
        } else {
            self.0.clone()
        })
    }
    fn transcribe_segments(&self, a: &[f32]) -> Result<Vec<Segment>> {
        let t = self.transcribe(a)?;
        Ok(if t.is_empty() {
            vec![]
        } else {
            vec![(0., a.len() as f32 / 16000., t)]
        })
    }
}
use std::sync::atomic::Ordering::SeqCst;
impl Reader for Fixture {
    fn preload_async(&self) {}
    fn loaded(&self) -> bool {
        !self.0.is_empty()
    }
    fn active(&self) -> bool {
        self.1.load(SeqCst)
    }
    fn stop(&self) {
        self.1.store(false, SeqCst)
    }
    fn toggle_pause(&self) -> bool {
        true
    }
    fn set_speed(&self, _: f64) {}
    fn clean(&self, t: &str) -> String {
        t.trim().into()
    }
    fn speak(&self, _: &str, _: &str, _: Instant) -> Result<()> {
        self.ensure_loaded()?;
        self.1.store(true, SeqCst);
        Ok(())
    }
    fn stats(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
}

use crate::runtime::{write_log, App};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, Weak},
};
use yappr_tts::{Stats, Voice};
impl Speech for yappr_stt::Transcriber {
    fn ensure_loaded(&self) -> Result<()> {
        self.ensure_loaded()
    }
    fn preload_async(&self) {
        self.preload_async();
    }
    fn loaded(&self) -> bool {
        self.loaded()
    }
    fn pin(&self) {
        self.pin();
        self.preload_async();
    }
    fn unpin(&self) {
        self.unpin()
    }
    fn unload(&self) {
        self.unload()
    }
    fn set_idle(&self, m: f64) {
        self.set_idle(m)
    }
    fn transcribe(&self, a: &[f32]) -> Result<String> {
        self.transcribe(a)
    }
    fn transcribe_segments(&self, a: &[f32]) -> Result<Vec<Segment>> {
        let _priority = yappr_stt::background_priority();
        Ok(self
            .transcribe_segments(a)?
            .into_iter()
            .map(|(s, e, t)| (s as f32, e as f32, t))
            .collect())
    }
}

pub(crate) struct Playback {
    voice: Arc<Voice>,
    reader: yappr_tts::Reader,
    speed: Mutex<f32>,
    app: Arc<OnceLock<Weak<App>>>,
    root: PathBuf,
}
fn report(how: &str, speed: f32, s: Stats) -> String {
    let first = s
        .first_synth_s
        .map_or_else(|| "None".into(), |v| format!("{v:.3}"));
    format!("read {how} at {speed:.1}x: {} chars, {} chunks, first audio {:.3}s (first synth {first}s), gaps {} ({:.2}s), device underflows {}, backend {}",s.chars,s.chunks,s.first_audio_s.unwrap_or(-1.),s.underruns,s.underrun_s,s.device_underflows,s.backend.unwrap_or("unknown"))
}
impl Playback {
    pub fn new(root: PathBuf, speed: f64) -> Result<Self> {
        let exe = std::env::current_exe()?;
        let bin = exe.parent().unwrap();
        let stable = bin
            .parent()
            .filter(|p| p.ends_with("versions"))
            .and_then(|p| p.parent())
            .unwrap_or(bin);
        let native = |key: &str, default: PathBuf| {
            std::env::var_os(key)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or(default)
        };
        let voice = Arc::new(Voice::cached(native("ESPEAK_DIR", stable.into()))?);
        let app = Arc::new(OnceLock::<Weak<App>>::new());
        let busy = app.clone();
        let ui = app.clone();
        let log = root.clone();
        let reader = yappr_tts::Reader::new(
            voice.clone(),
            native("PORTAUDIO_DLL", bin.join("libportaudio64bit.dll")),
            move |result| {
                if let Err(e) = result {
                    let (context, message) = playback_error(&e);
                    crate::runtime::write_source(&log, "ERROR", "playback", context);
                    if let Some(app) = ui.get().and_then(Weak::upgrade) {
                        app.toast(message, 4.)
                    }
                }
            },
            move || {
                busy.get()
                    .and_then(Weak::upgrade)
                    .is_some_and(|a| a.recording() || a.in_call())
            },
        );
        let log = root.clone();
        reader.on_stats(move |how, speed, s| write_log(&log, report(how, speed, s)));
        Ok(Self {
            voice,
            reader,
            speed: Mutex::new(speed as f32),
            app,
            root,
        })
    }
}
impl Reader for Playback {
    fn attach(&self, app: Weak<App>) {
        let _ = self.app.set(app);
    }
    fn preload_async(&self) {
        let start = Instant::now();
        let voice = self.voice.clone();
        let root = self.root.clone();
        std::thread::spawn(move || match voice.ensure_loaded() {
            Ok(()) => write_log(
                &root,
                format!(
                    "voice model loaded in {:.1}s",
                    start.elapsed().as_secs_f64()
                ),
            ),
            Err(e) => crate::runtime::write_source(
                &root,
                "ERROR",
                "playback",
                &format!(
                    "voice model load failed: {}",
                    yappr_core::llm::diagnostic(&e)
                ),
            ),
        });
    }
    fn error_reported(&self) -> bool {
        self.reader.error().is_some()
    }
    fn loaded(&self) -> bool {
        self.voice.loaded()
    }
    fn active(&self) -> bool {
        self.reader.active()
    }
    fn stop(&self) {
        self.reader.stop()
    }
    fn interrupt(&self) {
        self.reader.interrupt_for_dictation()
    }
    fn toggle_pause(&self) -> bool {
        self.reader.toggle_pause()
    }
    fn set_speed(&self, v: f64) {
        *self.speed.lock().unwrap() = v as f32;
        self.reader.set_speed(v as f32)
    }
    fn clean(&self, t: &str) -> String {
        yappr_tts::clean_for_speech(t)
    }
    fn speak(&self, text: &str, id: &str, start: Instant) -> Result<()> {
        let speed = *self.speed.lock().unwrap();
        anyhow::ensure!(
            self.reader.speak_at(text, id, speed, start),
            "Cannot start playback"
        );
        Ok(())
    }
    fn stats(&self) -> serde_json::Value {
        let s = self.reader.stats();
        serde_json::json!({"chars":s.chars,"chunks":s.chunks,"first_audio_s":s.first_audio_s,"first_synth_s":s.first_synth_s,"underruns":s.underruns,"underrun_s":s.underrun_s,"device_underflows":s.device_underflows,"backend":s.backend})
    }
}

pub(crate) fn playback_error(e: &anyhow::Error) -> (&'static str, &'static str) {
    if e.to_string() == "Voice synthesis failed" {
        (
            "voice model load failed",
            "Couldn't load the voice \u{2014} see the log",
        )
    } else {
        (
            "could not open the audio output",
            "Couldn't play sound \u{2014} check your speakers",
        )
    }
}
