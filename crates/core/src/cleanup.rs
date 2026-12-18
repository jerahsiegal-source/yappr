use crate::{
    patterns::*,
    screen::{apply_screen, screen_fix, Terms},
    Entry, Settings,
};
use std::collections::HashSet;
macro_rules! fancy {
    ($p:expr) => {{
        static R: std::sync::LazyLock<fancy_regex::Regex> =
            std::sync::LazyLock::new(|| fancy_regex::Regex::new($p).unwrap());
        &*R
    }};
}
pub const SYSTEM_PROMPT: &str = include_str!("prompt.txt");
pub fn apply_dictionary(text: &str, entries: &[Entry]) -> String {
    let mut t = text.to_string();
    for e in entries {
        let mut aliases = e.sounds_like.iter().collect::<Vec<_>>();
        aliases.sort_by_key(|x| std::cmp::Reverse(x.chars().count()));
        for a in aliases.into_iter().chain([&e.word]) {
            if a.is_empty() {
                continue;
            }
            if let Ok(r) =
                fancy_regex::Regex::new(&format!(r"(?i)(?<!\w){}(?!\w)", regex::escape(a)))
            {
                t = r
                    .replace_all(&t, |_: &fancy_regex::Captures| e.word.clone())
                    .into_owned()
            }
        }
    }
    t
}
pub fn tidy(s: &str) -> String {
    let t = re!(r"\s+([,.!?;:])").replace_all(s, "$1");
    let t = re!(r"([,;:])(?:\s*[,;:])+").replace_all(&t, "$1");
    let t = re!(r"^[\s,.;:]+").replace(&t, "");
    let t = re!(r"[ \t]{2,}").replace_all(&t, " ");
    let t = re!(r",([.!?])").replace_all(t.trim(), "$1");
    re!(r"(^|[.!?]\s+)([a-z])")
        .replace_all(&t, |c: &regex::Captures| c[0].to_uppercase())
        .into_owned()
}
pub fn rule_clean(s: &str, entries: &[Entry]) -> String {
    let t = fancy!(FILLER).replace_all(s, "");
    let t = fancy!(REPEAT).replace_all(&t, |c: &fancy_regex::Captures| {
        let w = c[1].to_lowercase();
        if NO_DEDUP.split_whitespace().any(|x| x == w) {
            c[0].to_owned()
        } else {
            c[1].to_owned()
        }
    });
    tidy(&apply_dictionary(&t, entries))
}
pub fn needs_llm(s: &str) -> bool {
    let s = s.trim();
    s.split_whitespace().count() > 16
        || !s.ends_with(['.', '?', '!'])
        || fancy!(NEEDS_LLM).is_match(s).unwrap_or(true)
}
pub fn system_prompt(entries: &[Entry], screen: &[String]) -> Vec<String> {
    let terms = entries
        .iter()
        .map(|e| e.word.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let mut extra = vec![];
    if !terms.is_empty() {
        extra.push(format!(
            "Use these exact spellings when the words occur: {terms}"
        ))
    }
    if !screen.is_empty() {
        extra.push(format!("Spelled this way on the speaker's screen: {}. If the speaker said one of these (the transcript may spell it differently, or spell out an email address), write it exactly as shown. Never add one they didn't say.",screen.join(", ")))
    }
    vec![SYSTEM_PROMPT.into(), extra.join("\n")]
}
pub fn user_message(text: &str) -> String {
    format!("<transcript>{text}</transcript>")
}
pub fn counted_out(s: &str) -> bool {
    re!(ENUM)
        .captures_iter(s)
        .map(|c| c[1].to_lowercase())
        .collect::<HashSet<_>>()
        .len()
        >= 2
}
fn content(s: &str) -> Vec<String> {
    re!(WORD)
        .find_iter(&s.to_lowercase().replace('’', "'"))
        .map(|m| m.as_str())
        .filter(|w| w.chars().count() > 2 && !STOP.split_whitespace().any(|s| s == *w))
        .map(String::from)
        .collect()
}
pub fn looks_like_cleanup(src: &str, out: &str) -> bool {
    let (a, b) = (
        src.split_whitespace().count() as f64,
        out.split_whitespace().count() as f64,
    );
    if a == 0. || b == 0. {
        return false;
    }
    let sw = content(src).into_iter().collect::<HashSet<_>>();
    let ow = content(out);
    let novel = ow.iter().filter(|w| !sw.contains(*w)).count() as f64 / ow.len().max(1) as f64;
    if ow.len() >= 8 && novel > 0.35 || ow.len() >= 4 && novel > 0.5 {
        return false;
    }
    let floor = if novel > 0.05 {
        0.45
    } else if re!(CORRECTION).is_match(src) {
        0.15
    } else {
        0.3
    };
    if if a < 8. {
        b > a + 6.
    } else {
        b < floor * a || b > 1.35 * a + 5.
    } {
        return false;
    }
    if let Some(m) = re!(OPENER).find(out) {
        if !src.to_lowercase().replace('’', "'").contains(
            &m.as_str()
                .trim_matches([' ', '\t', '\n', '"', '\'', '*'])
                .to_lowercase(),
        ) {
            return false;
        }
    }
    if re!(LIST_LINE).find_iter(out).take(2).count() >= 2 && !counted_out(src)
        || re!(MARKUP).is_match(out) && !re!(MARKUP).is_match(src)
    {
        return false;
    }
    let ow = ow.into_iter().collect::<HashSet<_>>();
    let mut start = 0;
    for end in re!(r"[.!?]\s+")
        .find_iter(src)
        .map(|m| m.end())
        .chain([src.len()])
    {
        let sentence = src[start..end].trim();
        if re!(REQUEST).is_match(sentence) {
            let w = content(sentence);
            if w.len() >= 2
                && w.iter().filter(|x| ow.contains(*x)).count() * 2 < w.len()
                && !re!(CORRECTION).is_match(&src[start..])
            {
                return false;
            }
        }
        start = end
    }
    true
}
pub fn strip_wrappers(s: &str) -> String {
    let s = re!(r"^```\w*\n?|\n?```$").replace_all(s.trim(), "");
    let s = re!(r"^</?(?:dictation|transcript)>|</?(?:dictation|transcript)>$")
        .replace_all(s.trim(), "");
    let s = s.trim();
    if s.len() > 2 && s.starts_with('"') && s.ends_with('"') && s.matches('"').count() == 2 {
        s[1..s.len() - 1].into()
    } else {
        s.into()
    }
}
pub trait Dictation {
    fn available(&self) -> bool;
    fn rewrite(
        &self,
        system: &[String],
        user: &str,
        timeout: f64,
        max_tokens: usize,
    ) -> anyhow::Result<String>;
}
pub struct Cleaner<'a> {
    pub settings: &'a Settings,
    pub entries: &'a [Entry],
    pub llm: Option<&'a dyn Dictation>,
}
impl Cleaner<'_> {
    pub fn clean(&self, raw: &str, screen: Option<&Terms>) -> (String, &'static str) {
        self.clean_logged(raw, screen, |_| {})
    }
    pub fn clean_logged(
        &self,
        raw: &str,
        screen: Option<&Terms>,
        warn: impl Fn(&str),
    ) -> (String, &'static str) {
        let (ruled, hints) = screen_fix(&rule_clean(raw, self.entries), screen);
        let n = ruled.split_whitespace().count();
        if ruled.is_empty() {
            return (ruled, "empty");
        }
        if let Some(llm) = self
            .llm
            .filter(|l| self.settings.use_llm_cleanup && l.available() && n >= 4 && needs_llm(raw))
        {
            match llm.rewrite(
                &system_prompt(self.entries, &hints),
                &user_message(&ruled),
                self.settings.llm_timeout_s,
                256.max(n * 5 / 2),
            ) {
                Ok(reply) => {
                    let out = strip_wrappers(&reply);
                    if looks_like_cleanup(&ruled, &out) {
                        return (
                            apply_screen(&apply_dictionary(&out, self.entries), screen),
                            "llm",
                        );
                    }
                    warn("LLM output rejected, using rules");
                }
                Err(e) => warn(if e.is::<std::io::Error>() {
                    "LLM cleanup failed (I/O error), using rules"
                } else if e.is::<serde_json::Error>() {
                    "LLM cleanup failed (JSON error), using rules"
                } else {
                    "LLM cleanup failed (provider error), using rules"
                }),
            }
        }
        (ruled, "rules")
    }
}
