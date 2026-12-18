//! espeak-ng loaded at run time (libloading) from the `espeak-ng.dll` + `espeak-ng-data` that ship
//! with the app (GPL-3.0, separate DLL, same files kokoro-onnx uses through espeakng_loader).
//!
//! Mirrors phonemizer's `EspeakWrapper`: `espeak_Initialize(AUDIO_OUTPUT_SYNCHRONOUS, 0, data, 0)`,
//! the voice chosen as the first non-mbrola voice whose language is the requested code, and
//! `espeak_TextToPhonemes(&ptr, espeakCHARS_UTF8, '_' << 8 | IPA)` called until the text is used up,
//! the clauses joined with spaces.

use anyhow::{anyhow, bail, Context, Result};
use libloading::Library;
use parking_lot::Mutex;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};

type FnInitialize = unsafe extern "C" fn(c_int, c_int, *const c_char, c_int) -> c_int;
type FnSetVoiceByName = unsafe extern "C" fn(*const c_char) -> c_int;
type FnTextToPhonemes = unsafe extern "C" fn(*mut *const c_void, c_int, c_int) -> *const c_char;
type FnListVoices = unsafe extern "C" fn(*const c_void) -> *const *const EspeakVoice;

#[repr(C)]
struct EspeakVoice {
    name: *const c_char,
    languages: *const c_char,
    identifier: *const c_char,
    gender: u8,
    age: u8,
    variant: u8,
    xx1: u8,
    score: c_int,
    spare: *mut c_void,
}

struct Inner {
    _lib: Library,
    set_voice: FnSetVoiceByName,
    text_to_phonemes: FnTextToPhonemes,
    voices: Vec<(String, String)>, // (language, identifier)
    current: Option<String>,
}

// espeak holds process-global state: every call goes through one lock.
unsafe impl Send for Inner {}

pub struct Espeak {
    inner: Mutex<Inner>,
}

static GLOBAL: once_cell::sync::OnceCell<Espeak> = once_cell::sync::OnceCell::new();

impl Espeak {
    /// The process-wide espeak instance (espeak-ng can only be initialised once per process).
    pub fn global(dll: &Path, data: &Path) -> Result<&'static Espeak> {
        GLOBAL.get_or_try_init(|| Espeak::load(dll, data))
    }

    fn load(dll: &Path, data: &Path) -> Result<Espeak> {
        let data = data_path_argument(data)?;
        unsafe {
            let lib = Library::new(dll).with_context(|| format!("failed to load espeak library {}", dll.display()))?;
            let init: FnInitialize = *lib.get(b"espeak_Initialize\0")?;
            let set_voice: FnSetVoiceByName = *lib.get(b"espeak_SetVoiceByName\0")?;
            let text_to_phonemes: FnTextToPhonemes = *lib.get(b"espeak_TextToPhonemes\0")?;
            let list: FnListVoices = *lib.get(b"espeak_ListVoices\0")?;
            let cdata = CString::new(data.to_string_lossy().as_bytes())?;
            if init(0x02, 0, cdata.as_ptr(), 0) <= 0 {
                bail!("failed to initialize espeak shared library");
            }
            let mut voices = Vec::new();
            let mut p = list(std::ptr::null());
            while !p.is_null() && !(*p).is_null() {
                let v = &**p;
                // languages: a priority byte, then the language name, NUL-terminated (first one only)
                let lang = CStr::from_ptr(v.languages.add(1)).to_string_lossy().into_owned();
                let ident = CStr::from_ptr(v.identifier).to_string_lossy().into_owned();
                voices.push((lang, ident));
                p = p.add(1);
            }
            Ok(Espeak {
                inner: Mutex::new(Inner { _lib: lib, set_voice, text_to_phonemes, voices, current: None }),
            })
        }
    }

    /// Phonemes for `text` in `language` (e.g. "en-us", "en-gb"), as phonemizer's
    /// `EspeakWrapper.text_to_phonemes` returns them ('_' between phonemes, ' ' between words).
    pub fn text_to_phonemes(&self, text: &str, language: &str) -> Result<String> {
        self.text_to_phonemes_mode(text, language, false)
    }

    /// With `tie`, multi-letter phonemes are joined by U+0361 instead of '_' separating every phoneme
    /// (phonemizer's `tie=True` mode: `0x02 | 1 << 7 | ord('͡') << 8`).
    pub fn text_to_phonemes_mode(&self, text: &str, language: &str, tie: bool) -> Result<String> {
        let mut g = self.inner.lock();
        g.select(language)?;
        let ctext = CString::new(text.replace('\0', " "))?;
        let mut ptr: *const c_void = ctext.as_ptr() as *const c_void;
        let mode: c_int = if tie { 0x02 | (1 << 7) | (('\u{361}' as c_int) << 8) } else { (('_' as c_int) << 8) | 0x02 };
        let mut result: Vec<String> = Vec::new();
        unsafe {
            while !ptr.is_null() {
                let out = (g.text_to_phonemes)(&mut ptr, 1, mode);
                if !out.is_null() {
                    let s = CStr::from_ptr(out).to_bytes();
                    if !s.is_empty() {
                        result.push(String::from_utf8_lossy(s).into_owned());
                    }
                }
            }
        }
        Ok(result.join(" "))
    }

    /// Run `f` with the espeak lock held (keeps a multi-call sequence consistent).
    pub fn with_lock<R>(&self, f: impl FnOnce() -> R) -> R {
        let _g = self.inner.lock();
        f()
    }
}

impl Inner {
    fn select(&mut self, language: &str) -> Result<()> {
        if self.current.as_deref() == Some(language) {
            return Ok(());
        }
        let mut found: Option<&str> = None;
        for (lang, ident) in &self.voices {
            if ident.replace('\\', "/").starts_with("mb/") {
                continue;
            }
            if lang == language {
                found = Some(ident);
                break;
            }
        }
        let ident = found.ok_or_else(|| anyhow!("invalid voice code \"{language}\""))?;
        let c = CString::new(ident)?;
        if unsafe { (self.set_voice)(c.as_ptr()) } != 0 {
            bail!("failed to load voice \"{language}\"");
        }
        self.current = Some(language.to_string());
        Ok(())
    }
}

/// phonemizer's `_data_path_argument` for espeak-ng >= 1.49.
fn data_path_argument(data: &Path) -> Result<PathBuf> {
    let d = if data.join("phontab").is_file() { data.to_path_buf() } else { data.join("espeak-ng-data") };
    if !d.join("phontab").is_file() {
        bail!("no espeak data found in {}", data.display());
    }
    Ok(data.to_path_buf())
}
