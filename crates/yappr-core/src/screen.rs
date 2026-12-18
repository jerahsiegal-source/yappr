//! Spell names and email addresses the way the window you're dictating into spells them
//! (port of yappr/screen.py, logic only; reading the window is yappr-win's UI Automation).
//!
//! Off unless the user turns on "screen context". When a dictation starts, Yappr reads the text of the
//! foreground window (UI Automation, password fields skipped) in the background while the user talks, and
//! keeps only the names, email addresses and unusual words in it, in memory, for that one dictation.
//!
//! After transcription, a word that sounds like one of those ("Brian" said, "Bryan" on screen) takes the
//! on-screen spelling, and a spoken email address ("bryan dot kim at example dot com") becomes the exact
//! address on screen. Nothing is added that wasn't said, and near-but-different names ("Brianna") don't
//! match. Only the few on-screen terms that are close to something in the dictation go to the cleanup AI.

use crate::learn::{COMMON, NAME_WORDS};
use crate::pyre;
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{mpsc, Arc, LazyLock};
use std::time::Duration;

pub static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| pyre::re(r"[A-Za-z0-9][A-Za-z0-9._%+-]*@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}"));
static WORD: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[A-Za-z][A-Za-z'’-]*[A-Za-z]"));
static INNER_CAP: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[a-z][A-Z]"));
static ALNUM: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[a-z0-9]+"));
static NON_SPACE: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"\S+"));
static DOMAIN_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| pyre::re(r"^(?:[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}[,.!?;:]*)$"));
static TRAIL: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[,.!?;:]+$"));
static WEB: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"\S+\.[A-Za-z]{2,}\S*"));

/// Kept per dictation, in memory only.
pub const MAX_TERMS: usize = 400;
/// Sent to the AI, and only those close to something said.
pub const MAX_HINTS: usize = 12;

/// Names and email addresses from the window being dictated into.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenTerms {
    #[serde(default)]
    pub emails: Vec<String>,
    #[serde(default)]
    pub words: Vec<String>,
}

fn is_term(w: &str) -> bool {
    if w.chars().count() < 3 || COMMON.contains(w.to_lowercase().as_str()) {
        return false;
    }
    pyre::first_is_upper(w) || pyre::search(&INNER_CAP, w) // a name or brand ("Bryan", "iPhone")
}

/// What's worth spelling like the screen: email addresses and names/brands in a window's text.
pub fn extract_terms(text: &str) -> ScreenTerms {
    let (mut emails, mut words) = (Vec::new(), Vec::new());
    let mut seen: HashSet<String> = HashSet::new();
    for m in pyre::findall(&EMAIL, text) {
        if seen.insert(m.to_lowercase()) {
            emails.push(m.to_string());
        }
    }
    let no_mail = pyre::sub_str(&EMAIL, text, " ");
    for w in pyre::findall(&WORD, &no_mail) {
        let mut w = w.replace('’', "'");
        if w.ends_with("'s") {
            w.truncate(w.len() - 2);
        }
        if is_term(&w) && !seen.contains(&w) {
            seen.insert(w.clone());
            words.push(w);
        }
        if words.len() >= MAX_TERMS {
            break;
        }
    }
    emails.truncate(50);
    ScreenTerms { emails, words }
}

// ---- same name, different spelling ----

/// Spellings of one name that sound the same map to one key: y/i ("Bryan"/"Brian"), c/k/ck ("Eric"/"Erik",
/// "Marc"/"Mark"), ph/f, a silent h ("Jon"/"John", "Sara"/"Sarah"), -ie/-ey endings, doubled letters ("Mat"/"Matt",
/// "More"/"Moore"), Mac/Mc. Different vowels stay different, so "Tom"/"Tim", "Dan"/"Dean" and "Ann"/"Anna" never meet.
pub fn spelling_key(w: &str) -> String {
    let mut w = w.to_lowercase();
    if w.starts_with("mac") && w.chars().count() > 5 {
        w = format!("mc{}", &w[3..]); // "Mackenzie"/"McKenzie"
    }
    let w = w.replace("ph", "f").replace("ck", "k").replace('c', "k").replace('y', "i");
    // (?<=[^kstpgw])h -> "": an h after anything but k, s, t, p, g, w is silent
    let chars: Vec<char> = w.chars().collect();
    let mut s: String = chars
        .iter()
        .enumerate()
        .filter(|(i, c)| !(**c == 'h' && *i > 0 && !"kstpgw".contains(chars[i - 1])))
        .map(|(_, c)| *c)
        .collect();
    // (?:ie|ei)$ -> "i"
    if s.ends_with("ie") || s.ends_with("ei") {
        s.truncate(s.len() - 2);
        s.push('i');
    }
    // (.)\1+ -> \1 ('.' doesn't match a newline)
    let mut out = String::with_capacity(s.len());
    let mut prev: Option<char> = None;
    for c in s.chars() {
        if prev == Some(c) && c != '\n' {
            continue;
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

pub fn sounds_alike(said: &str, term: &str) -> bool {
    let (a, b) = (said.to_lowercase(), term.to_lowercase());
    a != b && a.chars().count() >= 3 && spelling_key(&a) == spelling_key(&b)
}

/// The on-screen spelling of a name the speech engine wrote `tok`, or None.
fn match_word(tok: &str, words: &[String], at_start: bool) -> Option<String> {
    if !pyre::first_is_upper(tok) {
        return None; // only names change: the speech engine capitalises those ("right" stays "right")
    }
    let low = tok.to_lowercase();
    if words.iter().any(|w| w.to_lowercase() == low) {
        return None; // already spelled like something on screen
    }
    if COMMON.contains(low.as_str()) || (at_start && NAME_WORDS.contains(low.as_str())) {
        return None; // an everyday word, or one that only has a capital because it starts the sentence
    }
    let hits: HashSet<&String> = words.iter().filter(|w| sounds_alike(tok, w)).collect();
    if hits.len() == 1 { hits.into_iter().next().cloned() } else { None } // two different spellings on screen: don't guess
}

// ---- spoken email addresses ----
const SEP_WORDS: &[&str] = &["dot", "period", "point", "underscore", "dash", "hyphen", "minus"];
/// letters said by name: "c dot moore" is often heard as "see.more"
fn letter(t: &str) -> Option<&'static str> {
    Some(match t {
        "ay" => "a",
        "bee" | "be" => "b",
        "see" | "sea" => "c",
        "dee" => "d",
        "gee" => "g",
        "jay" => "j",
        "kay" => "k",
        "el" => "l",
        "em" => "m",
        "en" => "n",
        "oh" => "o",
        "pee" => "p",
        "cue" | "queue" => "q",
        "are" => "r",
        "ess" | "es" => "s",
        "tee" | "tea" => "t",
        "vee" => "v",
        "ex" => "x",
        "why" => "y",
        "zee" | "zed" => "z",
        _ => return None,
    })
}

/// 'see.more' / 'c dot moore' -> 'cmore' / 'cmoore': letters and digits as they'd be typed.
fn spoken(s: &str) -> String {
    let low = s.to_lowercase();
    pyre::findall(&ALNUM, &low)
        .into_iter()
        .filter(|t| !SEP_WORDS.contains(t))
        .map(|t| letter(t).unwrap_or(t).to_string())
        .collect()
}

/// The one on-screen address that `local` at `domain` (as heard) is, letter for letter once spelling
/// variants are allowed ("brian.kim" for "bryan.kim", "see.more" for "c.moore"). Never a near miss:
/// "dan@example.com" doesn't become "dana@example.com".
fn email_match(local: &str, domain: &str, emails: &[String]) -> Option<String> {
    let (lo, d) = (spelling_key(&spoken(local)), spoken(domain));
    if lo.is_empty() || d.chars().count() < 4 {
        return None;
    }
    // the domain must be exactly the one said: a lookalike on screen ("example.comm" for "example.com") never wins
    let hits: HashSet<&String> = emails
        .iter()
        .filter(|e| {
            let (l, dm) = e.split_once('@').unwrap_or((e.as_str(), ""));
            spelling_key(&spoken(l)) == lo && spoken(dm) == d
        })
        .collect();
    if hits.len() == 1 { hits.into_iter().next().cloned() } else { None }
}

fn fix_emails(text: &str, emails: &[String], chosen: &mut Vec<String>) -> String {
    if emails.is_empty() {
        return text.to_string();
    }
    let mut text = pyre::sub(&EMAIL, text, |c| {
        let m = &c[0];
        let (l, d) = m.split_once('@').unwrap();
        let hit = email_match(l, d, emails);
        match hit {
            Some(h) => {
                if h != m {
                    chosen.push(h.clone());
                }
                h
            }
            None => m.to_string(),
        }
    });
    // spoken: "<up to 5 words> at <domain words> dot <tld>" or "<words> at example.com"
    let mut toks = pyre::finditer(&NON_SPACE, &text).into_iter().map(|(s, e, _)| (s, e)).collect::<Vec<_>>();
    let mut i = 0;
    while i < toks.len() {
        let tok = |k: usize, toks: &[(usize, usize)], text: &str| text[toks[k].0..toks[k].1].to_string();
        if i == 0 || tok(i, &toks, &text).to_lowercase().trim_matches([',', '.']) != "at" {
            i += 1;
            continue;
        }
        let (mut j, mut end) = (i + 1, None);
        if i + 1 < toks.len() && pyre::search(&DOMAIN_TOKEN, &tok(i + 1, &toks, &text)) {
            end = Some(i + 1);
            j = toks.len();
        }
        while j + 1 < toks.len() && j <= i + 8 {
            if tok(j, &toks, &text).to_lowercase() == "dot" {
                end = Some(j + 1);
                j += 2;
                continue;
            }
            if end.is_some() {
                break;
            }
            j += 1;
        }
        let Some(end) = end else {
            i += 1;
            continue;
        };
        let domain = (i + 1..=end).map(|k| tok(k, &toks, &text)).collect::<Vec<_>>().join(" ");
        let mut hits: Vec<(String, usize)> = Vec::new(); // address -> the longest stretch of words before "at" that spells it
        for k in i.saturating_sub(5)..i {
            let local = (k..i).map(|x| tok(x, &toks, &text)).collect::<Vec<_>>().join(" ");
            if let Some(h) = email_match(&local, &domain, emails) {
                if !hits.iter().any(|(a, _)| *a == h) {
                    hits.push((h, k));
                }
            }
        }
        // two addresses fit ("Bryan Kim at acme..." with kim@ and bryan.kim@ on screen): don't guess
        if hits.len() == 1 {
            let (hit, k_hit) = hits.pop().unwrap();
            let last = tok(end, &toks, &text);
            let trail = pyre::finditer(&TRAIL, &last).first().map(|(s, e, _)| e - s).unwrap_or(0);
            let (start, stop) = (toks[k_hit].0, toks[end].1 - trail);
            text = format!("{}{}{}", &text[..start], hit, &text[stop..]);
            chosen.push(hit);
            toks = pyre::finditer(&NON_SPACE, &text).into_iter().map(|(s, e, _)| (s, e)).collect();
            i = 0;
            continue;
        }
        i += 1;
    }
    text
}

/// `re.search(r"[.!?:\n]\s*$", prefix)`: the word starts a sentence or a line.
fn starts_sentence(prefix: &str) -> bool {
    for c in prefix.chars().rev() {
        if c == '\n' || ".!?:".contains(c) {
            return true;
        }
        if !c.is_whitespace() {
            return false;
        }
    }
    false
}

/// (text respelled to match the screen, the on-screen spellings it used). Changes only names the speech
/// engine capitalised and addresses spoken out loud, and only to a spelling of the same thing.
pub fn screen_fix(text: &str, terms: Option<&ScreenTerms>) -> (String, Vec<String>) {
    let mut chosen = Vec::new();
    let Some(terms) = terms else { return (text.to_string(), chosen) };
    if text.is_empty() {
        return (text.to_string(), chosen);
    }
    let mut text = fix_emails(text, &terms.emails, &mut chosen);
    let words = &terms.words;
    if !words.is_empty() {
        let mut skip: Vec<(usize, usize)> = pyre::finditer(&EMAIL, &text).into_iter().map(|(s, e, _)| (s, e)).collect();
        skip.extend(pyre::finditer(&WEB, &text).into_iter().map(|(s, e, _)| (s, e))); // web addresses, domains
        let mut out = String::new();
        let mut last = 0;
        for (s, e, w) in pyre::finditer(&WORD, &text) {
            if skip.iter().any(|(a, b)| *a <= s && s < *b) {
                continue;
            }
            let at_start = s == 0 || starts_sentence(&text[..s]);
            if let Some(rep) = match_word(w, words, at_start) {
                out.push_str(&text[last..s]);
                out.push_str(&rep);
                last = e;
                chosen.push(rep);
            }
        }
        out.push_str(&text[last..]);
        text = out;
    }
    let mut seen = HashSet::new();
    let used: Vec<String> = chosen.into_iter().filter(|c| seen.insert(c.clone())).take(MAX_HINTS).collect();
    (text, used)
}

pub fn apply_screen(text: &str, terms: Option<&ScreenTerms>) -> String {
    screen_fix(text, terms).0
}

/// Reads the foreground window's text (yappr-win's UI Automation): `budget_s` -> text.
pub type WindowText = Arc<dyn Fn(f64) -> anyhow::Result<String> + Send + Sync>;

/// Reads the foreground window once per dictation, in the background.
pub struct ScreenReader {
    pub window_text: WindowText,
    pub budget_s: f64,
}

/// The terms being read (Python's `Future`).
pub struct PendingTerms(mpsc::Receiver<Option<ScreenTerms>>);

impl PendingTerms {
    /// The terms (None when screen context was unavailable), or Err on timeout.
    pub fn result(&self, timeout: Duration) -> Result<Option<ScreenTerms>, mpsc::RecvTimeoutError> {
        self.0.recv_timeout(timeout)
    }
}

impl ScreenReader {
    pub fn new(window_text: WindowText, budget_s: f64) -> Self {
        ScreenReader { window_text, budget_s }
    }

    pub fn start(&self) -> PendingTerms {
        let (tx, rx) = mpsc::channel();
        let f = self.window_text.clone();
        let budget = self.budget_s;
        let spawned = std::thread::Builder::new().name("screen-read".into()).spawn(move || {
            let r = match f(budget) {
                Ok(text) => Some(extract_terms(&text)),
                Err(e) => {
                    log::info!("screen context unavailable: {e}");
                    None
                }
            };
            let _ = tx.send(r);
        });
        if spawned.is_err() {
            let (tx, rx) = mpsc::channel();
            let _ = tx.send(None);
            return PendingTerms(rx);
        }
        PendingTerms(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: &str = "Inbox  Starred  Sent  Drafts
Bryan Kim <bryan.kim@example.com>  Re: Q3 deck
Hi Jerah, thanks for the iPhone notes. Caitlin and Brianna Lopez are on copy. McKenzie too.
Shawn Ortega <s.ortega@example.com>  Erik Lund  Reply  Forward  Forums  Battle plan";

    fn t() -> ScreenTerms {
        extract_terms(SCREEN)
    }

    fn terms(emails: &[&str], words: &[&str]) -> ScreenTerms {
        ScreenTerms { emails: emails.iter().map(|s| s.to_string()).collect(), words: words.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn uses_screen_spelling() {
        let tt = t();
        for (said, want) in [
            ("Reply to Brian and say thanks.", "Reply to Bryan and say thanks."),
            ("Thanks Brian Kim.", "Thanks Bryan Kim."),
            ("Send it to bryan dot kim at example dot com please.", "Send it to bryan.kim@example.com please."),
            ("His email is Brian Kim at example.com.", "His email is bryan.kim@example.com."),
            ("Email brian.kim@example.com today.", "Email bryan.kim@example.com today."),
            ("Loop in Eric.", "Loop in Erik."),
            ("Ask Mackenzie.", "Ask McKenzie."),
            ("Copy s dot ortega at example dot com.", "Copy s.ortega@example.com."),
            ("Copy ess.ortega at example.com and Bryan.", "Copy s.ortega@example.com and Bryan."), // a letter heard as a word
        ] {
            assert_eq!(apply_screen(said, Some(&tt)), want);
        }
    }

    #[test]
    fn never_forces_a_wrong_match() {
        let tt = t();
        let mut cases: Vec<(String, String, ScreenTerms)> = vec![
            ("Ask Brian about it.".into(), "Brianna on screen, Brian said: different names".into(), terms(&[], &["Brianna"])),
            ("Ask Brianna about it.".into(), "".into(), tt.clone()),
            ("That is right.".into(), "everyday words never change".into(), terms(&[], &["Wright"])),
            ("Ping Mark tomorrow.".into(), "nobody close on screen".into(), tt.clone()),
            ("Meet Kim at noon.".into(), "'at' without an address".into(), tt.clone()),
            ("Go to example.com and sign up.".into(), "a web address isn't an email".into(), tt.clone()),
            ("Email ana at example dot com.".into(), "an address that isn't on screen stays as said".into(), tt.clone()),
            ("Talk to Jon.".into(), "John and Jonn both fit: don't guess".into(), terms(&[], &["John", "Jonn"])),
            ("Loop in Sean.".into(), "Shawn is a different spelling family: leave it".into(), tt.clone()),
            ("Send it to dan@example.com.".into(), "near-miss address".into(), terms(&["dana@example.com"], &[])),
            ("Send it to dan at example dot com.".into(), "near-miss spoken address".into(), terms(&["dana@example.com"], &[])),
            ("Look at the docs at example dot com.".into(), "not the address on screen".into(), tt.clone()),
            ("Send the contract to bob at example dot com.".into(), "lookalike domain on screen".into(), terms(&["bob@example.comm"], &[])),
            ("Send the contract to bob@example.com.".into(), "lookalike domain on screen".into(), terms(&["bob@example.comm"], &[])),
            ("Send the contract to bob@example.com.".into(), "lookalike domain on screen".into(), terms(&["bob@example.community"], &[])),
            ("Send the contract to bob@example.com.".into(), "lookalike domain on screen".into(), terms(&["bob@example.company"], &[])),
            ("Send to Brian at work.".into(), "'at' without a domain".into(), ScreenTerms { emails: tt.emails.clone(), words: vec![] }),
            ("The bottle is in the forms folder.".into(), "everyday words, even near on-screen ones".into(), tt.clone()),
        ];
        for (a, b, b2) in [
            ("Tom", "plan", "Tim"), ("Jan", "plan", "Jen"), ("Dan", "plan", "Dean"), ("Ann", "plan", "Anna"),
            ("Sam", "plan", "Sami"), ("Joe", "plan", "Joey"), ("Carl", "plan", "Carol"), ("Lena", "plan", "Lane"),
            ("Matt", "plan", "Mitt"), ("Emma", "plan", "Emmy"), ("Marco", "plan", "Marc"), ("Gerry", "plan", "Gary"),
            ("Mark", "plan", "Marcus"),
        ] {
            cases.push((format!("Ask {a} about the {b}."), format!("{a} is not {b2}"), terms(&[], &[b2])));
        }
        cases.extend([
            ("Tim and Tom.".to_string(), "two different people".to_string(), terms(&[], &["Tim"])),
            ("Mark the date.".into(), "a verb that is also a name".into(), terms(&[], &["Marc"])),
            ("Ray of light.".into(), "a word that is also a name".into(), terms(&[], &["Rai"])),
            ("Send to Bryan Kim at example dot com.".into(), "two addresses fit".into(), terms(&["kim@example.com", "bryan.kim@example.com"], &[])),
            ("We need a new model.".into(), "lowercase words never change".into(), terms(&[], &["Modal", "Leader", "Becker"])),
        ]);
        for (said, why, tm) in cases {
            assert_eq!(apply_screen(&said, Some(&tm)), said, "{why}");
        }
    }

    #[test]
    fn terms_are_names_emails_and_brands_not_everyday_words() {
        let tt = t();
        assert!(tt.emails.contains(&"bryan.kim@example.com".to_string()) && tt.emails.contains(&"s.ortega@example.com".to_string()));
        for w in ["Bryan", "Kim", "iPhone", "Caitlin", "Shawn"] {
            assert!(tt.words.contains(&w.to_string()), "{w}");
        }
        for w in ["Hi", "Re", "thanks", "and"] {
            assert!(!tt.words.contains(&w.to_string()), "{w}");
        }
    }

    #[test]
    fn only_the_spellings_used_go_to_the_ai() {
        let tt = t();
        assert_eq!(screen_fix("Reply to Brian and say thanks.", Some(&tt)).1, vec!["Bryan"]);
        assert_eq!(screen_fix("Ping Mark tomorrow about the budget.", Some(&tt)).1, Vec::<String>::new());
        assert_eq!(screen_fix("Send to Brian at work.", Some(&tt)).1, vec!["Bryan"]); // no address said: no address sent
        assert_eq!(screen_fix("send it to bryan dot kim at example dot com", Some(&tt)).1, vec!["bryan.kim@example.com"]);
        // Mark and Marc both on screen: nothing changes locally, and nothing is sent to invite the AI to
        assert_eq!(
            screen_fix("I'll meet Mark in Berlin.", Some(&terms(&[], &["Marc", "Mark"]))),
            ("I'll meet Mark in Berlin.".to_string(), vec![])
        );
        assert_eq!(screen_fix("I'll meet Mark in Berlin.", Some(&terms(&[], &["Marc", "Marco"]))).1, vec!["Marc"]);
    }

    #[test]
    fn spelling_keys() {
        assert_eq!(spelling_key("Bryan"), spelling_key("Brian"));
        assert_eq!(spelling_key("Mackenzie"), spelling_key("McKenzie"));
        assert_ne!(spelling_key("Tom"), spelling_key("Tim"));
        assert_eq!(spoken("see.more"), "cmore");
    }

    #[test]
    fn reader_runs_in_background_and_survives_errors() {
        let ok = ScreenReader::new(Arc::new(|_| Ok(SCREEN.to_string())), 1.5);
        assert_eq!(ok.start().result(Duration::from_secs(5)).unwrap(), Some(t()));
        let bad = ScreenReader::new(Arc::new(|_| anyhow::bail!("no window")), 1.5);
        assert_eq!(bad.start().result(Duration::from_secs(5)).unwrap(), None);
    }

    #[test]
    fn a_slow_screen_is_given_up_on_in_time() {
        let slow = ScreenReader::new(Arc::new(|_| { std::thread::sleep(Duration::from_secs(2)); Ok(String::new()) }), 1.5);
        let terms = slow.start();
        let t0 = std::time::Instant::now();
        assert!(terms.result(Duration::from_millis(250)).is_err());
        assert!((200..1000).contains(&t0.elapsed().as_millis()), "{:?}", t0.elapsed());
    }
}
