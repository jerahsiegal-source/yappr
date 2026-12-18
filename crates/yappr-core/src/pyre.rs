//! Python `re` compatibility on top of `fancy_regex`.
//!
//! Python's `\w` (str patterns) is "a letter or number in Unicode, or _" (`str.isalnum()` or `_`).
//! Rust's `\w` also counts combining marks and leaves out some numbers, so patterns are written with
//! Python's spelling and `\w` / `\W` are rewritten to `[\p{L}\p{N}_]` / `[^\p{L}\p{N}_]` here. Backreferences
//! under `(?i)` compare case-insensitively, as in Python (fancy_regex 0.16+).

use fancy_regex::{Captures, Regex};

/// Rewrite `\w`/`\W` to Python's meaning. Inside a character class `\w` becomes `\p{L}\p{N}_`
/// (a `\W` inside a class has no such spelling and is not used by the ported patterns).
pub fn py_pattern(p: &str) -> String {
    let mut out = String::with_capacity(p.len() + 16);
    let mut in_class = false;
    let mut chars = p.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let n = chars.next().expect("dangling backslash");
                match (n, in_class) {
                    ('w', false) => out.push_str(r"[\p{L}\p{N}_]"),
                    ('W', false) => out.push_str(r"[^\p{L}\p{N}_]"),
                    ('w', true) => out.push_str(r"\p{L}\p{N}_"),
                    ('W', true) => panic!("\\W inside a character class is not supported: {p}"),
                    _ => {
                        out.push('\\');
                        out.push(n);
                    }
                }
            }
            '[' if !in_class => {
                in_class = true;
                out.push('[');
                // a ']' right after '[' or '[^' is a literal
                if chars.peek() == Some(&'^') {
                    out.push(chars.next().unwrap());
                }
                if chars.peek() == Some(&']') {
                    chars.next();
                    out.push_str(r"\]");
                }
            }
            ']' if in_class => {
                in_class = false;
                out.push(']');
            }
            c => out.push(c),
        }
    }
    out
}

/// Compile a Python-syntax pattern (see module docs). Panics on a bad pattern (all are constants).
pub fn re(p: &str) -> Regex {
    Regex::new(&py_pattern(p)).unwrap_or_else(|e| panic!("bad pattern {p}: {e}"))
}

/// `re(p)` through a process-wide cache (Python's `re` caches compiled patterns too): dictionary
/// words are matched on every dictation, and compiling Unicode classes is not free.
pub fn cached(p: &str) -> std::sync::Arc<Regex> {
    use parking_lot::Mutex;
    use std::collections::HashMap;
    use std::sync::{Arc, LazyLock};
    static CACHE: LazyLock<Mutex<HashMap<String, Arc<Regex>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Some(r) = CACHE.lock().get(p) {
        return r.clone();
    }
    let r = Arc::new(re(p));
    let mut c = CACHE.lock();
    if c.len() >= 2048 {
        c.clear();
    }
    c.insert(p.to_string(), r.clone());
    r
}

/// `re.escape(s)` for use inside a pattern.
pub fn escape(s: &str) -> String {
    fancy_regex::escape(s).into_owned()
}

/// `re.sub(pattern, fn, text)`. A regex runtime error (backtracking limit) leaves the text unchanged.
pub fn sub(re: &Regex, text: &str, mut f: impl FnMut(&Captures) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for caps in re.captures_iter(text) {
        let Ok(caps) = caps else { return text.to_string() };
        let m = caps.get(0).unwrap();
        out.push_str(&text[last..m.start()]);
        out.push_str(&f(&caps));
        last = m.end();
    }
    out.push_str(&text[last..]);
    out
}

/// `re.sub(pattern, literal, text)` with a replacement that has no group references.
pub fn sub_str(re: &Regex, text: &str, rep: &str) -> String {
    sub(re, text, |_| rep.to_string())
}

/// `re.search(...) is not None`
pub fn search(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

/// Match spans (byte offsets) and texts, like `re.finditer`.
pub fn finditer<'t>(re: &Regex, text: &'t str) -> Vec<(usize, usize, &'t str)> {
    re.find_iter(text).filter_map(Result::ok).map(|m| (m.start(), m.end(), m.as_str())).collect()
}

/// `re.findall` for a pattern without groups.
pub fn findall<'t>(re: &Regex, text: &'t str) -> Vec<&'t str> {
    finditer(re, text).into_iter().map(|(_, _, s)| s).collect()
}

/// `re.split(pattern, text)` for a pattern without groups.
pub fn split<'t>(re: &Regex, text: &'t str) -> Vec<&'t str> {
    let mut out = Vec::new();
    let mut last = 0;
    for (s, e, _) in finditer(re, text) {
        out.push(&text[last..s]);
        last = e;
    }
    out.push(&text[last..]);
    out
}

/// `str.split()` (no argument).
pub fn words(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

/// `s[:1].isupper()`
pub fn first_is_upper(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_uppercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_word_class_and_casei_backrefs() {
        assert_eq!(py_pattern(r"[\w'’.@+-]*\w"), r"[\p{L}\p{N}_'’.@+-]*[\p{L}\p{N}_]");
        let r = re(r"(?i)\b(\w+)(?:,?\s+\1\b)+");
        assert_eq!(sub(&r, "The the cat", |c| c[1].to_string()), "The cat");
        // combining marks are not word characters in Python
        assert_eq!(findall(&re(r"\w+"), "cafe\u{301}"), vec!["cafe"]);
        assert_eq!(split(&re(r"(?<=[.!?])\s+"), "A. B c! D"), vec!["A.", "B c!", "D"]);
        assert!(search(&re(&format!("(?i)(?<!\\w){}(?!\\w)", escape("a.b-c#"))), "x A.B-C# y"));
    }
}
