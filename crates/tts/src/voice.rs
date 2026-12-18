use crate::{clamp_speed, speech_text::rx};
use anyhow::{ensure, Context, Result};
use libloading::Library;
use regex::{Captures, Regex};
use std::{
    collections::HashMap,
    ffi::{c_char, CStr, CString},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    thread,
    time::{Duration, Instant},
};
use yappr_ort::ort::{
    self,
    session::{RunOptions, Session},
    value::Tensor,
};

pub const DEFAULT_VOICE: &str = "af_heart";
pub const VOICES: [(&str, &str); 8] = [
    ("af_heart", "Heart (US, female)"),
    ("af_bella", "Bella (US, female)"),
    ("af_nicole", "Nicole (US, female, soft)"),
    ("am_michael", "Michael (US, male)"),
    ("am_fenrir", "Fenrir (US, male)"),
    ("am_puck", "Puck (US, male)"),
    ("bf_emma", "Emma (UK, female)"),
    ("bm_george", "George (UK, male)"),
];
pub const MODEL_REPO: &str = "onnx-community/Kokoro-82M-v1.0-ONNX";
pub const MODEL_FILE: &str = "onnx/model_quantized.onnx";

pub fn normalize(s: &str) -> String {
    let s = rx!(r"\$([0-9][0-9,]*)(?:\.(\d\d))?\b").replace_all(s, |m: &Captures| {
        let dollars = m[1].replace(',', "");
        let cents = m
            .get(2)
            .and_then(|x| x.as_str().parse::<u8>().ok())
            .unwrap_or_default();
        let mut text = format!("{dollars} dollar{}", if dollars == "1" { "" } else { "s" });
        if cents > 0 {
            text += &format!(" and {cents} cent{}", if cents == 1 { "" } else { "s" })
        }
        text
    });
    let s = rx!(r"\b(1[012]|0?[1-9])/(3[01]|[12][0-9]|0?[1-9])/(\d{4})\b").replace_all(
        &s,
        |m: &Captures| {
            let month = [
                "",
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ][m[1].parse::<usize>().unwrap()];
            let d = m[2].parse::<u8>().unwrap();
            let suffix = match d {
                1 | 21 | 31 => "st",
                2 | 22 => "nd",
                3 | 23 => "rd",
                _ => "th",
            };
            format!("{month} {d}{suffix}, {}", &m[3])
        },
    );
    let s = rx!(r"\b(\d{1,2}):([0-5])(\d)\b").replace_all(&s, |m: &Captures| {
        let min = match (&m[2], &m[3]) {
            ("0", "0") => "o'clock".into(),
            ("0", x) => format!("oh {x}"),
            (x, y) => format!("{x}{y}"),
        };
        format!("{} {min}", &m[1])
    });
    let s = rx!(r"\b(\d+) *(km|kg|ms|GB|MB)\b").replace_all(&s, |m: &Captures| {
        let unit = match &m[2] {
            "km" => "kilometer",
            "kg" => "kilogram",
            "ms" => "millisecond",
            "GB" => "gigabyte",
            _ => "megabyte",
        };
        format!("{} {unit}{}", &m[1], if &m[1] == "1" { "" } else { "s" })
    });
    let s = rx!(r"\b(?:API|CPU|AI|USB|URL|PDF|HTML|AM|PM)\b").replace_all(&s, |m: &Captures| {
        m[0].chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    });
    let s = rx!(r"\bDr\. ").replace_all(&s, "Doctor ");
    rx!(r"([\w.+-]*)@([\w.-]*\w)")
        .replace_all(&s, |m: &Captures| {
            format!(
                "{} at {}",
                m[1].replace('.', " dot "),
                m[2].replace('.', " dot ")
            )
        })
        .into_owned()
}

// espeak uses a process-global translator and returns a borrowed buffer.
static ESPEAK: Mutex<Option<Library>> = Mutex::new(None);
fn phonemes(dir: &Path, text: &str, uk: bool) -> Result<String> {
    let mut guard = ESPEAK.lock().unwrap();
    // SAFETY: the lock spans initialization, voice selection and copying every
    // borrowed result. Both input buffers stay live throughout each native call.
    unsafe {
        if guard.is_none() {
            ensure!(dir.is_absolute(), "eSpeak requires an absolute path");
            ensure!(
                dir.join("espeak-ng-data/en_dict").is_file(),
                "Missing espeak-ng-data"
            );
            let lib = Library::new(dir.join("espeak-ng.dll"))?;
            let init = lib.get::<unsafe extern "C" fn(i32, i32, *const c_char, i32) -> i32>(
                b"espeak_Initialize",
            )?;
            let path = CString::new(dir.to_string_lossy().as_bytes())?;
            ensure!(
                init(2, 0, path.as_ptr(), 0x8000) > 0,
                "eSpeak initialization failed"
            );
            *guard = Some(lib);
        }
        let lib = guard.as_ref().unwrap();
        let set =
            lib.get::<unsafe extern "C" fn(*const c_char) -> i32>(b"espeak_SetVoiceByName")?;
        ensure!(
            set(if uk { c"en" } else { c"en-us" }.as_ptr()) == 0,
            "English voice unavailable"
        );
        let ipa = lib.get::<unsafe extern "C" fn(*mut *const c_char, i32, i32) -> *const c_char>(
            b"espeak_TextToPhonemes",
        )?;
        let mut out = String::new();
        let mut pos = 0;
        for m in rx!(r#"[;:,!?…—"“”()]|\.(?:[^\d]|\z)"#)
            .find_iter(text)
            .map(|m| m.start())
            .chain([text.len()])
        {
            if m < pos {
                continue;
            }
            let part = &text[pos..m];
            if !out.is_empty() && part.starts_with(char::is_whitespace) {
                out.push(' ')
            }
            if !part.trim().is_empty() {
                let buf = CString::new(part.trim())?;
                let mut ptr = buf.as_ptr();
                while !ptr.is_null() {
                    let prev = ptr;
                    let p = ipa(&mut ptr, 1, 2 | (95 << 8));
                    ensure!(!p.is_null() && ptr != prev, "eSpeak translation failed");
                    out.push_str(CStr::from_ptr(p).to_str()?.trim());
                    if !ptr.is_null() {
                        out.push(' ')
                    }
                }
            }
            if let Some(c) = text[m..].chars().next() {
                out.push(c);
                pos = m + c.len_utf8()
            }
        }
        Ok(out.chars().filter(|c| VOCAB.contains_key(c)).collect())
    }
}
static VOCAB: LazyLock<HashMap<char, i64>> = LazyLock::new(|| {
    include_str!("vocab.txt")
        .chars()
        .enumerate()
        .filter(|(_, c)| *c != '~')
        .map(|(i, c)| (c, i as i64))
        .collect()
});

struct Model {
    session: Session,
    styles: HashMap<String, Vec<f32>>,
    last: Instant,
}
pub struct Voice {
    from_hub: bool,
    pub snapshot: PathBuf,
    pub espeak: PathBuf,
    pub model_file: PathBuf,
    pub threads: usize,
    model: Mutex<Option<Model>>,
    ready: std::sync::atomic::AtomicBool,
    cancel: Mutex<(u64, Option<Arc<RunOptions>>)>,
}
const WARM_AFTER: Duration = Duration::from_secs(600);
#[test]
fn warm_interval() {
    assert_eq!(WARM_AFTER, Duration::from_secs(10 * 60));
}
#[test]
fn fixes1_loading_status() {
    let voice = Arc::new(Voice::new("", ""));
    let _guard = voice.model.lock().unwrap();
    let v = voice.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(v.loaded());
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(1)), Ok(false));
}
impl Voice {
    pub fn new(snapshot: impl Into<PathBuf>, espeak: impl Into<PathBuf>) -> Self {
        Self {
            from_hub: false,
            snapshot: snapshot.into(),
            espeak: espeak.into(),
            model_file: MODEL_FILE.into(),
            threads: 6,
            model: Mutex::new(None),
            ready: Default::default(),
            cancel: Mutex::new((0, None)),
        }
    }
    const HUB: (&'static str, &'static str) =
        (MODEL_REPO, "1939ad2a8e416c0acfeecc08a694d14ef25f2231");
    pub fn cached(espeak: PathBuf) -> Result<Self> {
        let mut v = Self::new(yappr_ort::hub::cache(Self::HUB)?, espeak);
        v.from_hub = true;
        Ok(v)
    }
    fn load(&self) -> Result<Model> {
        if self.from_hub {
            yappr_ort::hub::file(Self::HUB, MODEL_FILE)?;
            for (id, _) in VOICES {
                yappr_ort::hub::file(Self::HUB, &format!("voices/{id}.bin"))?;
            }
        }
        let path = self.snapshot.join(&self.model_file);
        ensure!(path.is_file(), "Missing Kokoro model {}", path.display());
        let mut styles = HashMap::new();
        for (name, _) in VOICES {
            let data =
                std::fs::read(self.snapshot.join(format!("voices/{name}.bin"))).context(name)?;
            ensure!(data.len() == 510 * 256 * 4, "Invalid voice {name}");
            styles.insert(
                name.to_owned(),
                data.chunks(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                    .collect(),
            );
        }
        let arena = true;
        let session = Session::builder(yappr_ort::environment()?)?
            .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(arena).build()])
            .map_err(ort::Error::<()>::from)?
            .with_intra_threads(self.threads)
            .map_err(ort::Error::<()>::from)?
            .commit_from_file(path)?;
        yappr_ort::trace_session("Kokoro", self.threads, arena, "default");
        Ok(Model {
            session,
            styles,
            last: Instant::now(),
        })
    }
    pub fn preload_async(self: &Arc<Self>) -> thread::JoinHandle<Result<()>> {
        let v = self.clone();
        thread::spawn(move || v.ensure_loaded())
    }
    pub fn ensure_loaded(&self) -> Result<()> {
        let mut slot = self.model.lock().unwrap();
        if slot.is_none() {
            let mut model = self.load()?;
            self.run(&mut model, "Ready.", DEFAULT_VOICE, 1., &RunOptions::new()?)?;
            *slot = Some(model);
            self.ready.store(true, std::sync::atomic::Ordering::Release);
        }
        Ok(())
    }
    pub fn loaded(&self) -> bool {
        self.ready.load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn keepalive(&self) -> Result<()> {
        if self
            .model
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|m| m.last.elapsed() > WARM_AFTER)
        {
            self.synth("Hi.", DEFAULT_VOICE, 1.)?;
        }
        Ok(())
    }
    pub fn cancel(&self) {
        let mut g = self.cancel.lock().unwrap();
        g.0 += 1;
        if let Some(o) = &g.1 {
            let _ = o.terminate();
        }
    }
    pub(crate) fn sequence(&self) -> u64 {
        self.cancel.lock().unwrap().0
    }
    pub fn synth(&self, text: &str, voice: &str, speed: f32) -> Result<Vec<f32>> {
        self.synth_at(text, voice, speed, self.sequence())
    }
    pub(crate) fn check_cancel(&self, seq: u64) -> Result<()> {
        ensure!(self.sequence() == seq, "Cancelled");
        Ok(())
    }
    pub(crate) fn synth_at(
        &self,
        text: &str,
        voice: &str,
        speed: f32,
        seq: u64,
    ) -> Result<Vec<f32>> {
        self.check_cancel(seq)?;
        self.ensure_loaded()?;
        let mut model = self.model.lock().unwrap();
        let m = model.as_mut().unwrap();
        let options = Arc::new(RunOptions::new()?);
        {
            let mut g = self.cancel.lock().unwrap();
            ensure!(g.0 == seq, "Cancelled");
            g.1 = Some(options.clone())
        }
        let result = self.run(m, text, voice, speed, &options);
        self.cancel.lock().unwrap().1 = None;
        m.last = Instant::now();
        result
    }
    fn run(
        &self,
        m: &mut Model,
        text: &str,
        voice: &str,
        speed: f32,
        options: &RunOptions,
    ) -> Result<Vec<f32>> {
        let styles = m.styles.get(voice).unwrap_or(&m.styles[DEFAULT_VOICE]);
        let phones = phonemes(&self.espeak, &normalize(text), voice.starts_with('b'))?;
        let ids: Vec<_> = phones.trim().chars().map(|c| VOCAB[&c]).collect();
        let mut audio = vec![];
        for part in ids.chunks(510) {
            let start = (part.len() - 1) * 256;
            let style = Tensor::from_array(([1, 256], styles[start..start + 256].to_vec()))?;
            let input = Tensor::from_array(([1, part.len() + 2], [&[0], part, &[0]].concat()))?;
            let speed = Tensor::from_array(([1], vec![clamp_speed(speed)]))?;
            let outputs = m
                .session
                .run_with_options(ort::inputs![input, style, speed], options)?;
            let (_, data) = outputs[0].try_extract_tensor::<f32>()?;
            audio.extend_from_slice(&edges(data));
        }
        Ok(audio)
    }
}
fn edges(data: &[f32]) -> Vec<f32> {
    // Retain 12 ms of attack and 32 ms of release, fade only the outer 3 ms.
    let Some(first) = data.iter().position(|x| x.abs() > 0.002) else {
        return vec![];
    };
    let end = data.iter().rposition(|x| x.abs() > 0.002).unwrap();
    let mut x = data[first.saturating_sub(288)..(end + 768).min(data.len())].to_vec();
    let n = x.len();
    for i in 0..72.min(n / 2) {
        let gain = i as f32 / 72.;
        x[i] *= gain;
        x[n - 1 - i] *= gain
    }
    x
}
#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn baseline_phonemes() {
        let Ok(path) = std::env::var("ESPEAK_DIR") else {
            return;
        };
        // The Windows loader ships British English under lang/gmw/en.
        let british = phonemes(Path::new(&path), "car", true).unwrap();
        assert!(!british.is_empty());
        assert_ne!(british, phonemes(Path::new(&path), "car", false).unwrap());
        for (text, expected) in [
            (
                "Done. I fixed the paste bug in",
                "dˈʌn. aɪ fˈɪkst ðə pˈeɪst bˈʌɡ ˈɪn",
            ),
            ("Hello, how are you?", "həlˈoʊ, hˈaʊ ɑːɹ juː?"),
            ("a settings.json test", "ɐ sˈɛɾɪŋz.dʒˈeɪsˈɑːn tˈɛst"),
            (
                "The price was 42.50",
                "ðə pɹˈaɪs wʌz fˈɔːɹɾi tˈuː pɔɪnt fˈaɪv zˈiəɹoʊ",
            ),
        ] {
            assert_eq!(phonemes(Path::new(&path), text, false).unwrap(), expected)
        }
    }
}
