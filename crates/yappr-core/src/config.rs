//! Settings, paths and secrets (port of yappr/config.py).
//!
//! Everything user-specific lives outside the install folder:
//! - settings + dictionary + history: %LOCALAPPDATA%\Yappr (or YAPPR_DATA_DIR)
//! - meeting notes: ~/Documents/Yappr/Meetings (changeable)
//! - API keys: Windows Credential Manager (see `Secrets`)
//!
//! The JSON layout of settings.json and dictionary.json is exactly the Python app's, so an existing
//! profile is read as-is and the Python app can still read what this one writes.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const APP_NAME: &str = "Yappr";
pub const LEGACY_APP_NAME: &str = "Murmur";
pub const KEYRING_SERVICE: &str = "Yappr";
pub const LEGACY_KEYRING_SERVICE: &str = "Murmur";
/// OpenAI-compatible key (name kept for existing installs).
pub const KEYRING_USER: &str = "llm-api-key";
pub const MIGRATED_MARKER: &str = ".migrated-from-murmur";

/// Credential Manager user name per provider.
pub fn keyring_user(provider: &str) -> &'static str {
    match provider {
        "claude" => "anthropic-api-key",
        _ => KEYRING_USER,
    }
}

/// Environment override per provider, so a key can never be sent to the other provider's server.
pub fn env_key(provider: &str) -> &'static str {
    match provider {
        "claude" => "YAPPR_ANTHROPIC_API_KEY",
        _ => "YAPPR_API_KEY",
    }
}

/// YAPPR_X, falling back to the old MURMUR_X name. Empty values count as unset.
pub fn getenv(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name) {
        if !v.is_empty() {
            return Some(v);
        }
    }
    if let Some(rest) = name.strip_prefix("YAPPR_") {
        if let Ok(v) = std::env::var(format!("MURMUR_{rest}")) {
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

/// (model, $ per 1M input, $ per 1M output) applied when switching provider in Settings.
pub fn provider_defaults() -> Vec<(&'static str, &'static str, f64, f64)> {
    vec![("claude", "claude-haiku-5-5", 0.10, 0.50), ("openai", "gpt-4.1-nano", 0.10, 0.40)]
}

pub const PROVIDERS: &[(&str, &str)] = &[("claude", "Claude (Anthropic)"), ("openai", "OpenAI-compatible")];

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn local_appdata() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(home)
}

pub fn data_dir() -> PathBuf {
    let p = getenv("YAPPR_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| local_appdata().join(APP_NAME));
    let _ = fs::create_dir_all(&p);
    p
}

pub fn legacy_data_dir() -> PathBuf {
    local_appdata().join(LEGACY_APP_NAME)
}

pub fn default_meetings_dir() -> String {
    home().join("Documents").join(APP_NAME).join("Meetings").to_string_lossy().into_owned()
}

pub fn legacy_meetings_dir() -> PathBuf {
    home().join("Documents").join(LEGACY_APP_NAME).join("Meetings")
}

/// Where API keys and the Google sign-in live. Implemented over Windows Credential Manager by
/// yappr-win (compatible with Python keyring's entries); tests use an in-memory map.
pub trait Secrets: Send + Sync {
    fn get(&self, service: &str, user: &str) -> anyhow::Result<Option<String>>;
    fn set(&self, service: &str, user: &str, secret: &str) -> anyhow::Result<()>;
    fn delete(&self, service: &str, user: &str) -> anyhow::Result<()>;
}

/// In-memory secrets, for tests and for environments without a credential store.
#[derive(Default)]
pub struct MemorySecrets(pub Mutex<std::collections::HashMap<(String, String), String>>);

impl Secrets for MemorySecrets {
    fn get(&self, service: &str, user: &str) -> anyhow::Result<Option<String>> {
        Ok(self.0.lock().get(&(service.to_string(), user.to_string())).cloned())
    }
    fn set(&self, service: &str, user: &str, secret: &str) -> anyhow::Result<()> {
        self.0.lock().insert((service.to_string(), user.to_string()), secret.to_string());
        Ok(())
    }
    fn delete(&self, service: &str, user: &str) -> anyhow::Result<()> {
        self.0.lock().remove(&(service.to_string(), user.to_string()));
        Ok(())
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &dest)?;
        } else {
            fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Carry an existing Murmur setup over to Yappr, once. Copies only; the Murmur files stay as they were.
/// Returns what was done (for the log). Safe to call on every start. If a copy fails, nothing is marked as done, so
/// the next start tries again (what was copied already stays and is skipped then).
pub fn migrate_from_murmur(
    new_root: &Path,
    old_root: Option<&Path>,
    old_meetings: Option<&Path>,
    secrets: Option<&dyn Secrets>,
) -> anyhow::Result<Vec<String>> {
    let old_root = old_root.map(Path::to_path_buf).unwrap_or_else(legacy_data_dir);
    let old_meetings = old_meetings.map(Path::to_path_buf).unwrap_or_else(legacy_meetings_dir);
    let mut done = Vec::new();
    let marker = new_root.join(MIGRATED_MARKER);
    if marker.exists() {
        return Ok(done);
    }
    fs::create_dir_all(new_root)?;
    if old_root.is_dir() && !new_root.join("settings.json").exists() {
        {
            let mut items = fs::read_dir(&old_root)?.collect::<std::io::Result<Vec<_>>>()?;
            items.sort_by_key(|i| i.file_name() == "settings.json"); // last: once it's there, nothing more is copied
            for item in items {
                let name = item.file_name().to_string_lossy().into_owned();
                let dest = new_root.join(if name == "murmur.log" { "yappr.log".to_string() } else { name.clone() });
                if dest.exists() {
                    continue;
                }
                let copied = if item.path().is_dir() { copy_tree(&item.path(), &dest) } else { fs::copy(item.path(), &dest).map(|_| ()) };
                if let Err(e) = copied {
                    // half a copy would be taken for a whole one next time
                    let _ = if dest.is_dir() { fs::remove_dir_all(&dest) } else { fs::remove_file(&dest) };
                    anyhow::bail!("couldn't copy {name}: {e}");
                }
                done.push(format!("copied {name}"));
            }
        }
    }
    let settings_path = new_root.join("settings.json");
    if old_meetings.is_dir() {
        let raw: Option<Map<String, Value>> = if settings_path.exists() {
            fs::read_to_string(&settings_path).ok().and_then(|s| serde_json::from_str(&s).ok())
        } else {
            Some(Map::new())
        };
        if let Some(mut raw) = raw {
            if !raw.contains_key("meetings_dir") {
                raw.insert("meetings_dir".into(), Value::String(old_meetings.to_string_lossy().into_owned()));
                crate::pyfmt::write_text(&settings_path, &serde_json::to_string_pretty(&Value::Object(raw))?)?;
                done.push(format!("meeting notes stay in {}", old_meetings.display()));
            }
        }
    }
    match secrets {
        Some(kr) => {
            for user in ["llm-api-key", "anthropic-api-key"] {
                let r = (|| -> anyhow::Result<bool> {
                    if let Some(old) = kr.get(LEGACY_KEYRING_SERVICE, user)? {
                        if kr.get(KEYRING_SERVICE, user)?.is_none() {
                            kr.set(KEYRING_SERVICE, user, &old)?;
                            return Ok(true);
                        }
                    }
                    Ok(false)
                })();
                match r {
                    Ok(true) => done.push(format!("copied API key {user}")),
                    Ok(false) => {}
                    Err(e) => done.push(format!("API keys not copied ({e})")),
                }
            }
        }
        None => done.push("API keys not copied (no credential store)".into()),
    }
    crate::pyfmt::write_text(&marker, "Copied from Murmur. The Murmur files were left in place.\n")?;
    Ok(done)
}

/// User settings. Field names, defaults and JSON shape match the Python dataclass exactly.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    // LLM: "claude" (Anthropic API) or "openai" (any OpenAI-compatible chat-completions endpoint)
    pub llm_provider: String,
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_summary_model: String,
    pub price_in_per_m: f64,
    pub price_out_per_m: f64,
    pub llm_timeout_s: f64,
    pub use_llm_cleanup: bool,
    pub learn_from_edits: bool,
    pub screen_context: bool,
    // Speech-to-text
    pub stt_model: String,
    pub stt_quantization: String,
    pub stt_threads: i64,
    pub stt_idle_unload_min: f64,
    pub mic_device: String,
    // Storage
    pub meetings_dir: String,
    pub retention_days: i64,
    // Calendar
    pub calendar_ics_url: String,
    pub calendar_prompt_min_before: f64,
    pub google_email: String,
    // Read aloud
    pub read_voice: String,
    pub read_speed: f64,
    // UI
    pub show_bar: bool,
    /// [] = bottom centre; else [centre x, bottom y] as screen fractions
    pub bar_position: Vec<f64>,
    // Updates
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            llm_provider: "claude".into(),
            llm_base_url: "https://api.openai.com/v1".into(),
            llm_model: "claude-haiku-5-5".into(),
            llm_summary_model: String::new(),
            price_in_per_m: 0.10,
            price_out_per_m: 0.50,
            llm_timeout_s: 4.0,
            use_llm_cleanup: true,
            learn_from_edits: true,
            screen_context: false,
            stt_model: "nemo-parakeet-tdt-0.6b-v2".into(),
            stt_quantization: "int8".into(),
            stt_threads: 4,
            stt_idle_unload_min: 10.0,
            mic_device: String::new(),
            meetings_dir: default_meetings_dir(),
            retention_days: 90,
            calendar_ics_url: String::new(),
            calendar_prompt_min_before: 1.0,
            google_email: String::new(),
            read_voice: "af_heart".into(),
            read_speed: 1.3,
            show_bar: true,
            bar_position: Vec::new(),
            auto_update: true,
        }
    }
}

/// Settings the window may change. Everything else is internal (model files, threads, timeouts).
pub const EDITABLE: &[&str] = &[
    "llm_provider", "llm_base_url", "llm_model", "llm_summary_model", "price_in_per_m", "price_out_per_m",
    "use_llm_cleanup", "learn_from_edits", "screen_context", "stt_idle_unload_min", "mic_device", "meetings_dir",
    "retention_days", "calendar_ics_url", "calendar_prompt_min_before", "read_voice", "read_speed", "show_bar",
    "auto_update",
];

impl Settings {
    /// Load like the Python app: unknown keys are ignored, wrongly-typed values keep the default,
    /// and a file saved before Claude support (llm_model but no llm_provider) means "openai".
    pub fn from_json(raw: &Map<String, Value>) -> Settings {
        let mut s = Settings::default();
        let mut obj = serde_json::to_value(&s).unwrap();
        let o = obj.as_object_mut().unwrap();
        for (k, v) in raw {
            if let Some(cur) = o.get(k) {
                let ok = matches!(
                    (cur, v),
                    (Value::String(_), Value::String(_))
                        | (Value::Bool(_), Value::Bool(_))
                        | (Value::Number(_), Value::Number(_))
                        | (Value::Array(_), Value::Array(_))
                );
                if ok {
                    o.insert(k.clone(), v.clone());
                }
            }
        }
        // integer fields saved as floats (Python could write 90.0): accept them
        for k in ["stt_threads", "retention_days"] {
            if let Some(Value::Number(n)) = raw.get(k) {
                if let Some(f) = n.as_f64() {
                    o.insert(k.into(), Value::from(f as i64));
                }
            }
        }
        if let Ok(parsed) = serde_json::from_value::<Settings>(obj) {
            s = parsed;
        }
        if !raw.contains_key("llm_provider") && raw.contains_key("llm_model") {
            s.llm_provider = "openai".into();
        }
        s
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap()
    }

    /// Only the keys the window may see/change.
    pub fn editable_json(&self) -> Map<String, Value> {
        let all = self.to_json();
        let mut out = Map::new();
        for k in EDITABLE {
            if let Some(v) = all.get(*k) {
                out.insert((*k).to_string(), v.clone());
            }
        }
        out
    }
}

/// One dictionary entry: {"word": "Acme", "sounds_like": ["akmi", "act me"]}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub word: String,
    #[serde(default)]
    pub sounds_like: Vec<String>,
}

struct Inner {
    settings: Settings,
    dictionary: Arc<Vec<Entry>>,
}

/// Thread-safe settings + dictionary persistence.
pub struct Store {
    pub root: PathBuf,
    inner: Mutex<Inner>,
    write_lock: Mutex<()>,
}

impl Store {
    pub fn new(root: Option<PathBuf>) -> Store {
        let root = root.unwrap_or_else(data_dir);
        let _ = fs::create_dir_all(&root);
        let settings = Self::load_settings(&root);
        let dictionary = Arc::new(Self::load_dictionary(&root));
        Store { root, inner: Mutex::new(Inner { settings, dictionary }), write_lock: Mutex::new(()) }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    pub fn dictionary_path(&self) -> PathBuf {
        self.root.join("dictionary.json")
    }

    fn load_settings(root: &Path) -> Settings {
        match fs::read_to_string(root.join("settings.json")) {
            Ok(s) => match serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')) {
                Ok(Value::Object(m)) => Settings::from_json(&m),
                _ => Settings::default(),
            },
            Err(_) => Settings::default(),
        }
    }

    fn load_dictionary(root: &Path) -> Vec<Entry> {
        let Ok(s) = fs::read_to_string(root.join("dictionary.json")) else { return vec![] };
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')) else { return vec![] };
        let as_str = |v: &Value| match v {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let mut out = Vec::new();
        for e in items {
            let Some(o) = e.as_object() else { continue };
            let word = o.get("word").map(as_str).unwrap_or_default().trim().to_string();
            if word.is_empty() {
                continue;
            }
            let sounds_like = match o.get("sounds_like") {
                Some(Value::Array(a)) => a.iter().map(as_str).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
                _ => vec![],
            };
            out.push(Entry { word, sounds_like });
        }
        out
    }

    /// A copy of the current settings.
    pub fn settings(&self) -> Settings {
        self.inner.lock().settings.clone()
    }

    /// Change settings in memory (call `save_settings` to persist).
    pub fn update_settings<R>(&self, f: impl FnOnce(&mut Settings) -> R) -> R {
        f(&mut self.inner.lock().settings)
    }

    pub fn save_settings(&self) -> anyhow::Result<()> {
        let _w = self.write_lock.lock();
        let json = serde_json::to_string_pretty(&self.settings().to_json())?;
        let tmp = self.root.join("settings.tmp");
        crate::pyfmt::write_text(&tmp, &json)?;
        fs::rename(&tmp, self.settings_path())?;
        Ok(())
    }

    pub fn dictionary(&self) -> Arc<Vec<Entry>> {
        self.inner.lock().dictionary.clone()
    }

    pub fn save_dictionary(&self, entries: Vec<Entry>) -> anyhow::Result<()> {
        let _w = self.write_lock.lock();
        self.write_dictionary(entries)
    }

    /// Read-modify-write the dictionary in one step, so changes from the window and from learning
    /// never overwrite each other. `f(entries) -> (new_entries, result)`; returns result.
    pub fn update_dictionary<R>(&self, f: impl FnOnce(&[Entry]) -> (Vec<Entry>, R)) -> anyhow::Result<R> {
        let _w = self.write_lock.lock();
        let cur = self.dictionary();
        let (entries, result) = f(&cur);
        self.write_dictionary(entries)?;
        Ok(result)
    }

    fn write_dictionary(&self, entries: Vec<Entry>) -> anyhow::Result<()> {
        // ensure_ascii=False, indent=2 like Python's json.dumps
        let json = serde_json::to_string_pretty(&entries)?;
        self.inner.lock().dictionary = Arc::new(entries);
        let tmp = self.root.join("dictionary.tmp");
        crate::pyfmt::write_text(&tmp, &json)?;
        fs::rename(&tmp, self.dictionary_path())?;
        Ok(())
    }

    /// True once the welcome is done, or for anyone who already used Yappr (or Murmur) before it existed.
    pub fn onboarded(&self) -> bool {
        self.root.join(".onboarded").exists() || self.root.join("history.jsonl").exists()
    }

    pub fn set_onboarded(&self) -> anyhow::Result<()> {
        crate::pyfmt::write_text(&self.root.join(".onboarded"), "Welcome finished.\n")?;
        Ok(())
    }

    /// The API key for a provider: the environment override first, then Credential Manager.
    pub fn get_api_key(secrets: &dyn Secrets, provider: &str) -> String {
        if let Some(v) = getenv(env_key(provider)) {
            return v.trim().to_string();
        }
        secrets.get(KEYRING_SERVICE, keyring_user(provider)).ok().flatten().unwrap_or_default()
    }

    pub fn set_api_key(secrets: &dyn Secrets, key: &str, provider: &str) -> anyhow::Result<()> {
        let user = keyring_user(provider);
        if !key.is_empty() {
            secrets.set(KEYRING_SERVICE, user, key)
        } else {
            let _ = secrets.delete(KEYRING_SERVICE, user);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("yappr-cfg-{}-{}", std::process::id(), rand::random::<u32>()));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn defaults_match_python() {
        let s = Settings::default();
        assert_eq!(s.llm_provider, "claude");
        assert_eq!(s.read_speed, 1.3);
        assert_eq!(s.retention_days, 90);
        let v = s.to_json();
        assert_eq!(v["bar_position"], Value::Array(vec![]));
        assert_eq!(v.as_object().unwrap().len(), 25);
    }

    #[test]
    fn loads_python_file_and_ignores_unknown_and_bad_types() {
        let d = tmp();
        fs::write(d.join("settings.json"), r#"{"llm_model": "gpt-4.1-nano", "read_speed": 1.7, "bogus": 1, "retention_days": "x", "show_bar": false}"#).unwrap();
        let st = Store::new(Some(d.clone()));
        let s = st.settings();
        assert_eq!(s.llm_provider, "openai"); // saved before Claude support
        assert_eq!(s.read_speed, 1.7);
        assert_eq!(s.retention_days, 90);
        assert!(!s.show_bar);
    }

    #[test]
    fn a_key_store_that_fails_means_no_key() {
        struct Broken;
        impl Secrets for Broken {
            fn get(&self, _: &str, _: &str) -> anyhow::Result<Option<String>> {
                anyhow::bail!("the credential store is unavailable")
            }
            fn set(&self, _: &str, _: &str, _: &str) -> anyhow::Result<()> {
                anyhow::bail!("the credential store is unavailable")
            }
            fn delete(&self, _: &str, _: &str) -> anyhow::Result<()> {
                anyhow::bail!("the credential store is unavailable")
            }
        }
        for provider in ["claude", "openai"] {
            if getenv(env_key(provider)).is_none() {
                assert_eq!(Store::get_api_key(&Broken, provider), "");
            }
        }
        assert!(Store::set_api_key(&Broken, "k", "claude").is_err()); // the window says it wasn't saved
    }

    #[test]
    fn dictionary_round_trip_and_cleanup() {
        let d = tmp();
        fs::write(d.join("dictionary.json"), r#"[{"word": " Acme ", "sounds_like": ["akmi", " ", "act me"]}, {"word": ""}, {"nope": 1}]"#).unwrap();
        let st = Store::new(Some(d.clone()));
        assert_eq!(*st.dictionary(), vec![Entry { word: "Acme".into(), sounds_like: vec!["akmi".into(), "act me".into()] }]);
        let r = st.update_dictionary(|e| { let mut v = e.to_vec(); v.push(Entry { word: "Siobhán".into(), sounds_like: vec![] }); (v, 7) }).unwrap();
        assert_eq!(r, 7);
        let raw = fs::read_to_string(d.join("dictionary.json")).unwrap();
        assert!(raw.contains("Siobhán")); // not \u-escaped
        assert_eq!(Store::new(Some(d)).dictionary().len(), 2);
    }

    #[test]
    fn murmur_migration_copies_once_and_pins_meetings() {
        let new = tmp();
        let old = tmp();
        let meet = tmp();
        fs::write(old.join("settings.json"), r#"{"read_speed": 1.5}"#).unwrap();
        fs::write(old.join("murmur.log"), "x").unwrap();
        let kr = MemorySecrets::default();
        kr.set("Murmur", "anthropic-api-key", "sk-1").unwrap();
        let done = migrate_from_murmur(&new, Some(&old), Some(&meet), Some(&kr)).unwrap();
        assert!(new.join("yappr.log").exists());
        let raw: Value = serde_json::from_str(&fs::read_to_string(new.join("settings.json")).unwrap()).unwrap();
        assert_eq!(raw["meetings_dir"], Value::String(meet.to_string_lossy().into_owned()));
        assert_eq!(kr.get("Yappr", "anthropic-api-key").unwrap().as_deref(), Some("sk-1"));
        assert!(done.iter().any(|d| d.contains("copied API key")));
        assert!(migrate_from_murmur(&new, Some(&old), Some(&meet), Some(&kr)).unwrap().is_empty());
        // old files untouched
        assert!(old.join("murmur.log").exists());
    }

    #[test]
    #[cfg(windows)]
    fn a_murmur_file_that_cannot_be_copied_is_tried_again_next_time() {
        use std::os::windows::fs::OpenOptionsExt;
        let (new, old) = (tmp(), tmp());
        fs::write(old.join("settings.json"), r#"{"read_speed": 1.5}"#).unwrap();
        fs::write(old.join("history.jsonl"), "one\n").unwrap();
        let none = old.join("no-meetings");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(old.join("history.jsonl")).unwrap();
        let e = migrate_from_murmur(&new, Some(&old), Some(&none), None).unwrap_err();
        assert!(e.to_string().contains("history.jsonl"), "{e}");
        assert!(!new.join(MIGRATED_MARKER).exists());
        drop(held);
        migrate_from_murmur(&new, Some(&old), Some(&none), None).unwrap();
        assert_eq!(fs::read_to_string(new.join("history.jsonl")).unwrap(), "one\n");
        assert!(new.join("settings.json").exists() && new.join(MIGRATED_MARKER).exists());
    }
}
