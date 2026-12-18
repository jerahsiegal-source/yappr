//! The Kokoro voice: loads once, synthesizes one chunk at a time (thread-safe), cancellable.
//! Port of `tts.Voice`.

use crate::espeak::Espeak;
use crate::kokoro::{self, Model, Style, Terminated};
use crate::{clamp_speed, DEFAULT_VOICE, KEEPALIVE_S, VOICES};
use anyhow::{anyhow, Context, Result};
use ort::session::RunOptions;
use parking_lot::{Mutex, RwLock};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct VoiceFiles {
    pub model: PathBuf,
    pub voices_dir: PathBuf,
    pub espeak_dll: PathBuf,
    pub espeak_data: PathBuf,
    /// Compact misaki lexicons (see `misaki::Lexicon`); `None` = espeak-only G2P.
    pub lexicon_dir: Option<PathBuf>,
}

/// Which G2P feeds the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum G2pMode {
    /// kokoro-onnx + phonemizer + espeak-ng en-us for every voice (the Python app, exactly).
    Espeak,
    /// misaki (Kokoro's own G2P): gold/silver lexicons, en-us for a*/am_* voices, en-gb for b*_ voices,
    /// espeak fallback mapped to misaki symbols.
    Misaki,
}

#[derive(Debug)]
pub enum SynthError {
    Cancelled,
    Failed(anyhow::Error),
}

impl std::fmt::Display for SynthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SynthError::Cancelled => write!(f, "cancelled"),
            SynthError::Failed(e) => write!(f, "{e:#}"),
        }
    }
}
impl std::error::Error for SynthError {}

/// What the Reader needs from a voice (the real [`Voice`] or a test fake).
pub trait Synth: Send + Sync {
    /// 24 kHz mono float32 audio for `text`.
    fn synth(&self, text: &str, voice: &str, speed: f64) -> Result<Vec<f32>, SynthError>;
    /// Stop the synthesis running right now (if any); it returns `Cancelled`.
    fn cancel(&self) {}
    fn keepalive(&self) {}
    fn loaded(&self) -> bool {
        true
    }
}

struct Loaded {
    model: Model,
    styles: HashMap<String, Style>,
    espeak: &'static Espeak,
    misaki: Option<crate::misaki::G2p>,
}

struct CancelState {
    seq: u64,
    opts: Option<Arc<RunOptions>>,
}

pub struct Voice {
    files: Box<dyn Fn() -> Result<VoiceFiles> + Send + Sync>,
    threads: usize,
    loaded: RwLock<Option<Arc<Loaded>>>,
    load_lock: Mutex<()>,
    lock: Mutex<()>, // one synthesis at a time
    cancel: Mutex<CancelState>,
    last_used: Mutex<Instant>,
    mode: Mutex<G2pMode>,
    sentence_pause: f64,
    clause_pause: f64,
}

impl Voice {
    pub fn new(files: Box<dyn Fn() -> Result<VoiceFiles> + Send + Sync>, threads: usize) -> Arc<Self> {
        Arc::new(Voice {
            files,
            threads,
            loaded: RwLock::new(None),
            load_lock: Mutex::new(()),
            lock: Mutex::new(()),
            cancel: Mutex::new(CancelState { seq: 0, opts: None }),
            last_used: Mutex::new(Instant::now()),
            mode: Mutex::new(G2pMode::Misaki),
            sentence_pause: 0.25,
            clause_pause: 0.1,
        })
    }

    /// Choose the G2P (default: misaki when lexicons are available, else espeak).
    pub fn set_g2p(&self, mode: G2pMode) {
        *self.mode.lock() = mode;
    }

    pub fn g2p(&self) -> G2pMode {
        let m = *self.mode.lock();
        match (m, self.loaded.read().as_ref()) {
            (G2pMode::Misaki, Some(l)) if l.misaki.is_none() => G2pMode::Espeak,
            _ => m,
        }
    }

    pub fn loaded(&self) -> bool {
        self.loaded.read().is_some()
    }

    pub fn ensure_loaded(&self) -> Result<()> {
        let _g = self.load_lock.lock();
        if self.loaded.read().is_some() {
            return Ok(());
        }
        let t = Instant::now();
        let files = (self.files)()?;
        let mut styles = HashMap::new();
        for (v, _) in VOICES {
            styles.insert(v.to_string(), Style::load(&files.voices_dir.join(format!("{v}.bin")))?);
        }
        let espeak = Espeak::global(&files.espeak_dll, &files.espeak_data)?;
        let misaki = match &files.lexicon_dir {
            Some(d) => match crate::misaki::G2p::load(d) {
                Ok(g) => Some(g),
                Err(e) => {
                    log::warn!("misaki lexicons unavailable, using espeak G2P: {e:#}");
                    None
                }
            },
            None => None,
        };
        // memory arena stays on: without it every new chunk length re-allocates and synthesis is slower
        let model = Model::load(&files.model, self.threads)?;
        let loaded = Arc::new(Loaded { model, styles, espeak, misaki });
        // warm-up
        let opts = RunOptions::new().map_err(|e| anyhow!("{e}"))?;
        self.run(&loaded, "Ready.", DEFAULT_VOICE, 1.0, &opts, &|| false).context("voice warm-up")?;
        *self.loaded.write() = Some(loaded);
        *self.last_used.lock() = Instant::now();
        log::info!("voice model loaded in {:.1}s", t.elapsed().as_secs_f64());
        Ok(())
    }

    pub fn preload_async(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("tts-load".into())
            .spawn(move || {
                if let Err(e) = me.ensure_loaded() {
                    log::error!("voice model load failed: {e:#}");
                }
            })
            .ok();
    }

    fn lang_for(voice: &str) -> &'static str {
        if voice.starts_with('b') {
            "en-gb"
        } else {
            "en-us"
        }
    }

    fn phonemes_with(&self, l: &Loaded, text: &str, voice: &str) -> Result<String> {
        let mode = *self.mode.lock();
        match (&l.misaki, mode) {
            (Some(m), G2pMode::Misaki) => {
                let ps = m.phonemize(text, Self::lang_for(voice) == "en-gb", l.espeak)?;
                let filtered: String = ps.chars().filter(|&c| crate::kokoro::in_vocab(c)).collect();
                Ok(crate::pyre::strip(&filtered).to_string())
            }
            _ => crate::g2p::espeak_phonemes(l.espeak, text, "en-us"),
        }
    }

    /// The phonemes the model is fed for `text` with `voice` (loads the voice if needed).
    pub fn phonemes(&self, text: &str, voice: &str) -> Result<String> {
        self.ensure_loaded()?;
        let l = self.loaded.read().clone().unwrap();
        self.phonemes_with(&l, text, voice)
    }

    fn run(
        &self,
        l: &Loaded,
        text: &str,
        voice: &str,
        speed: f64,
        opts: &RunOptions,
        terminated: &dyn Fn() -> bool,
    ) -> Result<Vec<f32>> {
        let style = l.styles.get(voice).or_else(|| l.styles.get(DEFAULT_VOICE)).unwrap();
        let ph = self.phonemes_with(l, text, voice)?;
        kokoro::synth_phonemes(&l.model, &ph, style, speed, opts, terminated, self.sentence_pause, self.clause_pause)
    }

    /// Synthesize given phonemes directly (tests / A-B tools).
    pub fn synth_phonemes(&self, phonemes: &str, voice: &str, speed: f64) -> Result<Vec<f32>> {
        self.ensure_loaded()?;
        let l = self.loaded.read().clone().unwrap();
        let style = l.styles.get(voice).or_else(|| l.styles.get(DEFAULT_VOICE)).unwrap();
        let opts = RunOptions::new().map_err(|e| anyhow!("{e}"))?;
        let _g = self.lock.lock();
        kokoro::synth_phonemes(&l.model, phonemes, style, speed, &opts, &|| false, self.sentence_pause, self.clause_pause)
    }

    /// 24 kHz mono audio for `text`; `Cancelled` if `cancel()` lands after this call started.
    pub fn synth(&self, text: &str, voice: &str, speed: f64) -> Result<Vec<f32>, SynthError> {
        let seq = self.cancel.lock().seq; // a cancel() from now on applies to this call, even before it runs
        self.ensure_loaded().map_err(SynthError::Failed)?;
        let l = self.loaded.read().clone().ok_or_else(|| SynthError::Failed(anyhow!("voice not loaded")))?;
        let _g = self.lock.lock();
        let opts = {
            let mut c = self.cancel.lock();
            if c.seq != seq {
                return Err(SynthError::Cancelled);
            }
            let o = Arc::new(RunOptions::new().map_err(|e| SynthError::Failed(anyhow!("{e}")))?);
            c.opts = Some(o.clone());
            o
        };
        let terminated = || self.cancel.lock().seq != seq;
        let r = self.run(&l, text, voice, clamp_speed(speed), &opts, &terminated);
        self.cancel.lock().opts = None;
        *self.last_used.lock() = Instant::now();
        match r {
            Ok(a) => Ok(a),
            Err(e) if terminated() || e.downcast_ref::<Terminated>().is_some() => Err(SynthError::Cancelled),
            Err(e) => Err(SynthError::Failed(e)),
        }
    }

    pub fn cancel(&self) {
        let mut c = self.cancel.lock();
        c.seq += 1;
        if let Some(o) = &c.opts {
            let _ = o.terminate();
        }
    }

    pub fn keepalive(&self) {
        if self.loaded() && self.last_used.lock().elapsed().as_secs_f64() > KEEPALIVE_S {
            let _ = self.synth("Hi.", DEFAULT_VOICE, 1.0);
        }
    }

    /// Test hook: simulate `ensure_loaded` racing with `cancel` (see test_cancel_just_before_synthesis).
    #[doc(hidden)]
    pub fn cancel_seq(&self) -> u64 {
        self.cancel.lock().seq
    }
}

impl Synth for Voice {
    fn synth(&self, text: &str, voice: &str, speed: f64) -> Result<Vec<f32>, SynthError> {
        Voice::synth(self, text, voice, speed)
    }
    fn cancel(&self) {
        Voice::cancel(self)
    }
    fn keepalive(&self) {
        Voice::keepalive(self)
    }
    fn loaded(&self) -> bool {
        Voice::loaded(self)
    }
}

/// Model + voice files where the Python app keeps them (Hugging Face cache) and espeak-ng from the
/// Python venv's espeakng_loader; used by tools/tests. The app passes its own paths.
pub fn default_files() -> Result<VoiceFiles> {
    let snap = std::env::var("YAPPR_KOKORO_DIR").map(PathBuf::from).unwrap_or_else(|_| {
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        PathBuf::from(home).join(
            r".cache\huggingface\hub\models--onnx-community--Kokoro-82M-v1.0-ONNX\snapshots\1939ad2a8e416c0acfeecc08a694d14ef25f2231",
        )
    });
    let model_file = std::env::var("YAPPR_KOKORO_MODEL").unwrap_or_else(|_| crate::MODEL_FILE.to_string());
    let espeak_dir = std::env::var("YAPPR_ESPEAK_DIR").map(PathBuf::from).unwrap_or_else(|_| {
        // where the app installs it (yappr.exe --download-models)
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Yappr").join("espeak-ng")
    });
    let lex = std::env::var("YAPPR_LEXICON_DIR").map(PathBuf::from).ok().or_else(|| {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data").join("lexicon");
        d.join("us_gold.lex").is_file().then_some(d)
    });
    Ok(VoiceFiles {
        model: snap.join(model_file),
        voices_dir: snap.join("voices"),
        espeak_dll: espeak_dir.join("espeak-ng.dll"),
        espeak_data: espeak_dir.join("espeak-ng-data"),
        lexicon_dir: lex,
    })
}
