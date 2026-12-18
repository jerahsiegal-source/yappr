use serde_json::json;
use tempfile::tempdir;
use yappr_core::{cleanup::apply_dictionary, config::*, learn::Session, Vault};
#[test]
fn isolated_provider_keys() {
    // Run assertions in a child with sanitized env so no parallel test observes overrides.
    if let Ok(mode) = std::env::var("CORE_KEY_TEST_MODE") {
        let t = tempdir().unwrap();
        let vault = Vault(format!(
            "profile-test-{}",
            t.path().file_name().unwrap().to_string_lossy()
        ));
        match mode.as_str() {
            "stored" => {
                vault.set_api_key("claude", "sk-ant-1").unwrap();
                vault.set_api_key("openai", "sk-oa-1").unwrap();
                assert_eq!(vault.get_api_key("claude"), "sk-ant-1");
                assert_eq!(vault.get_api_key("openai"), "sk-oa-1");
                for p in ["claude", "openai"] {
                    vault.set_api_key(p, "").unwrap();
                    assert_eq!(vault.get_api_key(p), "")
                }
            }
            "legacy" => {
                assert_eq!(vault.get_api_key("claude"), "sk-ant-env-old");
                assert_eq!(vault.get_api_key("openai"), "")
            }
            "modern" => {
                assert_eq!(vault.get_api_key("claude"), "sk-ant-env-new");
                assert_eq!(vault.get_api_key("openai"), "")
            }
            "both" => {
                assert_eq!(vault.get_api_key("claude"), "sk-ant-env-new");
                assert_eq!(vault.get_api_key("openai"), "sk-oa-env")
            }
            _ => panic!(),
        };
        return;
    }
    for mode in ["stored", "legacy", "modern", "both"] {
        let mut c = std::process::Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "isolated_provider_keys"])
            .env("CORE_KEY_TEST_MODE", mode);
        for k in [
            "YAPPR_ANTHROPIC_API_KEY",
            "MURMUR_ANTHROPIC_API_KEY",
            "YAPPR_API_KEY",
            "MURMUR_API_KEY",
        ] {
            c.env_remove(k);
        }
        if mode != "stored" {
            c.env("MURMUR_ANTHROPIC_API_KEY", "sk-ant-env-old");
        }
        if matches!(mode, "modern" | "both") {
            c.env("YAPPR_ANTHROPIC_API_KEY", "sk-ant-env-new");
        }
        if mode == "both" {
            c.env("YAPPR_API_KEY", "sk-oa-env");
        }
        let out = c.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        )
    }
}
#[test]
fn settled_edit_sequences() {
    let p = "Thanks Brian, I'll send the deck to Kaitlyn before Friday.";
    for first in [
        "Brian", "Bry", "Brain", "Bryan", "grammar", "word", "manual",
    ] {
        let t = tempdir().unwrap();
        let store = Store::new(t.path()).unwrap();
        let mut session = Session::default();
        let mut pasted = p.to_string();
        let mut before = pasted.clone();
        let initial = match first {
            "grammar" => p.replace("send", "sent"),
            "word" => p.replace("deck", "slides"),
            "manual" => p.replace("Brian", "Bryan"),
            _ => p.replace("Brian", first),
        };
        let notices = session
            .learn(&store, &mut pasted, &mut before, &initial)
            .unwrap();
        if first == "manual" {
            session.undo(notices[0].0, &store).unwrap();
            store
                .save_dictionary(vec![Entry {
                    word: "Bryan".into(),
                    ..Default::default()
                }])
                .unwrap();
            session.undo(notices[0].0, &store).unwrap();
            session
                .learn(
                    &store,
                    &mut pasted,
                    &mut before,
                    &p.replace("Brian", "Bryn"),
                )
                .unwrap();
            assert!(store
                .dictionary()
                .iter()
                .any(|e| e.word == "Bryan" && e.sounds_like.is_empty()));
            continue;
        }
        let after = match first {
            "grammar" | "word" => initial.replace("Brian", "Bryan"),
            "Bryan" => "See you Friday.".into(),
            _ => p.replace("Brian", "Bryan"),
        };
        let notices = session
            .learn(&store, &mut pasted, &mut before, &after)
            .unwrap();
        assert_eq!(
            json!(store.dictionary()),
            json!([{"word":"Bryan","sounds_like":["brian"]}]),
            "{first}"
        );
        assert_eq!(
            apply_dictionary("My brain hurts, ask Brian.", &store.dictionary()),
            "My brain hurts, ask Bryan."
        );
        if first == "Brian" {
            assert_eq!(notices[0].1, "Added Bryan to dictionary");
            session.undo(notices[0].0, &store).unwrap();
            assert!(store.dictionary().is_empty())
        }
    }
}
#[test]
fn concurrent_updates_and_onboarding() {
    let t = tempdir().unwrap();
    let s = Store::new(t.path()).unwrap();
    s.set_onboarded().unwrap();
    assert!(s.onboarded());
    std::thread::scope(|scope| {
        for i in 0..10 {
            let s = &s;
            scope.spawn(move || {
                s.update_dictionary(|d| {
                    let mut v = d.to_vec();
                    v.push(Entry {
                        word: i.to_string(),
                        ..Default::default()
                    });
                    (v, ())
                })
                .unwrap()
            });
        }
    });
    assert_eq!(Store::new(t.path()).unwrap().dictionary().len(), 10)
}
