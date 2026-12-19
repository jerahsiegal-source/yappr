use crate::{
    learn::{common, name_word},
    patterns::*,
};
use std::collections::{HashMap, HashSet};
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Terms {
    pub emails: Vec<String>,
    pub words: Vec<String>,
}
pub fn extract_terms(text: &str) -> Terms {
    let mut t = Terms::default();
    let mut seen = HashSet::new();
    let email = re!(EMAIL);
    for m in email.find_iter(text) {
        if seen.insert(m.as_str().to_lowercase()) {
            t.emails.push(m.as_str().into())
        }
    }
    t.emails.truncate(50);
    for m in re!(NAME).find_iter(&email.replace_all(text, " ")) {
        let w = m.as_str().replace('’', "'");
        let w = w.strip_suffix("'s").unwrap_or(&w);
        if w.len() >= 3
            && !common(&w.to_lowercase())
            && (w.starts_with(char::is_uppercase) || re!("[a-z][A-Z]").is_match(w))
            && seen.insert(w.to_owned())
        {
            t.words.push(w.into())
        }
        if t.words.len() == 400 {
            break;
        }
    }
    t
}
pub fn spelling_key(w: &str) -> String {
    let mut w = w.to_lowercase();
    if w.starts_with("mac") && w.len() > 5 {
        w.remove(1);
    }
    let w = w
        .replace("ph", "f")
        .replace("ck", "k")
        .replace('c', "k")
        .replace('y', "i");
    let mut prev = None;
    let w: String = w
        .chars()
        .filter(|&c| {
            let keep = c != 'h' || prev.is_none_or(|p| "kstpgw".contains(p));
            prev = Some(c);
            keep
        })
        .collect();
    let mut v: Vec<_> = re!("(?:ie|ei)$").replace(&w, "i").chars().collect();
    v.dedup();
    v.into_iter().collect()
}
pub fn sounds_alike(a: &str, b: &str) -> bool {
    !a.eq_ignore_ascii_case(b) && a.chars().count() >= 3 && spelling_key(a) == spelling_key(b)
}
fn spoken(s: &str) -> String {
    re!("[a-z0-9]+")
        .find_iter(&s.to_lowercase())
        .map(|m| m.as_str())
        .filter(|t| {
            !matches!(
                *t,
                "dot" | "period" | "point" | "underscore" | "dash" | "hyphen" | "minus"
            )
        })
        .map(letter)
        .collect()
}
fn unique<'a>(it: impl Iterator<Item = &'a String>) -> Option<&'a String> {
    let mut set = it.collect::<HashSet<_>>();
    if set.len() == 1 {
        set.drain().next()
    } else {
        None
    }
}
fn email_match<'a>(local: &str, domain: &str, emails: &'a [String]) -> Option<&'a String> {
    let (l, d) = (spelling_key(&spoken(local)), spoken(domain));
    if l.is_empty() || d.len() < 4 {
        return None;
    }
    unique(emails.iter().filter(|e| {
        e.split_once('@')
            .is_some_and(|(a, b)| spelling_key(&spoken(a)) == l && spoken(b) == d)
    }))
}
fn fix_emails(text: &str, emails: &[String], chosen: &mut Vec<String>) -> String {
    if emails.is_empty() {
        return text.into();
    }
    let mut text = re!(EMAIL)
        .replace_all(text, |c: &regex::Captures| {
            let (l, d) = c[0].split_once('@').unwrap();
            if let Some(h) = email_match(l, d, emails).filter(|h| **h != c[0]) {
                chosen.push(h.clone());
                h.clone()
            } else {
                c[0].to_string()
            }
        })
        .into_owned();
    'again: loop {
        let t: Vec<_> = re!(r"\S+").find_iter(&text).collect();
        for i in 1..t.len().saturating_sub(1) {
            if !t[i]
                .as_str()
                .trim_matches([',', '.'])
                .eq_ignore_ascii_case("at")
            {
                continue;
            }
            let mut end = None;
            let mut j = i + 1;
            if re!(r"^[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}[,.!?;:]*$")
                .is_match(t[j].as_str())
            {
                end = Some(j)
            } else {
                while j + 1 < t.len() && j <= i + 8 {
                    if t[j].as_str().eq_ignore_ascii_case("dot") {
                        end = Some(j + 1);
                        j += 2
                    } else if end.is_some() {
                        break;
                    } else {
                        j += 1
                    }
                }
            }
            let Some(e) = end else { continue };
            let d = &text[t[i + 1].start()..t[e].end()];
            let mut hits = HashMap::new();
            for k in i.saturating_sub(5)..i {
                if let Some(h) = email_match(&text[t[k].start()..t[i - 1].end()], d, emails) {
                    hits.entry(h).or_insert(k);
                }
            }
            if hits.len() == 1 {
                let (h, k) = hits.into_iter().next().unwrap();
                let stop = t[e].start()
                    + t[e]
                        .as_str()
                        .trim_end_matches([',', '.', '!', '?', ';', ':'])
                        .len();
                text.replace_range(t[k].start()..stop, h);
                chosen.push(h.clone());
                continue 'again;
            }
        }
        break;
    }
    text
}
pub fn screen_fix(text: &str, terms: Option<&Terms>) -> (String, Vec<String>) {
    let mut chosen = vec![];
    let Some(t) = terms else {
        return (text.into(), chosen);
    };
    let text = fix_emails(text, &t.emails, &mut chosen);
    let skip: Vec<_> = re!(EMAIL)
        .find_iter(&text)
        .chain(re!(r"\S+\.[A-Za-z]{2,}\S*").find_iter(&text))
        .map(|m| m.range())
        .collect();
    let mut out = String::new();
    let mut last = 0;
    for m in re!(NAME).find_iter(&text) {
        let w = m.as_str();
        let low = w.to_lowercase();
        if !w.starts_with(char::is_uppercase)
            || skip.iter().any(|r| r.contains(&m.start()))
            || common(&low)
            || t.words.iter().any(|s| s.eq_ignore_ascii_case(w))
            || name_word(&low)
                && (m.start() == 0 || re!(r"[.!?:\n]\s*$").is_match(&text[..m.start()]))
        {
            continue;
        }
        if let Some(h) = unique(t.words.iter().filter(|s| sounds_alike(w, s))) {
            out.push_str(&text[last..m.start()]);
            out.push_str(h);
            last = m.end();
            chosen.push(h.clone())
        }
    }
    out.push_str(&text[last..]);
    let mut seen = HashSet::new();
    chosen.retain(|s| seen.insert(s.clone()));
    chosen.truncate(12);
    (out, chosen)
}
pub fn apply_screen(text: &str, terms: Option<&Terms>) -> String {
    screen_fix(text, terms).0
}
