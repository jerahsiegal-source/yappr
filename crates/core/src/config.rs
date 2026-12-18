use crate::Vault;
use serde_json::{json, Value};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};
mod settings {
    include!("settings.rs");
}
pub use settings::Settings;
pub fn getenv(name: &str) -> Option<String> {
    let get = |k: &str| env::var(k).ok().filter(|s| !s.is_empty());
    get(name).or_else(|| get(&format!("MURMUR_{}", name.strip_prefix("YAPPR_")?)))
}
fn home() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .unwrap()
        .into()
}
fn local() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(home)
}
pub fn data_dir() -> io::Result<PathBuf> {
    let p = getenv("YAPPR_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| local().join("Yappr"));
    fs::create_dir_all(&p)?;
    Ok(p)
}
pub fn legacy_data_dir() -> PathBuf {
    local().join("Murmur")
}
pub fn legacy_meetings_dir() -> PathBuf {
    home().join("Documents").join("Murmur").join("Meetings")
}
pub fn default_meetings_dir() -> String {
    home()
        .join("Documents")
        .join("Yappr")
        .join("Meetings")
        .to_string_lossy()
        .into_owned()
}
pub fn provider_defaults(provider: &str) -> (&'static str, f64, f64) {
    if provider == "claude" {
        ("claude-haiku-5-5", 0.10, 0.50)
    } else {
        ("gpt-4.1-nano", 0.10, 0.40)
    }
}
#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub word: String,
    #[serde(default)]
    pub sounds_like: Vec<String>,
}
pub(crate) fn load(p: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}
pub fn atomic_write(p: &Path, data: impl AsRef<[u8]>) -> io::Result<()> {
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, p)
}
fn save(p: &Path, data: &impl serde::Serialize) -> io::Result<()> {
    atomic_write(p, serde_json::to_vec_pretty(data)?)
}
pub struct Store {
    pub root: PathBuf,
    pub vault: Vault,
    settings: Mutex<Settings>,
    dictionary: Mutex<Vec<Entry>>,
}
impl Store {
    pub fn new(root: impl Into<PathBuf>) -> io::Result<Self> {
        Self::with_vault(root, Vault::default())
    }
    pub fn with_vault(root: impl Into<PathBuf>, vault: Vault) -> io::Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        let mut raw = load(&root.join("settings.json")).unwrap_or(json!({}));
        if raw.get("llm_provider").is_none() && raw.get("llm_model").is_some() {
            raw["llm_provider"] = json!("openai")
        }
        let mut fields = serde_json::to_value(Settings::default())?;
        if let Some(map) = raw.as_object() {
            for (k, v) in map {
                if fields.get(k).is_some()
                    && serde_json::from_value::<Settings>(json!({k:v})).is_ok()
                {
                    fields[k] = v.clone()
                }
            }
        }
        let settings = Mutex::new(serde_json::from_value(fields)?);
        let raw = load(&root.join("dictionary.json")).unwrap_or_default();
        let clean = |v: &Value| {
            v.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| v.to_string())
                .trim()
                .to_owned()
        };
        let dictionary = Mutex::new(
            raw.as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| {
                    let word = clean(e.get("word")?);
                    if word.is_empty() {
                        return None;
                    }
                    Some(Entry {
                        word,
                        sounds_like: e["sounds_like"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(clean)
                            .filter(|s| !s.is_empty())
                            .collect(),
                    })
                })
                .collect(),
        );
        Ok(Self {
            root,
            vault,
            settings,
            dictionary,
        })
    }
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
    pub fn dictionary(&self) -> Vec<Entry> {
        self.dictionary.lock().unwrap().clone()
    }
    pub fn save_settings(&self, s: Settings) -> io::Result<()> {
        self.update_settings(|old| *old = s)
    }
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let mut lock = self.settings.lock().unwrap();
        let mut s = lock.clone();
        f(&mut s);
        save(&self.root.join("settings.json"), &s)?;
        *lock = s;
        Ok(())
    }
    pub fn save_dictionary(&self, d: Vec<Entry>) -> io::Result<()> {
        self.update_dictionary(|_| (d, ()))
    }
    pub fn update_dictionary<T>(
        &self,
        f: impl FnOnce(&[Entry]) -> (Vec<Entry>, T),
    ) -> io::Result<T> {
        let mut lock = self.dictionary.lock().unwrap();
        let (d, result) = f(&lock);
        save(&self.root.join("dictionary.json"), &d)?;
        *lock = d;
        Ok(result)
    }
    pub fn onboarded(&self) -> bool {
        self.root.join(".onboarded").exists() || self.root.join("history.jsonl").exists()
    }
    pub fn set_onboarded(&self) -> io::Result<()> {
        fs::write(self.root.join(".onboarded"), "Welcome finished.\r\n")
    }
}
fn copy(src: &Path, dst: &Path) -> io::Result<()> {
    if src.is_dir() {
        fs::create_dir(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy(&e.path(), &dst.join(e.file_name()))?
        }
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}
pub fn migrate_from_murmur(
    new: &Path,
    old: &Path,
    notes: &Path,
    vault: &Vault,
    legacy: &Vault,
) -> io::Result<Vec<String>> {
    let marker = new.join(".migrated-from-murmur");
    let mut done = vec![];
    if marker.exists() {
        return Ok(done);
    }
    fs::create_dir_all(new)?;
    let path = new.join("settings.json");
    if old.is_dir() && !path.exists() {
        for e in fs::read_dir(old)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            let dest = new.join(if name == "murmur.log" {
                "yappr.log"
            } else {
                &name
            });
            if !dest.exists() {
                copy(&e.path(), &dest)?;
                done.push(format!("copied {name}"))
            }
        }
    }
    if notes.is_dir() {
        let mut raw = if path.exists() {
            load(&path).unwrap_or_default()
        } else {
            json!({})
        };
        if raw.is_object() && raw.get("meetings_dir").is_none() {
            raw["meetings_dir"] = json!(notes);
            save(&path, &raw)?;
            done.push(format!("meeting notes stay in {}", notes.display()))
        }
    }
    let keys = || -> io::Result<Vec<String>> {
        let mut result = vec![];
        for user in ["llm-api-key", "anthropic-api-key"] {
            let key = legacy.get(user)?;
            if !key.is_empty() && vault.get(user)?.is_empty() {
                vault.set(user, &key)?;
                result.push(format!("copied API key {user}"))
            }
        }
        Ok(result)
    };
    done.extend(keys().unwrap_or_else(|_| vec!["API keys not copied (OSError)".into()]));
    fs::write(
        marker,
        "Copied from Murmur. The Murmur files were left in place.\r\n",
    )?;
    Ok(done)
}
