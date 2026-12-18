//! Small helpers that give Rust regexes and strings Python's `re` / `str` semantics.
//!
//! Python's `\w` is `str.isalnum() or "_"`, which is exactly `[\p{L}\p{N}_]` (checked over all of
//! Unicode 15); Python's `\s` is `str.isspace()`, which is Unicode White_Space plus U+001C..U+001F.
//! Rust's regex classes differ slightly (marks, Pc, the info separators), so patterns are rewritten.

use fancy_regex::{Captures, Regex};

const W: &str = r"\p{L}\p{N}_";
const S: &str = r"\s\x1c-\x1f";

/// Rewrites `\w \W \s \S` (inside and outside classes) to Python's meaning.
pub fn translate(pat: &str) -> String {
    let mut out = String::with_capacity(pat.len() + 16);
    let mut in_class = false;
    let mut it = pat.chars().peekable();
    let mut class_start = false;
    while let Some(c) = it.next() {
        if c == '\\' {
            let n = it.next().expect("dangling backslash");
            match (n, in_class) {
                ('w', false) => out.push_str(&format!("[{W}]")),
                ('W', false) => out.push_str(&format!("[^{W}]")),
                ('s', false) => out.push_str(&format!("[{S}]")),
                ('S', false) => out.push_str(&format!("[^{S}]")),
                ('w', true) => out.push_str(W),
                ('s', true) => out.push_str(S),
                ('W', true) | ('S', true) => panic!("negated class escape inside a class: {pat}"),
                _ => {
                    out.push('\\');
                    out.push(n);
                }
            }
            class_start = false;
            continue;
        }
        if in_class {
            if c == ']' && !class_start {
                in_class = false;
            }
            class_start = class_start && c == '^';
            out.push(c);
            continue;
        }
        if c == '[' {
            in_class = true;
            class_start = true;
        }
        out.push(c);
    }
    out
}

pub fn rx(pat: &str) -> Regex {
    fancy_regex::RegexBuilder::new(&translate(pat))
        .backtrack_limit(50_000_000)
        .build()
        .unwrap_or_else(|e| panic!("bad regex {pat}: {e}"))
}

/// `re.fullmatch` equivalent: the pattern anchored on both ends.
pub fn rx_full(pat: &str) -> Regex {
    rx(&format!(r"\A(?:{pat})\z"))
}

pub fn is_match(r: &Regex, s: &str) -> bool {
    r.is_match(s).unwrap_or(false)
}

/// `re.sub` with a function replacement.
pub fn sub_fn(r: &Regex, s: &str, mut f: impl FnMut(&Captures) -> String) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for caps in r.captures_iter(s) {
        let caps = match caps {
            Ok(c) => c,
            Err(e) => {
                log::warn!("regex backtrack limit: {e}");
                break;
            }
        };
        let m = caps.get(0).unwrap();
        out.push_str(&s[last..m.start()]);
        out.push_str(&f(&caps));
        last = m.end();
    }
    out.push_str(&s[last..]);
    out
}

/// `re.sub` with a literal replacement.
pub fn sub(r: &Regex, s: &str, rep: &str) -> String {
    sub_fn(r, s, |_| rep.to_string())
}

/// `re.sub(pattern, r"\N", s)`: replace each match with one of its groups.
pub fn sub_group(r: &Regex, s: &str, g: usize) -> String {
    sub_fn(r, s, |c| c.get(g).map(|m| m.as_str().to_string()).unwrap_or_default())
}

/// `re.split` for patterns without capturing groups.
pub fn split<'a>(r: &Regex, s: &'a str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut last = 0;
    for m in r.find_iter(s) {
        let Ok(m) = m else { break };
        out.push(&s[last..m.start()]);
        last = m.end();
    }
    out.push(&s[last..]);
    out
}

/// Python's `\w` for one character: `[\p{L}\p{N}_]`.
pub fn is_word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    static W: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| regex::Regex::new(r"^[\p{L}\p{N}]$").unwrap());
    let mut buf = [0u8; 4];
    W.is_match(c.encode_utf8(&mut buf))
}

pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `str.strip()`
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `str.split()` (no argument)
pub fn split_ws(s: &str) -> Vec<&str> {
    s.split(is_space).filter(|x| !x.is_empty()).collect()
}

/// `str.isdigit()` for one character: Unicode Nd plus the 128 digit-valued `No` characters.
pub fn is_digit(c: char) -> bool {
    if c.is_ascii_digit() {
        return true;
    }
    if c.is_ascii() {
        return false;
    }
    const EXTRA: &[(u32, u32)] = &[
        (0xB2, 0xB3), (0xB9, 0xB9), (0x1369, 0x1371), (0x19DA, 0x19DA), (0x2070, 0x2070),
        (0x2074, 0x2079), (0x2080, 0x2089), (0x2460, 0x2468), (0x2474, 0x247C), (0x2488, 0x2490),
        (0x24EA, 0x24EA), (0x24F5, 0x24FD), (0x24FF, 0x24FF), (0x2776, 0x277E), (0x2780, 0x2788),
        (0x278A, 0x2792), (0x10A40, 0x10A43), (0x10E60, 0x10E68), (0x11052, 0x1105A), (0x1F100, 0x1F10A),
    ];
    let u = c as u32;
    if EXTRA.iter().any(|&(a, b)| a <= u && u <= b) {
        return true;
    }
    static ND: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| regex::Regex::new(r"^\p{Nd}$").unwrap());
    let mut buf = [0u8; 4];
    ND.is_match(c.encode_utf8(&mut buf))
}

/// Number of code points (Python `len`).
pub fn clen(s: &str) -> usize {
    s.chars().count()
}

/// Python slicing `s[a:b]` by code points (a, b already clamped to 0..=len).
pub fn cslice(s: &str, a: usize, b: usize) -> &str {
    let mut it = s.char_indices().map(|(i, _)| i).chain(std::iter::once(s.len()));
    let start = it.by_ref().nth(a).unwrap_or(s.len());
    if b <= a {
        return &s[start..start];
    }
    let end = it.nth(b - a - 1).unwrap_or(s.len());
    &s[start..end]
}

/// Python `str.rfind(sub)` on a char vector, as a code-point index or -1.
pub fn rfind(hay: &[char], needle: &str) -> isize {
    let n: Vec<char> = needle.chars().collect();
    if n.len() > hay.len() {
        return -1;
    }
    for i in (0..=hay.len() - n.len()).rev() {
        if hay[i..i + n.len()] == n[..] {
            return i as isize;
        }
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translate_classes() {
        assert_eq!(translate(r"\w+"), r"[\p{L}\p{N}_]+");
        assert_eq!(translate(r"[^\s<>]"), r"[^\s\x1c-\x1f<>]");
        assert_eq!(translate(r"[]\w]"), r"[]\p{L}\p{N}_]");
    }

    #[test]
    fn slicing() {
        assert_eq!(cslice("héllo", 1, 3), "él");
        assert_eq!(cslice("héllo", 3, 99), "lo");
        assert_eq!(rfind(&"a. b. c".chars().collect::<Vec<_>>(), ". "), 4);
        assert!(is_digit('²') && is_digit('٣') && !is_digit('½'));
    }
}

