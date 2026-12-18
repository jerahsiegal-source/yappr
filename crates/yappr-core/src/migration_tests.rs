//! tests/test_migration.py ("Yappr used to be called Murmur: existing setups must carry over untouched")
//! and the key-storage cases of tests/test_llm.py, against config.rs.

use crate::config::{self, MemorySecrets, Secrets, Store};
use crate::storage::tmp_dir;
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Tests that change process-wide environment variables run one at a time.
static ENV: Mutex<()> = Mutex::new(());

fn murmur_setup(tmp: &Path, with_meetings_dir_setting: bool) -> (PathBuf, PathBuf) {
    let old = tmp.join("Local").join("Murmur");
    fs::create_dir_all(&old).unwrap();
    let mut settings = serde_json::json!({"llm_provider": "claude", "read_speed": 1.5});
    if with_meetings_dir_setting {
        settings["meetings_dir"] = serde_json::json!(tmp.join("custom-notes").to_string_lossy());
    }
    fs::write(old.join("settings.json"), settings.to_string()).unwrap();
    fs::write(old.join("dictionary.json"), r#"[{"word": "Skip", "sounds_like": ["skipp"]}]"#).unwrap();
    fs::write(old.join("history.jsonl"), "{\"text\": \"hello\"}\n").unwrap();
    fs::write(old.join("murmur.log"), "old log\n").unwrap();
    fs::create_dir(old.join("retired-read-aloud")).unwrap();
    fs::write(old.join("retired-read-aloud").join("x.txt"), "x").unwrap();
    let meetings = tmp.join("Documents").join("Murmur").join("Meetings");
    fs::create_dir_all(meetings.join("2026-11-01 0900 Standup")).unwrap();
    fs::write(meetings.join("2026-11-01 0900 Standup").join(".murmur-meeting"), "2026-11-01T09:00:00").unwrap();
    (old, meetings)
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, d: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_path_buf(), fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn keyring(pairs: &[(&str, &str, &str)]) -> MemorySecrets {
    let kr = MemorySecrets::default();
    for (s, u, p) in pairs {
        kr.set(s, u, p).unwrap();
    }
    kr
}

#[test]
fn copies_settings_history_and_keys_without_touching_murmur() {
    let tmp = tmp_dir("mig");
    let (old, meetings) = murmur_setup(&tmp, false);
    let before = files(&old);
    let kr = keyring(&[("Murmur", "anthropic-api-key", "sk-ant-old"), ("Murmur", "llm-api-key", "sk-oa-old")]);
    let new = tmp.join("Local").join("Yappr");

    let done = config::migrate_from_murmur(&new, Some(&old), Some(&meetings), Some(&kr)).unwrap();

    assert!(!done.is_empty());
    let store = Store::new(Some(new.clone()));
    let s = store.settings();
    assert!(s.llm_provider == "claude" && s.read_speed == 1.5);
    assert_eq!(*store.dictionary(), vec![config::Entry { word: "Skip".into(), sounds_like: vec!["skipp".into()] }]);
    assert_eq!(fs::read_to_string(new.join("history.jsonl")).unwrap(), "{\"text\": \"hello\"}\n");
    assert!(new.join("yappr.log").exists() && !new.join("murmur.log").exists());
    assert!(new.join("retired-read-aloud").join("x.txt").exists());
    // meeting notes are not moved; the setting points at them
    assert_eq!(s.meetings_dir, meetings.to_string_lossy());
    assert!(meetings.join("2026-11-01 0900 Standup").is_dir());
    // keys copied to the Yappr entries, Murmur entries left alone
    assert_eq!(kr.get("Yappr", "anthropic-api-key").unwrap().as_deref(), Some("sk-ant-old"));
    assert_eq!(kr.get("Yappr", "llm-api-key").unwrap().as_deref(), Some("sk-oa-old"));
    assert_eq!(kr.get("Murmur", "anthropic-api-key").unwrap().as_deref(), Some("sk-ant-old"));
    // nothing in the Murmur folder changed
    assert_eq!(files(&old), before);
}

#[test]
fn runs_once_and_never_overwrites_yappr_data() {
    let tmp = tmp_dir("mig");
    let (old, meetings) = murmur_setup(&tmp, false);
    let new = tmp.join("Local").join("Yappr");
    config::migrate_from_murmur(&new, Some(&old), Some(&meetings), Some(&MemorySecrets::default())).unwrap();
    fs::write(new.join("settings.json"), r#"{"read_speed": 2.0}"#).unwrap();
    assert!(config::migrate_from_murmur(&new, Some(&old), Some(&meetings), Some(&MemorySecrets::default())).unwrap().is_empty());
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(new.join("settings.json")).unwrap()).unwrap();
    assert_eq!(v, serde_json::json!({"read_speed": 2.0}));
}

#[test]
fn existing_yappr_key_wins() {
    let tmp = tmp_dir("mig");
    let (old, meetings) = murmur_setup(&tmp, false);
    let kr = keyring(&[("Murmur", "anthropic-api-key", "old"), ("Yappr", "anthropic-api-key", "new")]);
    config::migrate_from_murmur(&tmp.join("Y"), Some(&old), Some(&meetings), Some(&kr)).unwrap();
    assert_eq!(kr.get("Yappr", "anthropic-api-key").unwrap().as_deref(), Some("new"));
}

#[test]
fn custom_meetings_folder_kept() {
    let tmp = tmp_dir("mig");
    let (old, meetings) = murmur_setup(&tmp, true);
    let new = tmp.join("Y");
    config::migrate_from_murmur(&new, Some(&old), Some(&meetings), Some(&MemorySecrets::default())).unwrap();
    assert_eq!(Store::new(Some(new)).settings().meetings_dir, tmp.join("custom-notes").to_string_lossy());
}

#[test]
fn fresh_install_without_murmur() {
    let tmp = tmp_dir("mig");
    let new = tmp.join("Y");
    assert!(config::migrate_from_murmur(&new, Some(&tmp.join("nope")), Some(&tmp.join("nope2")), Some(&MemorySecrets::default())).unwrap().is_empty());
    assert_eq!(Store::new(Some(new)).settings().meetings_dir, config::default_meetings_dir());
}

#[test]
fn old_env_var_names_still_work() {
    let _g = ENV.lock();
    let kr = MemorySecrets::default();
    std::env::remove_var("YAPPR_ANTHROPIC_API_KEY");
    std::env::set_var("MURMUR_ANTHROPIC_API_KEY", "sk-ant-env-old");
    assert_eq!(Store::get_api_key(&kr, "claude"), "sk-ant-env-old");
    std::env::set_var("YAPPR_ANTHROPIC_API_KEY", "sk-ant-env-new");
    assert_eq!(Store::get_api_key(&kr, "claude"), "sk-ant-env-new");
    std::env::remove_var("YAPPR_ANTHROPIC_API_KEY");
    std::env::remove_var("MURMUR_ANTHROPIC_API_KEY");
}

#[test]
fn keys_are_stored_per_provider() {
    let _g = ENV.lock();
    for v in ["YAPPR_API_KEY", "YAPPR_ANTHROPIC_API_KEY", "MURMUR_API_KEY", "MURMUR_ANTHROPIC_API_KEY"] {
        std::env::remove_var(v);
    }
    let kr = MemorySecrets::default();
    Store::set_api_key(&kr, "sk-ant-1", "claude").unwrap();
    Store::set_api_key(&kr, "sk-oa-1", "openai").unwrap();
    assert_eq!(Store::get_api_key(&kr, "claude"), "sk-ant-1");
    assert_eq!(Store::get_api_key(&kr, "openai"), "sk-oa-1");
}

#[test]
fn env_key_override_only_applies_to_its_own_provider() {
    let _g = ENV.lock();
    for v in ["YAPPR_API_KEY", "MURMUR_API_KEY", "MURMUR_ANTHROPIC_API_KEY"] {
        std::env::remove_var(v);
    }
    let kr = MemorySecrets::default();
    std::env::set_var("YAPPR_ANTHROPIC_API_KEY", "sk-ant-env");
    assert_eq!(Store::get_api_key(&kr, "claude"), "sk-ant-env");
    assert_eq!(Store::get_api_key(&kr, "openai"), ""); // an Anthropic key is never handed to another server
    std::env::set_var("YAPPR_API_KEY", "sk-oa-env");
    assert_eq!(Store::get_api_key(&kr, "openai"), "sk-oa-env");
    assert_eq!(Store::get_api_key(&kr, "claude"), "sk-ant-env");
    std::env::remove_var("YAPPR_API_KEY");
    std::env::remove_var("YAPPR_ANTHROPIC_API_KEY");
}
