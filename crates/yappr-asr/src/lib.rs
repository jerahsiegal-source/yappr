//! yappr-asr: local speech-to-text (port of `yappr/stt.py`; see docs/rust-architecture.md).
//!
//! Parakeet TDT 0.6B v2 (int8 ONNX) + Silero VAD through ONNX Runtime (`ort`), reproducing onnx-asr 0.12 on CPU:
//! NumPy NeMo preprocessor, TDT greedy decoding, Silero segmentation and merging. Audio never leaves the machine.
//! The model is loaded on demand and unloaded after an idle period so the app stays small in the background.

mod dsp;
mod features;
mod onnx;
mod tdt;
mod vad;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use anyhow::Result;
use parking_lot::Mutex;

pub use onnx::ort_env;

const SR: usize = 16_000;
const IDLE_CHECK: Duration = Duration::from_secs(15);

/// Paths of the model files (resolved lazily, at load time, so the app can download them first).
#[derive(Clone, Debug)]
pub struct AsrFiles {
    pub encoder: PathBuf,
    pub decoder_joint: PathBuf,
    pub vocab: PathBuf,
    pub vad: PathBuf,
}

pub const PARAKEET_REPO: &str = "istupakov/parakeet-tdt-0.6b-v2-onnx";
pub const SILERO_REPO: &str = "istupakov/silero-vad-onnx";

/// The Hugging Face hub cache folder (`HF_HUB_CACHE`, else `HF_HOME/hub`, else `~/.cache/huggingface/hub`),
/// where the Python app's onnx-asr downloads live.
pub fn hf_hub_cache() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("HF_HUB_CACHE")
        .or_else(|| var("HF_HOME").map(|h| h.join("hub")))
        .or_else(|| var("USERPROFILE").or_else(|| var("HOME")).map(|h| h.join(".cache").join("huggingface").join("hub")))
}

/// The snapshot folder of `repo` in the hub cache (the `refs/main` revision, else any snapshot).
pub fn hf_snapshot(repo: &str) -> Option<PathBuf> {
    let root = hf_hub_cache()?.join(format!("models--{}", repo.replace('/', "--")));
    if let Ok(rev) = std::fs::read_to_string(root.join("refs").join("main")) {
        let p = root.join("snapshots").join(rev.trim());
        if p.is_dir() {
            return Some(p);
        }
    }
    std::fs::read_dir(root.join("snapshots")).ok()?.flatten().map(|e| e.path()).find(|p| p.is_dir())
}

impl AsrFiles {
    /// The int8 Parakeet + Silero files already downloaded into the Hugging Face cache, if complete.
    pub fn from_hf_cache() -> Result<AsrFiles> {
        let asr = hf_snapshot(PARAKEET_REPO).ok_or_else(|| anyhow::anyhow!("{PARAKEET_REPO} is not downloaded"))?;
        let vad = hf_snapshot(SILERO_REPO).ok_or_else(|| anyhow::anyhow!("{SILERO_REPO} is not downloaded"))?;
        let f = AsrFiles {
            encoder: asr.join("encoder-model.int8.onnx"),
            decoder_joint: asr.join("decoder_joint-model.int8.onnx"),
            vocab: asr.join("vocab.txt"),
            vad: vad.join("silero_vad.onnx"),
        };
        for p in [&f.encoder, &f.decoder_joint, &f.vocab, &f.vad] {
            if !p.is_file() {
                anyhow::bail!("missing model file {}", p.display());
            }
        }
        Ok(f)
    }
}

/// Small model quirks: `on$42` -> `on $42` (`re.sub(r"(?<=[A-Za-z])(?=[$€£])", " ", text).strip()`).
pub fn fix_spacing(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut prev: Option<char> = None;
    for c in text.chars() {
        if matches!(c, '$' | '€' | '£') && prev.is_some_and(|p| p.is_ascii_alphabetic()) {
            out.push(' ');
        }
        out.push(c);
        prev = Some(c);
    }
    // str.strip(): Unicode whitespace plus the \x1c-\x1f separators Python also counts as space
    out.trim_matches(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)).to_string()
}

struct Loaded {
    model: Option<Arc<tdt::Tdt>>,
    vad: Option<Arc<Mutex<vad::Silero>>>,
}

/// The speech-to-text engine. Thread-safe; share it through `Arc`.
pub struct Transcriber {
    files: Box<dyn Fn() -> Result<AsrFiles> + Send + Sync>,
    threads: usize,
    idle_unload_s: Mutex<f64>,
    load_lock: Mutex<Loaded>,
    run_lock: Mutex<()>,
    last_used: Mutex<Instant>,
    users: Mutex<usize>, // long-running users (meetings) pin the model
    is_loaded: AtomicBool, // lock-free `loaded()`: never blocks behind a load in progress
}

impl Transcriber {
    /// `idle_unload_s`: unload after this many idle seconds (0 = never). Starts the idle watcher thread
    /// (checks every 15 s; it ends when the transcriber is dropped).
    pub fn new(files: Box<dyn Fn() -> Result<AsrFiles> + Send + Sync>, threads: usize, idle_unload_s: f64) -> Arc<Self> {
        let me = Arc::new(Self {
            files,
            threads: threads.max(1),
            idle_unload_s: Mutex::new(idle_unload_s),
            load_lock: Mutex::new(Loaded { model: None, vad: None }),
            run_lock: Mutex::new(()),
            last_used: Mutex::new(Instant::now()),
            users: Mutex::new(0),
            is_loaded: AtomicBool::new(false),
        });
        let weak: Weak<Self> = Arc::downgrade(&me);
        let _ = std::thread::Builder::new().name("stt-idle".into()).spawn(move || loop {
            std::thread::sleep(IDLE_CHECK);
            match weak.upgrade() {
                Some(t) => t.idle_check(),
                None => return,
            }
        });
        me
    }

    fn touch(&self) {
        *self.last_used.lock() = Instant::now();
    }

    fn model(&self) -> Result<Arc<tdt::Tdt>> {
        let mut st = self.load_lock.lock();
        if st.model.is_none() {
            let t = Instant::now();
            let f = (self.files)()?;
            let m = tdt::Tdt::load(&f.encoder, &f.decoder_joint, &f.vocab, self.threads)?;
            // warm-up: the first inference is ~2x slower
            m.recognize(&vec![0.0f32; SR / 2])?;
            log::info!("STT model loaded in {:.1}s", t.elapsed().as_secs_f64());
            st.model = Some(Arc::new(m));
            self.is_loaded.store(true, Ordering::SeqCst);
        }
        self.touch();
        Ok(st.model.clone().expect("loaded"))
    }

    /// Load the model (and warm it up with 0.5 s of silence) if it isn't loaded yet.
    pub fn ensure_loaded(&self) -> Result<()> {
        self.model().map(|_| ())
    }

    pub fn preload_async(self: &Arc<Self>) {
        let me = Arc::clone(self);
        let _ = std::thread::Builder::new().name("stt-preload".into()).spawn(move || {
            if let Err(e) = me.ensure_loaded() {
                log::warn!("STT preload failed: {e:#}");
            }
        });
    }

    pub fn loaded(&self) -> bool {
        self.is_loaded.load(Ordering::SeqCst)
    }

    pub fn pin(&self) {
        *self.users.lock() += 1;
    }

    pub fn unpin(&self) {
        let mut u = self.users.lock();
        *u = u.saturating_sub(1);
        drop(u);
        self.touch();
    }

    pub fn unload(&self) {
        let (model, vad) = {
            let mut st = self.load_lock.lock();
            let _run = self.run_lock.lock();
            self.is_loaded.store(false, Ordering::SeqCst);
            (st.model.take(), st.vad.take())
        };
        drop((model, vad));
        log::info!("STT model unloaded (idle)");
    }

    /// 0 = keep loaded forever.
    pub fn set_idle_unload_s(&self, s: f64) {
        *self.idle_unload_s.lock() = s;
    }

    /// One pass of the idle watcher (it runs this every 15 s).
    #[doc(hidden)]
    pub fn idle_check(&self) {
        let limit = *self.idle_unload_s.lock();
        if self.loaded()
            && limit > 0.0
            && *self.users.lock() == 0
            && self.last_used.lock().elapsed().as_secs_f64() > limit
        {
            self.unload();
        }
    }

    /// `model.recognize(audio)` without trimming or `fix_spacing` (parity tests and benchmarks).
    #[doc(hidden)]
    pub fn recognize_raw(&self, audio16k: &[f32]) -> Result<String> {
        let model = self.model()?;
        let _run = self.run_lock.lock();
        model.recognize(audio16k)
    }

    /// Dictation: trims leading/trailing silence; less than 0.25 s of audio left gives "".
    pub fn transcribe(&self, audio16k: &[f32]) -> Result<String> {
        let audio = dsp::trim_silence(audio16k);
        if (audio.len() as f64) < SR as f64 * 0.25 {
            return Ok(String::new());
        }
        let model = self.model()?;
        let text = {
            let _run = self.run_lock.lock();
            model.recognize(audio)?
        };
        self.touch();
        Ok(fix_spacing(&text))
    }

    /// Long audio -> `[(start_s, end_s, text)]`, using Silero VAD to split speech. The run lock is taken per
    /// segment, so a dictation can slip in between meeting segments.
    pub fn transcribe_segments(&self, audio16k: &[f32]) -> Result<Vec<(f64, f64, String)>> {
        if (audio16k.len() as f64) < SR as f64 * 0.25 {
            return Ok(Vec::new());
        }
        let model = self.model()?;
        let vad = {
            let mut st = self.load_lock.lock();
            if st.vad.is_none() {
                let f = (self.files)()?;
                st.vad = Some(Arc::new(Mutex::new(vad::Silero::load(&f.vad)?)));
            }
            st.vad.clone().expect("loaded")
        };
        let mut stream = vad::SegmentStream::new(audio16k, vad::MergeParams::yappr());
        let mut out = Vec::new();
        loop {
            let seg = {
                let _run = self.run_lock.lock();
                let Some((s, e)) = stream.next_segment(&mut vad.lock())? else { break };
                let a = (s.max(0) as usize).min(audio16k.len());
                let b = (e.max(0) as usize).min(audio16k.len());
                (s, e, model.recognize(&audio16k[a..b.max(a)])?)
            };
            let txt = fix_spacing(&seg.2);
            if !txt.is_empty() {
                out.push((seg.0 as f64 / SR as f64, seg.1 as f64 / SR as f64, txt));
            }
        }
        self.touch();
        Ok(out)
    }
}

static BG_DEPTH: Mutex<usize> = Mutex::new(0);

/// RAII guard: run heavy background work (meeting transcription) politely. While any guard lives the process
/// runs at below-normal priority, so the apps in use get the CPU first (depth-counted, like Python's
/// `background_priority`). EcoQoS is deliberately not used: it pinned the work to slow cores.
pub struct BackgroundPriority(());

impl BackgroundPriority {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let mut d = BG_DEPTH.lock();
        *d += 1;
        if *d == 1 {
            set_background(true);
        }
        BackgroundPriority(())
    }
}

impl Drop for BackgroundPriority {
    fn drop(&mut self) {
        let mut d = BG_DEPTH.lock();
        *d = d.saturating_sub(1);
        if *d == 0 {
            set_background(false);
        }
    }
}

#[cfg(windows)]
fn set_background(on: bool) {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    };
    let class = if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
    // SAFETY: plain Win32 call on the current-process pseudo handle.
    if let Err(e) = unsafe { SetPriorityClass(GetCurrentProcess(), class) } {
        log::warn!("SetPriorityClass failed: {e}");
    }
}

#[cfg(not(windows))]
fn set_background(_on: bool) {}

#[doc(hidden)]
pub mod internals {
    //! Exposed for the parity tests and the benchmark only.
    pub use crate::dsp::trim_silence_range;
    pub use crate::features::Preprocessor;
    pub use crate::tdt::{decode_spaces, Tdt};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_spacing_like_python() {
        assert_eq!(fix_spacing("It costs on$42 and€5 or £3"), "It costs on $42 and €5 or £3");
        assert_eq!(fix_spacing("  hi 5$ \n"), "hi 5$");
        assert_eq!(fix_spacing(""), "");
    }

    #[test]
    fn background_priority_nests() {
        let a = BackgroundPriority::new();
        let b = BackgroundPriority::new();
        assert_eq!(*BG_DEPTH.lock(), 2);
        drop(a);
        assert_eq!(*BG_DEPTH.lock(), 1);
        drop(b);
        assert_eq!(*BG_DEPTH.lock(), 0);
    }
}
