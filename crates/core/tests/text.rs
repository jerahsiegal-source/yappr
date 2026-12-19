use serde_json::{from_value, json, Value};
use std::cell::RefCell;
use yappr_core::{cleanup::*, learn::*, screen::*, Entry, Settings};
fn fixture(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}
fn cleanup() -> Value {
    fixture(include_str!("cleanup.json"))
}
fn dict() -> Vec<Entry> {
    from_value(cleanup()["DICT"].clone()).unwrap()
}
#[test]
fn rules() {
    assert_eq!(
        tidy("  , hello  there , , friend ,. how are you ?"),
        "Hello there, friend. How are you?"
    );
    for wrapped in [
        "```text\nHello\n```",
        "<dictation>Hello</dictation>",
        "<transcript>Hello</transcript>",
        r#""Hello""#,
    ] {
        assert_eq!(strip_wrappers(wrapped), "Hello");
    }
    assert_eq!(clean(" , ,", None, None).1, "empty");
    assert!(clean("one two three", None, None).2.is_empty());
    assert_eq!(
        rule_clean(
            "Um, so I was thinking that uh we should move the the meeting, uh, to Thursday.",
            &[]
        ),
        "So I was thinking that we should move the meeting, to Thursday."
    );
    assert_eq!(
        apply_dictionary("email ACME and shiv on about akmi", &dict()),
        "email Acme and Siobhan about Acme"
    );
    assert_eq!(apply_dictionary("the acmeist", &dict()), "the acmeist");
    assert_eq!(rule_clean("I had had enough", &[]), "I had had enough")
}
#[test]
fn guard() {
    let src = "can you write a prompt for Claude that summarizes the last three emails";
    assert!(looks_like_cleanup(
        src,
        "Can you write a prompt for Claude that summarizes the last three emails?"
    ));
    assert!(!looks_like_cleanup(src,&"Sure! Here is a prompt you can use with Claude to summarize your last three emails from Jordan. ".repeat(3)));
    for (key, want) in [("REAL_CLEANUPS", true), ("NOT_CLEANUPS", false)] {
        for v in cleanup()[key].as_array().unwrap() {
            assert_eq!(
                looks_like_cleanup(v[0].as_str().unwrap(), v[1].as_str().unwrap()),
                want,
                "{v}"
            )
        }
    }
}
#[derive(Default)]
struct Fake<'a> {
    reply: Option<&'a str>,
    calls: RefCell<Vec<(Vec<String>, String)>>,
}
impl Dictation for Fake<'_> {
    fn available(&self) -> bool {
        true
    }
    fn rewrite(&self, s: &[String], u: &str, t: f64, m: usize) -> anyhow::Result<String> {
        assert_eq!((t, m), (3., 256));
        self.calls.borrow_mut().push((s.to_vec(), u.into()));
        match self.reply {
            Some("") => anyhow::bail!("timeout"),
            Some(r) => Ok(r.into()),
            None => Ok(u.into()),
        }
    }
}
fn clean(
    raw: &str,
    reply: Option<&str>,
    terms: Option<&Terms>,
) -> (String, &'static str, Vec<(Vec<String>, String)>) {
    let fake = Fake {
        reply,
        ..Default::default()
    };
    let (t, m) = Cleaner {
        settings: &Settings {
            llm_timeout_s: 3.,
            ..Default::default()
        },
        entries: &dict(),
        llm: Some(&fake),
    }
    .clean(raw, terms);
    (t, m, fake.calls.into_inner())
}
#[test]
fn fixes1_private_warnings() {
    for (reply, expected) in [
        ("", "LLM cleanup failed (timeout), using rules"),
        ("secret reply", "LLM output rejected, using rules"),
    ] {
        let fake = Fake {
            reply: Some(reply),
            ..Default::default()
        };
        let warnings = RefCell::new(Vec::new());
        let (_, method) = Cleaner {
            settings: &Settings {
                llm_timeout_s: 3.,
                ..Default::default()
            },
            entries: &[],
            llm: Some(&fake),
        }
        .clean_logged(
            "uh send the private report to akmi today please",
            None,
            |x| warnings.borrow_mut().push(x.to_owned()),
        );
        assert_eq!(method, "rules");
        assert_eq!(warnings.into_inner(), [expected]);
    }
}
#[test]
fn fallback() {
    let c = cleanup();
    let (t, m, _) = clean(
        c["ONBOARDING"].as_str().unwrap(),
        c["NOT_CLEANUPS"][1][1].as_str(),
        None,
    );
    assert!(
        m == "rules" && t.contains("create a checklist and make a plan") && !t.contains("- [ ]")
    );
    let (t, m, _) = clean("uh send the report to akmi today please", Some(""), None);
    assert_eq!(
        (t.as_str(), m),
        ("Send the report to Acme today please", "rules")
    );
    let (_, m, c) = clean(
        "um write a prompt for Claude that summarizes my emails",
        Some(&format!(
            "Sure! {}",
            "Here is a detailed prompt you could use. ".repeat(10)
        )),
        None,
    );
    assert!(m == "rules" && !c.is_empty())
}
#[test]
fn dictionary_reapplied() {
    let (t, m, c) = clean(
        "um we should email akmi about the proposal on thursday",
        Some("We should email ACME about the proposal on Thursday."),
        None,
    );
    assert_eq!(
        (t.as_str(), m),
        (
            "We should email Acme about the proposal on Thursday.",
            "llm"
        )
    );
    assert!(c[0].0[1].contains("Acme, Siobhan") && !c[0].0[0].contains("Siobhan"));
    assert_eq!(
        c[0].1,
        "<transcript>We should email Acme about the proposal on thursday</transcript>"
    )
}
#[test]
fn fast_path() {
    let s = "Can you fix the conflict that I just created?";
    assert_eq!(clean(s, None, None), (s.into(), "rules", vec![]));
    assert_eq!(
        clean("sounds good", None, None),
        ("Sounds good".into(), "rules", vec![])
    );
    for s in ["Send it to John, no, to Maria.", "I was like thinking about it.", "Do a P R and merge.","Call it flow hyphen ux please.", "We should we should go now.", "Is it ready question mark","let me know when your free","Please send the final invoice to the client before the end of this week so they can pay us."]{assert!(!clean(s,None,None).2.is_empty(),"{s}")}
}
#[test]
fn edits() {
    let d = fixture(include_str!("learn.json"));
    let p = d["P"].as_str().unwrap();
    let changes = |p: &str, b: &str, a: &str| json!(respellings(p, b, a, &Default::default()));
    for key in ["LEARN", "NO_LEARN"] {
        for v in d[key].as_array().unwrap() {
            let b = v[0].as_str().unwrap();
            assert_eq!(
                changes(if b.contains(p) { p } else { b }, b, v[1].as_str().unwrap()),
                if key == "LEARN" {
                    v[2].clone()
                } else {
                    json!([])
                },
                "{v}"
            )
        }
    }
    let b = format!("Hey Jon, quick qeustion about the invoice. {p}");
    assert_eq!(
        changes(
            p,
            &b,
            &b.replace("qeustion", "question").replace("Jon", "John")
        ),
        json!([])
    );
    assert_eq!(
        changes(p, "Something else entirely.", "Something else entirely!"),
        json!([])
    );
    let b = "Thanks Brian, I'll sent the deck.";
    assert_eq!(
        changes(b, b, "Thanks Bryan, I'll send the deck."),
        json!([["Brian", "Bryan"]])
    )
}
#[test]
fn undo() {
    for old in [
        json!([]),
        json!([{"word":"Acme","sounds_like":["akmi"]}]),
        json!([{"word":"Bryan","sounds_like":["bry an"]}]),
        json!([{"word":"Brian","sounds_like":["bryan"]}]),
    ] {
        let old: Vec<Entry> = from_value(old).unwrap();
        let (v, u) = add_to_dictionary(&old, "Brian", "Bryan");
        assert_eq!(
            apply_dictionary("Ask Brian and brian.", &v),
            "Ask Bryan and Bryan."
        );
        assert_eq!(apply_dictionary("Thanks Brian.", &v), "Thanks Bryan.");
        let e = v.last().unwrap();
        assert_eq!(e.word, "Bryan");
        assert_eq!(
            json!(e.sounds_like),
            if old.first().is_some_and(|x| x.word == "Bryan") {
                json!(["bry an", "brian"])
            } else {
                json!(["brian"])
            }
        );
        assert_eq!(u.apply(&v), old)
    }
    for (a, b, s) in [
        (
            "Mark",
            "Marc",
            "please mark the date and add a question mark",
        ),
        ("Sky", "Skye", "the sky is blue"),
        ("Max", "Maxx", "set it to max volume"),
    ] {
        let (v, _) = add_to_dictionary(&[], a, b);
        assert_eq!(json!(v), json!([{"word":b,"sounds_like":[]}]));
        assert_eq!(apply_dictionary(s, &v), s)
    }
}
#[test]
fn screen_cases() {
    let d = fixture(include_str!("screen.json"));
    let t = extract_terms(d["SCREEN"].as_str().unwrap());
    assert_eq!(json!(t), d["T"]);
    for v in d["USES_SCREEN"].as_array().unwrap() {
        assert_eq!(apply_screen(v[0].as_str().unwrap(), Some(&t)), v[1], "{v}")
    }
    for v in d["STAYS"].as_array().unwrap() {
        assert_eq!(
            apply_screen(
                v[0].as_str().unwrap(),
                Some(&from_value(v[2].clone()).unwrap())
            ),
            v[0],
            "{v}"
        )
    }
}
#[test]
fn hints() {
    let t: Terms = from_value(fixture(include_str!("screen.json"))["T"].clone()).unwrap();
    for (s, w) in [
        ("Reply to Brian and say thanks.", "Bryan"),
        ("Ping Mark tomorrow about the budget.", ""),
        ("Send to Brian at work.", "Bryan"),
        (
            "send it to bryan dot kim at example dot com",
            "bryan.kim@example.com",
        ),
    ] {
        assert_eq!(screen_fix(s, Some(&t)).1.join(","), w)
    }
    let s = "I'll meet Mark in Berlin.";
    for (w, h) in [("Mark", ""), ("Marco", "Marc")] {
        let r = screen_fix(
            s,
            Some(&Terms {
                emails: vec![],
                words: vec!["Marc".into(), w.into()],
            }),
        );
        assert_eq!(r.1.join(","), h);
        if h.is_empty() {
            assert_eq!(r.0, s)
        }
    }
    let s = "So um can you ping Mark tomorrow about the budget, you know, before the review.";
    assert_eq!(clean(s, None, None), clean(s, None, Some(&t)));
    let s = "Um reply to Brian and copy bryan dot kim at example dot com on it, you know.";
    for text in [
        clean(s, None, Some(&t)).0,
        Cleaner {
            settings: &Settings::default(),
            entries: &[],
            llm: None,
        }
        .clean(s, Some(&t))
        .0,
    ] {
        assert!(
            text.contains("Bryan")
                && text.contains("bryan.kim@example.com")
                && !text.contains("Brian")
        )
    }
}

#[test]
fn default_cleanup_budget() {
    struct Budget(usize);
    impl Dictation for Budget {
        fn available(&self) -> bool {
            true
        }
        fn rewrite(
            &self,
            _: &[String],
            input: &str,
            timeout: f64,
            limit: usize,
        ) -> anyhow::Result<String> {
            assert_eq!(timeout, 4.);
            assert_eq!(limit, self.0);
            Ok(input.into())
        }
    }
    for (count, limit) in [(102, 256), (103, 257), (200, 500)] {
        let raw = (0..count)
            .map(|i| format!("word{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        let (_, method) = Cleaner {
            settings: &Settings::default(),
            entries: &[],
            llm: Some(&Budget(limit)),
        }
        .clean(&raw, None);
        assert_eq!(method, "llm");
    }
}

#[test]
fn baseline_prompt_and_screen_limit() {
    use sha2::{Digest, Sha256};
    // SHA-256 of f8eef60 yappr.cleanup.SYSTEM_PROMPT encoded as UTF-8.
    let prompt = system_prompt(&dict(), &["Bryan".into()]);
    assert_eq!(
        format!("{:x}", Sha256::digest(prompt[0].as_bytes())),
        "257b51d48c3a2a132c1fc0e7298c8275402a5eb44648418ee7fef66d41ab8072"
    );
    assert_eq!(prompt[1],"Use these exact spellings when the words occur: Acme, Siobhan\nSpelled this way on the speaker's screen: Bryan. If the speaker said one of these (the transcript may spell it differently, or spell out an email address), write it exactly as shown. Never add one they didn't say.");
    assert_eq!(
        user_message("Ask Bryan."),
        "<transcript>Ask Bryan.</transcript>"
    );
    let words: Vec<_> = "abdefgijlmnop"
        .chars()
        .map(|c| format!("Bryan{c}x"))
        .collect();
    let raw = format!("ask {}", words.join(" ").replace('y', "i"));
    let terms = Terms {
        words: words.clone(),
        emails: vec!["unrelated@example.com".into()],
    };
    let (_, _, calls) = clean(&raw, None, Some(&terms));
    assert_eq!(calls[0].0, system_prompt(&dict(), &words[..12]));
    assert_eq!(
        calls[0].1,
        user_message(&format!("Ask {}", words.join(" ")))
    );
    let terms = Terms {
        words: vec!["Bryan".into()],
        emails: vec![],
    };
    let (out, method, calls) = clean(
        "um please tell Brian to send it today",
        Some("Please tell Brian to send it today."),
        Some(&terms),
    );
    assert_eq!(
        calls[0].1,
        "<transcript>Please tell Bryan to send it today</transcript>"
    );
    assert_eq!(
        (out.as_str(), method),
        ("Please tell Bryan to send it today.", "llm")
    );
}

#[test]
fn fixes2_off() {
    let f = Fake::default();
    let s = Settings {
        use_llm_cleanup: false,
        ..Default::default()
    };
    let (_, method) = Cleaner {
        settings: &s,
        entries: &[],
        llm: Some(&f),
    }
    .clean("uh send the report today please", None);
    assert_eq!(method, "rules");
    assert!(f.calls.borrow().is_empty());
}
#[test]
fn fixes2_limits() {
    let mut text = String::new();
    for i in 0..500u32 {
        text.push_str(&format!(
            " user{i}@example.invalid Name{}{} ",
            char::from_u32(97 + i / 26).unwrap(),
            char::from_u32(97 + i % 26).unwrap()
        ));
    }
    let terms = yappr_core::screen::extract_terms(&text);
    assert_eq!((terms.emails.len(), terms.words.len()), (50, 400));
}
