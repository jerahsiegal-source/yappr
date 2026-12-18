use super::*;
use serde_json::json;
use std::fs;
use yappr_core::{storage, Entry, Settings, Store, Vault};
fn profile() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let store = Store::with_vault(
        d.path(),
        Vault(format!("YapprRustTest-{}", rand::random::<u64>())),
    )
    .unwrap();
    store
        .update_settings(|s| s.meetings_dir = d.path().join("meetings").display().to_string())
        .unwrap();
    (d, store)
}
#[test]
fn settings_are_atomic_and_restrict_editable_fields() {
    let s = Settings::default();
    assert!(s.learn_from_edits && !s.screen_context);
    for bad in [
        json!(null),
        json!(""),
        json!(" "),
        json!(0),
        json!(-1),
        json!("oops"),
    ] {
        assert!(api::changes(&s, &json!({"read_speed":1.7,"retention_days":bad})).is_err());
    }
    assert!(api::changes(
        &s,
        &json!({"llm_provider":"openai","llm_base_url":"http://example.org"})
    )
    .is_err());
    assert!(api::changes(&s, &json!({"price_out_per_m":"nan"})).is_err());
    let new=api::changes(&s,&json!({"retention_days":"30","read_speed":9,"stt_threads":100,"use_llm_cleanup":false,"screen_context":true,"learn_from_edits":false})).unwrap();
    assert_eq!(
        (new.retention_days, new.stt_threads, new.read_speed),
        (30, 4, 2.)
    );
    assert!(!new.use_llm_cleanup && new.screen_context && !new.learn_from_edits);
}
#[test]
fn notes_list_and_reader() {
    let (root, _) = profile();
    let id = "2026-11-24 1000 Q4 planning";
    let d = root.path().join(id);
    fs::create_dir(&d).unwrap();
    fs::write(d.join("summary.md"),"# Q4 planning\n\nTuesday\n\n**With:** Sam\n\n**Calendar:** [open the event](https://calendar.google.com/)\n\n## Next steps\n- [ ] Sam — invite list (Friday)\n* [X] Me — legal\n---\nFull transcript: [transcript.md](transcript.md)").unwrap();
    fs::write(
        d.join("transcript.md"),
        "[0:00:01] hello\n[0:30:00] goodbye",
    )
    .unwrap();
    fs::write(d.join(".murmur-meeting"), "legacy").unwrap();
    let row = notes::list(root.path(), 1);
    assert_eq!(
        row[0],
        json!({"id":id,"title":"Q4 planning","date":"2026-11-24","time":"10:00","steps":2,"minutes":30,"ready":true})
    );
    let data = notes::detail(&d, id);
    assert_eq!(data["calendar"], "https://calendar.google.com/");
    assert_eq!(
        data["sections"][0]["items"],
        json!([{"text":"Sam — invite list (Friday)","done":false},{"text":"Me — legal","done":true}])
    );
    for bad in ["..", ".", "missing", "../outside"] {
        assert!(notes::folder(root.path(), bad).is_err())
    }
}
#[test]
fn today_counts_only_today() {
    let (_d, s) = profile();
    assert!(!s.onboarded());
    storage::append_history(&s.root, json!({"ts":"2020-01-01T12:00:00Z","text":"old"})).unwrap();
    storage::append_history(&s.root, json!({"text":"a b c"})).unwrap();
    let t = notes::today(&s, None);
    assert_eq!(t["words"], 3);
    assert_eq!(t["dictations"], 1);
    assert_eq!(t["meetings"], 0);
    assert_eq!(t["timeline"][0]["kind"], "said");
    assert!(t["next_meeting"].is_null());
    assert!(s.onboarded());
}
#[test]
fn simultaneous_learning_and_manual_word() {
    let (_d, app) = headless();
    app.dispatch("add_word", vec![json!("Existing"), json!("")])
        .unwrap();
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut session = yappr_core::learn::Session::default();
            let mut pasted = String::from("Thanks Brian.");
            let mut before = pasted.clone();
            start.wait();
            session
                .learn(&app.store, &mut pasted, &mut before, "Thanks Bryan.")
                .unwrap();
        });
        start.wait();
        app.dispatch("add_word", vec![json!("Acme"), json!("akmi")])
            .unwrap();
    });
    let mut words = app.store.dictionary();
    words.sort_by_key(|w| w.word.clone());
    assert_eq!(
        json!(words),
        json!([{"word":"Acme","sounds_like":["akmi"]},{"word":"Bryan","sounds_like":["brian"]},{"word":"Existing","sounds_like":[]}])
    );
}
#[test]
fn watcher_rebases_and_undoes() {
    let p = "Thanks Brian, I'll sent the deck.";
    for first in [
        "Thanks Bry, I'll sent the deck.",
        "Thanks Brain, I'll sent the deck.",
        "Thanks Brian, I'll send the deck.",
        "Thanks Brian, I'll sent the slides.",
        p,
    ] {
        let (_d, store) = profile();
        let mut session = yappr_core::learn::Session::default();
        let mut pasted = p.into();
        let mut before = p.into();
        session
            .learn(&store, &mut pasted, &mut before, first)
            .unwrap();
        let last = first
            .replace("Brian", "Bryan")
            .replace("Brain", "Bryan")
            .replace("Bry,", "Bryan,");
        let changes = session
            .learn(&store, &mut pasted, &mut before, &last)
            .unwrap();
        assert_eq!(
            store.dictionary(),
            [Entry {
                word: "Bryan".into(),
                sounds_like: vec!["brian".into()]
            }]
        );
        session
            .learn(&store, &mut pasted, &mut before, "See you Friday.")
            .unwrap();
        assert_eq!(store.dictionary().len(), 1);
        session.undo(changes[0].0, &store).unwrap();
        assert!(store.dictionary().is_empty());
    }
}
#[test]
fn speaker_echo_and_paragraphs() {
    let seg = |s, t: &str| (s, s + 1., t.to_string());
    let rows = meeting::merge([
        vec![
            seg(0., "we will ship the pilot in denver next week"),
            seg(2., "Okay."),
            seg(4., "Thanks."),
            seg(9., "Next."),
        ],
        vec![seg(0., "We will ship the pilot in Denver next week")],
    ]);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].1, "Others");
    assert_eq!(rows[1], (2., "Me", "Okay. Thanks.".into()));
    let rows = meeting::merge([vec![seg(0., "a"), seg(2., "b")], vec![seg(1., "c")]]);
    assert_eq!(
        rows.iter().map(|r| r.1).collect::<Vec<_>>(),
        ["Me", "Others", "Me"]
    );
}

#[test]
fn calendar_metadata_is_local_and_links_are_restricted() {
    use yappr_core::calendar_watch::{allowed_link, attendee_names, event_block};
    let info = json!({"attendees":[{"name":"Sam","email":"sam@example.com"},{"email":"other@example.com"}],
        "meet_link":"https://meet.google.com/abc","calendar_link":"https://calendar.google.com/event"});
    assert_eq!(attendee_names(&info), ["Sam"]);
    assert_eq!(event_block(&info),"**With:** Sam, other@example.com\n\n**Call:** https://meet.google.com/abc\n\n**Calendar:** [open the event](https://calendar.google.com/event)\n\n");
    assert_eq!(event_block(&json!({})), "");
    for url in [
        "https://meet.google.com/abc",
        "https://www.google.com/calendar",
        "https://calendar.google.com/event",
    ] {
        assert!(allowed_link(url))
    }
    for url in [
        "file:///C:/x",
        "http://meet.google.com",
        "https://meet.google.com.example.net/",
        "https://meet.google.com@example.com/",
    ] {
        assert!(!allowed_link(url))
    }
}
#[test]
fn failed_and_completed_chunks_after_crash() {
    for (done, failed, expected) in [(0, vec![], 2), (1, vec![], 1), (2, vec![0], 1)] {
        let (d, store) = profile();
        let dir = storage::new_meeting_dir(d.path(), "Client call", None).unwrap();
        let audio = dir.join("audio");
        fs::create_dir(&audio).unwrap();
        fs::write(dir.join("state.json"),json!({"finished":false,"chunks_done":done,"failed_chunks":failed,"event":{"attendees":[{"name":"Sam","email":"private@example.com"}]}}).to_string()).unwrap();
        fs::write(
            dir.join("transcript.md"),
            "# Client call\n\nMonday\n\n[0:00:01] **Me:** first part\n\n",
        )
        .unwrap();
        let mut track = audio::track::Track::new(&audio, "mic", 1);
        track.write(&vec![0.2; 32000]).unwrap();
        track.close().unwrap();
        fs::write(audio.join("sys_0002.flac"), b"truncated by crash").unwrap();
        store
            .save_dictionary(vec![Entry {
                word: "Okafor".into(),
                sounds_like: vec!["akifer".into()],
            }])
            .unwrap();
        let engine = engine::Fixture("hello from akifer".into(), Default::default());
        let mut notes = meeting::Notes::new(dir.clone(), &store, &engine);
        notes.recover().unwrap();
        let t = notes::markdown(&dir, "transcript.md");
        assert!(t.contains("first part") && t.contains("recovered after Yappr was closed"));
        assert_eq!(t.matches("hello from Okafor").count(), expected);
        if done == 1 {
            assert!(t.contains("[0:05:00] **Me:** hello from Okafor"))
        }
        assert!(!audio.exists());
        assert!(storage::unfinished_meetings(d.path()).is_empty());
        assert_eq!(meeting::state(&dir)["failed_chunks"], json!([]));
        assert!(notes::markdown(&dir, "summary.md").contains("**With:** Sam"));
    }
}

fn headless() -> (tempfile::TempDir, std::sync::Arc<runtime::App>) {
    let d = tempfile::tempdir().unwrap();
    let store = Store::with_vault(
        d.path(),
        Vault(format!("YapprRustTest-{}", rand::random::<u64>())),
    )
    .unwrap();
    let f = std::sync::Arc::new(engine::Fixture("speech".into(), Default::default()));
    (
        d,
        runtime::make_app(store, f.clone(), f, bar::Bar::detached().0),
    )
}
#[test]
fn window_roundtrip() {
    let (d, app) = headless();
    let call = |m, args| app.dispatch(m, args).unwrap();
    app.store
        .update_settings(|s| s.meetings_dir = d.path().join("notes").display().to_string())
        .unwrap();
    let state = || call("state", vec![]);
    let initial = state();
    // Exercise window commands without opening external apps or starting OAuth.
    let invoke = |m, args| {
        let v = call(m, args);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&serde_json::to_vec(&v).unwrap()).unwrap(),
            v
        );
        v
    };
    for method in ["resummarize", "open_notes_folder"] {
        assert!(app
            .dispatch(method, vec![json!("../outside")])
            .unwrap_err()
            .to_string()
            .contains("No such meeting"));
    }
    for method in ["log", "check_updates", "reset_bar_position"] {
        assert_eq!(invoke(method, vec![]), true);
    }
    assert_eq!(
        invoke("save_settings", vec![json!({"read_speed":1.2})])["ok"],
        true
    );
    assert_eq!(
        invoke("set_api_key", vec![json!("openai"), json!("")]),
        false
    );
    assert_eq!(
        invoke(
            "test_connection",
            vec![json!("openai"), json!("http://example.com")]
        )["ok"],
        false
    );
    assert!(invoke("microphones", vec![]).is_array());
    assert_eq!(
        invoke("hear_sample", vec![json!("af_heart"), json!(1.2)]),
        true
    );
    use std::sync::atomic::Ordering::SeqCst;
    app.signing.store(true, SeqCst);
    assert_eq!(invoke("google_connect", vec![])["busy"], true);
    assert_eq!(invoke("google_cancel", vec![])["connected"], false);
    app.signing.store(false, SeqCst);
    assert_eq!(invoke("google_disconnect", vec![])["connected"], false);
    assert_eq!(
        initial["provider_defaults"],
        json!({"claude":["claude-haiku-5-5",0.10,0.50],"openai":["gpt-4.1-nano",0.10,0.40]})
    );
    assert_eq!(initial["onboarded"], false);
    std::fs::write(d.path().join("history.jsonl"), "").unwrap();
    assert_eq!(state()["onboarded"], true);
    std::fs::remove_file(d.path().join("history.jsonl")).unwrap();
    assert_eq!(
        initial["providers"],
        json!({"claude":"Claude (Anthropic)","openai":"OpenAI-compatible"})
    );
    for k in [
        "settings",
        "provider_defaults",
        "has_key",
        "voices",
        "start_with_windows",
        "version",
        "onboarded",
        "checklist_hidden",
        "dictated_once",
        "calendar_connected",
        "google",
        "meeting_active",
        "dictionary",
        "bar_moved",
    ] {
        assert!(initial.get(k).is_some(), "{k}");
    }
    assert_eq!(initial["calendar_connected"], false);
    app.store
        .vault
        .set("google-refresh-token", "local-fixture")
        .unwrap();
    app.calendar.lock().unwrap().last_error = "Calendar unavailable".into();
    let connected = state();
    app.store.vault.set("google-refresh-token", "").unwrap();
    assert_eq!(connected["calendar_connected"], true);
    assert_eq!(connected["google"]["error"], "Calendar unavailable");
    app.store
        .update_settings(|s| s.calendar_ics_url = "file:///example.ics".into())
        .unwrap();
    assert_eq!(state()["calendar_connected"], true);
    assert_eq!(state()["onboarded"], false);
    assert_eq!(state()["checklist_hidden"], false);
    call("finish_onboarding", vec![]);
    call("dismiss_checklist", vec![]);
    assert_eq!(state()["onboarded"], true);
    assert_eq!(state()["checklist_hidden"], true);
    app.request_page(String::new());
    assert_eq!(call("take_page", vec![]), "");
    app.request_page("settings".into());
    app.request_page(String::new());
    assert_eq!(call("take_page", vec![]), "settings");
    assert_eq!(call("take_page", vec![]), "");
    call(
        "add_word",
        vec![json!("Kiyosaki"), json!("key a saki, kiyo saki")],
    );
    assert_eq!(
        call("add_word", vec![json!("kiyosaki"), json!("")]),
        json!([{"word":"kiyosaki","sounds_like":[]}])
    );
    assert_eq!(call("remove_word", vec![json!("KIYOSAKI")]), json!([]));
    let id = "2026-11-24 1000 Q4 planning";
    let dir = d.path().join("notes").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("summary.md"), "# Q4 planning\n\nTuesday\n\n").unwrap();
    fs::write(dir.join("transcript.md"), "[0:00:01] text").unwrap();
    assert_eq!(call("meeting", vec![json!(id)])["title"], "Q4 planning");
    assert_eq!(call("transcript", vec![json!(id)]), "[0:00:01] text");
    storage::append_history(d.path(), json!({"raw":"a","text":"b","method":"rules"})).unwrap();
    for m in [
        "today",
        "meetings",
        "usage",
        "dictations",
        "last_dictation",
        "google_status",
        "state",
    ] {
        let v = call(m, vec![]);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&serde_json::to_vec(&v).unwrap()).unwrap(),
            v
        );
    }
    for s in ["..", ".", "missing", "../outside", "C:/Windows"] {
        assert!(app.dispatch("meeting", vec![json!(s)]).is_err());
        assert!(app.dispatch("transcript", vec![json!(s)]).is_err());
    }
    assert_eq!(
        call(
            "open_link",
            vec![json!("https://meet.google.com.example.org/")]
        ),
        false
    );
    assert!(d.path().join(".checklist-hidden").exists());
}
#[test]
fn window_settings_persist_atomically() {
    let (d, app) = headless();
    let save = |v| app.dispatch("save_settings", vec![v]).unwrap();
    let old = app.llm.lock().unwrap().clone();
    for v in [
        json!(null),
        json!(""),
        json!(" "),
        json!(0),
        json!(-1),
        json!("no"),
    ] {
        assert_eq!(
            save(json!({"retention_days":v,"read_speed":1.7}))["ok"],
            false
        );
        assert_eq!(app.store.settings().read_speed, 1.3);
        assert_eq!(app.store.settings().retention_days, 90);
        assert!(!d.path().join("settings.json").is_file());
    }
    assert!(
        save(json!({"llm_provider":"openai","llm_base_url":"http://example.org"}))["error"]
            .as_str()
            .unwrap()
            .contains("Nothing was saved")
    );
    assert_eq!(app.store.settings().llm_provider, "claude");
    assert_eq!(
        save(
            json!({"retention_days":"30","stt_threads":100,"read_speed":3,"use_llm_cleanup":false,"screen_context":true,"learn_from_edits":false})
        )["ok"],
        true
    );
    let v: serde_json::Value =
        serde_json::from_slice(&fs::read(d.path().join("settings.json")).unwrap()).unwrap();
    assert_eq!(v["retention_days"], 30);
    assert_eq!(v["stt_threads"], 4);
    assert_eq!(v["read_speed"], 2.0);
    assert_eq!(v["use_llm_cleanup"], false);
    assert_eq!(v["learn_from_edits"], false);
    assert_eq!(v["screen_context"], true);
    assert!(!std::sync::Arc::ptr_eq(&old, &app.llm.lock().unwrap()));
}
#[test]
fn plain_connection_errors() {
    use yappr_core::llm::plain_error;
    for (error, part) in [
        ("Error code: 401 - invalid x-api-key", "key wasn't accepted"),
        ("timed out", "internet"),
        ("[WinError 10061] connection refused", "Couldn't reach"),
    ] {
        let msg = plain_error(error);
        assert!(msg.contains(part), "{msg}");
        assert!(!msg.contains("Error") && !msg.contains("Win"));
    }
    assert!(!plain_error("could not generate a reply").contains("out of credit"));
}

#[test]
fn calendar_summary_keeps_links_local() {
    let (d, store) = profile();
    fs::write(d.path().join("transcript.md"), "# Planning\n\nTuesday\n\n").unwrap();
    let info = json!({"attendees":[{"name":"Sam","email":"private@example.com"},{"email":"anonymous@example.com"}],"calendar_link":"https://calendar.google.com/event","meet_link":"https://meet.google.com/abc"});
    for event in [json!(null), info] {
        fs::write(
            d.path().join("state.json"),
            json!({"event":event}).to_string(),
        )
        .unwrap();
        meeting::summarize(d.path(), &store).unwrap();
        let prompt = meeting::summary_prompt(&store, &event);
        let body = notes::markdown(d.path(), "summary.md");
        assert!(!prompt.contains("example.org") && !prompt.contains("google.com"));
        if event.is_null() {
            assert!(!prompt.contains("Correct spellings"));
            assert_eq!(
                body.trim(),
                "# Planning\n\nTuesday\n\n_No speech was captured._"
            );
        } else {
            assert!(prompt.ends_with("Correct spellings of names/terms: Sam"));
            let data = notes::detail(d.path(), "Planning");
            assert_eq!(data["with"], "Sam, anonymous@example.com");
            assert_eq!(data["calendar"], event["calendar_link"]);
            assert_eq!(data["call"], event["meet_link"]);
        }
    }
}

#[test]
fn python_settings_roundtrip() {
    let (dir, store) = profile();
    let file = dir.path().join("settings.json");
    let from_python = include_str!("python-settings.fixture");
    let load = |raw: &str| {
        fs::write(&file, raw).unwrap();
        Store::with_vault(dir.path(), store.vault.clone())
            .unwrap()
            .settings()
    };
    let actual = json!(load(from_python));
    let expected: serde_json::Value = serde_json::from_str(from_python).unwrap();
    assert_eq!(
        actual.as_object().unwrap().len(),
        expected.as_object().unwrap().len()
    );
    for (key, value) in expected.as_object().unwrap() {
        if value.is_number() {
            assert_eq!(actual[key].as_f64(), value.as_f64(), "{key}")
        } else {
            assert_eq!(&actual[key], value, "{key}")
        }
    }
    let legacy = load(
        r#"{"llm_model":"legacy","unknown":true,"bar_position":[0,1],"read_speed":2,"retention_days":"bad"}"#,
    );
    assert_eq!(legacy.llm_provider, "openai");
    assert_eq!(legacy.llm_model, "legacy");
    assert_eq!(legacy.bar_position, vec![0., 1.]);
    assert_eq!(legacy.read_speed, 2.);
    assert_eq!(legacy.retention_days, Settings::default().retention_days);
    assert_eq!(json!(load("{")), json!(Settings::default()));
}
#[test]
fn field_contract() {
    let s = Settings::default();
    let defaults = json!({"llm_provider":"claude","llm_base_url":"https://api.openai.com/v1","llm_model":"claude-haiku-5-5","llm_summary_model":"","price_in_per_m":0.1,"price_out_per_m":0.5,"llm_timeout_s":4.0,"use_llm_cleanup":true,"learn_from_edits":true,"screen_context":false,"stt_model":yappr_stt::MODEL,"stt_quantization":"int8","stt_threads":4,"stt_idle_unload_min":10.0,"mic_device":"","meetings_dir":s.meetings_dir,"retention_days":90,"calendar_ics_url":"","calendar_prompt_min_before":1.0,"google_email":"","read_voice":"af_heart","read_speed":1.3,"show_bar":true,"bar_position":[],"auto_update":true});
    assert_eq!(json!(s), defaults);
    for (k, v) in defaults.as_object().unwrap() {
        let alt = match k.as_str() {
            "llm_provider" => json!("openai"),
            "read_voice" => json!("bm_george"),
            "llm_base_url" => json!("https://example.org"),
            "bar_position" => json!([0.2, 0.3]),
            _ if v.is_boolean() => json!(!v.as_bool().unwrap()),
            _ if v.is_f64() => json!(1.5),
            _ if v.is_number() => json!(7),
            _ => json!("different"),
        };
        let next = api::changes(&s, &json!({(k):alt})).unwrap();
        let locked = matches!(
            k.as_str(),
            "llm_timeout_s"
                | "stt_model"
                | "stt_quantization"
                | "stt_threads"
                | "google_email"
                | "bar_position"
        );
        assert_eq!(&json!(next)[k], if locked { v } else { &alt }, "{k}");
    }
    assert_eq!(
        api::changes(&s, &json!({"read_voice":"bogus","read_speed":0.1}))
            .unwrap()
            .read_voice,
        "af_heart"
    );
    assert_eq!(
        api::changes(&s, &json!({"read_speed":0.1}))
            .unwrap()
            .read_speed,
        0.8
    );
}

#[test]
fn profile_files_and_usage() -> anyhow::Result<()> {
    use yappr_core::{
        config::provider_defaults,
        llm::{make_llm, usage_summary},
    };
    assert_eq!(provider_defaults("claude"), ("claude-haiku-5-5", 0.1, 0.5));
    assert_eq!(provider_defaults("openai"), ("gpt-4.1-nano", 0.1, 0.4));
    let (d, app) = headless();
    let root = d.path();
    let read = || Store::with_vault(root, app.store.vault.clone()).unwrap();
    let settings = root.join("settings.json");
    let dict = root.join("dictionary.json");
    fs::write(&settings, b"bad")?;
    fs::write(&dict, b"bad")?;
    assert_eq!(read().settings(), Settings::default());
    assert!(read().dictionary().is_empty());
    fs::write(&settings, r#"{"read_speed":1.6,"unrelated":true}"#)?;
    let s = read().settings();
    assert_eq!(s.read_speed, 1.6);
    assert_eq!(s.retention_days, 90);
    fs::write(
        &dict,
        r#"[{"word":" Ada ","sounds_like":["  a da "," "]},{"word":"  "},{}]"#,
    )?;
    assert_eq!(
        json!(read().dictionary()),
        json!([{"word":"Ada","sounds_like":["a da"]}])
    );
    let usage = root.join("usage.jsonl");
    assert!(!make_llm(&s, String::new(), usage.clone()).available());
    assert_eq!(usage_summary(&usage, 30)["projected_month_usd"], 0.0);
    let now = chrono::Utc::now();
    let row = |days| {
        json!({"ts":(now-chrono::TimeDelta::days(days)).to_rfc3339(),"in":20,"out":5,"usd":0.123456}).to_string()
    };
    fs::write(
        &usage,
        [row(0), row(5), row(31), "malformed".into()].join("\n"),
    )?;
    assert_eq!(
        usage_summary(&usage, 30),
        json!({"calls":2,"days_with_use":2,"tokens_in":40,"tokens_out":10,"usd":0.2469,"span_days":5.0,"projected_month_usd":1.48})
    );
    let r = app.dispatch(
        "test_connection",
        vec![
            json!("openai"),
            json!("http://example.org"),
            json!("local"),
            json!("fake"),
        ],
    )?;
    assert_eq!(r["ok"], false);
    assert!(r["message"].as_str().unwrap().contains("https"));
    Ok(())
}
