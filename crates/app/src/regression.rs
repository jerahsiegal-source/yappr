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
