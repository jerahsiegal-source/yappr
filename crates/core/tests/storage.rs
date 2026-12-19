use chrono::{Duration, Local, Utc};
use serde_json::json;
use std::{fs, path::Path};
use tempfile::tempdir;
use yappr_core::{config::*, storage::*, Vault};
#[test]
fn history_roundtrip() {
    let t = tempdir().unwrap();
    let p = t.path();
    let s = Store::new(p).unwrap();
    assert!(!s.onboarded());
    for text in ["one", "two"] {
        append_history(p, json!({"text":text})).unwrap()
    }
    assert!(s.onboarded());
    let raw = fs::read_to_string(p.join("history.jsonl")).unwrap();
    assert!(raw.lines().all(|line| line.starts_with(r#"{"ts":""#)));
    let file = p.join("extra.jsonl");
    append_record(
        &file,
        json!({"text":"caf?", "ts":"2026-01-01T00:00:00+00:00"}),
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(file).unwrap().trim(),
        r#"{"ts":"2026-01-01T00:00:00+00:00","text":"caf?"}"#
    );
    assert_eq!(
        read_history(p, 200)
            .iter()
            .map(|v| v["text"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["two", "one"]
    )
}
#[test]
fn safe_unique() {
    let t = tempdir().unwrap();
    let new = || new_meeting_dir(t.path(), r#"Client: "Q4" plan / review?"#, None).unwrap();
    let (a, b) = (new(), new());
    assert!(a.exists() && b.exists() && a != b);
    assert!(
        a.ends_with(a.file_name().unwrap())
            && a.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .ends_with("Client Q4 plan review")
    )
}
#[test]
fn retention() {
    let t = tempdir().unwrap();
    let p = t.path();
    for (text, n) in [("old", 100), ("new", 5)] {
        append_history(p, json!({"text":text,"ts":Utc::now()-Duration::days(n)})).unwrap()
    }
    let new = |n| {
        new_meeting_dir(
            p,
            "call",
            Some(Local::now().naive_local() - Duration::days(n)),
        )
        .unwrap()
    };
    let (old, recent, mine) = (new(91), new(2), p.join("mine"));
    fs::create_dir(&mine).unwrap();
    fs::write(old.join("transcript.md"), "x").unwrap();
    assert_eq!(
        purge(p, p, 90, None).unwrap(),
        json!({"history":1,"meetings":1})
    );
    assert!(!old.exists() && recent.exists() && mine.exists());
    let records = read_history(p, 200);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["text"], "new")
}
#[test]
fn zero_retention_and_recovery() {
    let t = tempdir().unwrap();
    let p = t.path();
    let a = new_meeting_dir(p, "today", None).unwrap();
    let b = new_meeting_dir(
        p,
        "old",
        Some(Local::now().naive_local() - Duration::days(2)),
    )
    .unwrap();
    fs::write(b.join("state.json"), r#"{"finished":false}"#).unwrap();
    for n in [0, 1] {
        assert_eq!(purge(p, p, n, None).unwrap()["meetings"], 0);
        assert!(a.exists() && b.exists())
    }
    fs::rename(b.join(MEETING_MARKER), b.join(".murmur-meeting")).unwrap();
    assert_eq!(meeting_marker(&b), Some(b.join(".murmur-meeting")));
    assert_eq!(unfinished_meetings(p), std::slice::from_ref(&b));
    fs::write(b.join("state.json"), r#"{"finished":true}"#).unwrap();
    assert!(unfinished_meetings(p).is_empty());
    fs::create_dir(b.join("audio")).unwrap();
    fs::write(b.join("audio/mic_0000.flac"), "x").unwrap();
    assert_eq!(unfinished_meetings(p), [b])
}
fn tree(p: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut m = std::collections::BTreeMap::new();
    for e in fs::read_dir(p).unwrap() {
        let e = e.unwrap().path();
        let name = e.file_name().unwrap().to_string_lossy().into_owned();
        if e.is_dir() {
            for (k, v) in tree(&e) {
                m.insert(format!("{name}/{k}"), v);
            }
        } else {
            m.insert(name, fs::read(e).unwrap());
        }
    }
    m
}
#[test]
fn migration() {
    for mode in ["copy", "custom", "existing", "fresh"] {
        let t = tempdir().unwrap();
        let p = t.path();
        let (old, new, notes) = (p.join("old"), p.join("new"), p.join("notes"));
        let a = Vault(format!(
            "test-{}",
            t.path().file_name().unwrap().to_string_lossy()
        ));
        let b = Vault(format!("{}-legacy", a.0));
        let run = || migrate_from_murmur(&new, &old, &notes, &a, &b).unwrap();
        if mode == "fresh" {
            assert!(run().is_empty());
            assert_eq!(
                Store::new(new).unwrap().settings().meetings_dir,
                default_meetings_dir()
            );
            continue;
        }
        fs::create_dir_all(old.join("retired-read-aloud")).unwrap();
        fs::create_dir_all(notes.join("Standup")).unwrap();
        let mut settings = json!({"llm_provider":"claude","read_speed":1.5});
        if mode == "custom" {
            settings["meetings_dir"] = json!("custom")
        }
        for (k, v) in [
            ("settings.json", settings.to_string()),
            ("history.jsonl", "{\"text\":\"hello\"}\n".into()),
            ("murmur.log", "log".into()),
            ("retired-read-aloud/x.txt", "x".into()),
            (
                "dictionary.json",
                r#"[{"word":"Skip","sounds_like":["skipp"]}]"#.into(),
            ),
        ] {
            fs::write(old.join(k), v).unwrap()
        }
        let before = tree(&old);
        for u in ["llm-api-key", "anthropic-api-key"] {
            b.set(u, "old").unwrap()
        }
        if mode == "existing" {
            a.set("anthropic-api-key", "new").unwrap()
        }
        assert!(!run().is_empty());
        let s = Store::with_vault(&new, a.clone()).unwrap();
        assert_eq!(s.settings().read_speed, 1.5);
        assert_eq!(s.settings().llm_provider, "claude");
        assert_eq!(
            serde_json::to_value(s.dictionary()).unwrap(),
            json!([{"word":"Skip","sounds_like":["skipp"]}])
        );
        assert_eq!(tree(&old), before);
        let mut expected = before;
        let log = expected.remove("murmur.log").unwrap();
        expected.insert("yappr.log".into(), log);
        for (k, v) in expected {
            if k != "settings.json" {
                assert_eq!(fs::read(new.join(k)).unwrap(), v)
            }
        }
        assert!(notes.join("Standup").exists());
        assert_eq!(
            s.settings().meetings_dir,
            if mode == "custom" {
                "custom"
            } else {
                notes.to_str().unwrap()
            }
        );
        for u in ["llm-api-key", "anthropic-api-key"] {
            assert_eq!(b.get(u).unwrap(), "old");
            assert_eq!(
                a.get(u).unwrap(),
                if mode == "existing" && u.starts_with("anthropic") {
                    "new"
                } else {
                    "old"
                }
            );
            for v in [&a, &b] {
                v.set(u, "").unwrap()
            }
        }
        fs::write(new.join("settings.json"), r#"{"read_speed":2.0}"#).unwrap();
        assert!(run().is_empty());
        assert_eq!(
            fs::read_to_string(new.join("settings.json")).unwrap(),
            r#"{"read_speed":2.0}"#
        );
    }
}
#[test]
fn legacy_provider() {
    let t = tempdir().unwrap();
    let p = t.path();
    let s = Store::new(p).unwrap().settings();
    assert_eq!(
        (s.llm_provider.as_str(), s.llm_model.as_str()),
        ("claude", "claude-haiku-5-5")
    );
    fs::write(
        p.join("settings.json"),
        r#"{"llm_model":"gpt-4.1-nano","llm_base_url":"https://api.openai.com/v1"}"#,
    )
    .unwrap();
    let s = Store::new(p).unwrap().settings();
    assert_eq!(
        (s.llm_provider.as_str(), s.llm_model.as_str()),
        ("openai", "gpt-4.1-nano")
    )
}

#[test]
fn legacy_unfinished_grace() {
    let t = tempdir().unwrap();
    let p = t.path();
    let d = new_meeting_dir(p, "legacy", None).unwrap();
    let now = Utc::now();
    fs::rename(d.join(MEETING_MARKER), d.join(".murmur-meeting")).unwrap();
    fs::write(d.join(".murmur-meeting"), now.to_rfc3339()).unwrap();
    fs::write(d.join("state.json"), r#"{"finished":false}"#).unwrap();
    let cutoff = now + Duration::days(90 + 30);
    assert_eq!(
        purge(p, p, 90, Some(cutoff - Duration::seconds(1))).unwrap()["meetings"],
        0
    );
    assert_eq!(unfinished_meetings(p), std::slice::from_ref(&d));
    assert_eq!(purge(p, p, 90, Some(cutoff)).unwrap()["meetings"], 1);
    assert!(!d.exists());
}

#[test]
fn legacy_broken_settings() {
    let t = tempdir().unwrap();
    let p = t.path();
    let notes = p.join("Meetings");
    fs::create_dir(&notes).unwrap();
    let settings = p.join("settings.json");
    fs::write(&settings, b"{broken").unwrap();
    let vault = Vault(format!(
        "YapprFixture-{}",
        p.file_name().unwrap().to_string_lossy()
    ));
    migrate_from_murmur(p, &p.join("old"), &notes, &vault, &vault).unwrap();
    assert_eq!(fs::read(&settings).unwrap(), b"{broken");
}

#[test]
fn fixes2_malformed() {
    let d = tempdir().unwrap();
    let p = d.path();
    fs::write(
        p.join("history.jsonl"),
        "{\"text\":\"first\",\"ts\":\"bad\"}\nnot json\n{\"text\":\"last\",\"ts\":\"also bad\"}\n",
    )
    .unwrap();
    let records = read_history(p, 10);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["text"], "last");
    assert_eq!(records[1]["text"], "first");
    purge(p, p, 90, None).unwrap();
    assert_eq!(read_history(p, 10), records);
}

#[test]
fn fixes2_dictionary() {
    let t = tempdir().unwrap();
    let s = Store::with_vault(t.path(), Vault("YapprFixtureDictionary".into())).unwrap();
    s.save_dictionary(vec![Entry {
        word: "Zo\u{eb}".into(),
        sounds_like: vec![],
    }])
    .unwrap();
    assert_eq!(
        fs::read_to_string(t.path().join("dictionary.json")).unwrap(),
        "[\n  {\n    \"word\": \"Zo\u{eb}\",\n    \"sounds_like\": []\n  }\n]"
    );
}
