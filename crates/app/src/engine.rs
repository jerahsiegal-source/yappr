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
