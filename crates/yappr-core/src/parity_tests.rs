//! Text rules compared with the Python app on 400 generated inputs (tests/fixtures/text_cases.json,
//! made by running yappr.cleanup / screen / learn / storage from the Python source).

use crate::config::Entry;
use crate::screen::ScreenTerms;
use serde_json::Value;

#[test]
fn text_rules_match_python() {
    let raw = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/text_cases.json"));
    let cases: Vec<Value> = serde_json::from_str(raw).unwrap();
    assert_eq!(cases.len(), 400);
    let dict = vec![
        Entry { word: "Acme".into(), sounds_like: vec!["akmi".into()] },
        Entry { word: "Siobhan".into(), sounds_like: vec!["shivawn".into(), "shiv on".into()] },
    ];
    for c in &cases {
        let t = c["t"].as_str().unwrap();
        let o = c["o"].as_str().unwrap();
        assert_eq!(crate::cleanup::rule_clean(t, &dict), c["rule"], "rule_clean {t:?}");
        assert_eq!(crate::cleanup::tidy(t), c["tidy"], "tidy {t:?}");
        assert_eq!(crate::cleanup::needs_llm(t), c["needs"], "needs_llm {t:?}");
        assert_eq!(crate::cleanup::looks_like_cleanup(t, o), c["looks"], "looks_like_cleanup {t:?} {o:?}");
        assert_eq!(crate::cleanup::strip_wrappers(o), c["strip"], "strip {o:?}");
        let terms: ScreenTerms = serde_json::from_value(c["terms"].clone()).unwrap();
        assert_eq!(crate::screen::extract_terms(&format!("{t} {o}")), terms, "extract_terms {t:?}");
        let keys: Vec<String> = t.split_whitespace().map(crate::screen::spelling_key).collect();
        let want: Vec<String> = serde_json::from_value(c["keys"].clone()).unwrap();
        assert_eq!(keys, want, "spelling_key {t:?}");
        assert_eq!(crate::learn::tokens(t), serde_json::from_value::<Vec<String>>(c["tokens"].clone()).unwrap(), "tokens {t:?}");
        assert_eq!(crate::storage::safe_name(t), c["safe"], "safe_name {t:?}");
        let fix = crate::screen::screen_fix(t, Some(&crate::screen::extract_terms(o)));
        assert_eq!(serde_json::json!([fix.0, fix.1]), c["fix"], "screen_fix {t:?}");
        let resp: Vec<Vec<String>> = crate::learn::respellings(t, t, o, None).into_iter().map(|(a, b)| vec![a, b]).collect();
        assert_eq!(serde_json::json!(resp), c["resp"], "respellings {t:?}");
    }
}
