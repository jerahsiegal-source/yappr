//! Python-compatible formatting helpers, so files and messages read exactly as the Python app wrote them:
//! `json.dumps` (default separators, `ensure_ascii`), `repr()` of JSON-like values, `float.__repr__`,
//! `round(x, n)` and `datetime.fromisoformat`.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use serde_json::Value;
use std::fmt::Write;

/// `repr(float)`: shortest round-trip digits; scientific below 1e-4 and from 1e16, like CPython.
pub fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into(); // json.dumps spelling (allow_nan)
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // Rust's LowerExp gives the shortest round-trip digits: "d.ddde[-]x"
    let e = format!("{:e}", f);
    let (mant, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let neg = mant.starts_with('-');
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let sign = if neg { "-" } else { "" };
    if !(-4..16).contains(&exp) {
        let (d0, rest) = digits.split_at(1);
        let m = if rest.is_empty() { d0.to_string() } else { format!("{d0}.{rest}") };
        let es = if exp < 0 { "-" } else { "+" };
        return format!("{sign}{m}e{es}{:02}", exp.abs());
    }
    let n = digits.len() as i32;
    if exp >= 0 {
        let int_len = exp + 1;
        if n <= int_len {
            format!("{sign}{}{}.0", digits, "0".repeat((int_len - n) as usize))
        } else {
            let (a, b) = digits.split_at(int_len as usize);
            format!("{sign}{a}.{b}")
        }
    } else {
        format!("{sign}0.{}{}", "0".repeat((-exp - 1) as usize), digits)
    }
}

/// `round(x, ndigits)` for floats (correctly rounded, ties to even on exact halves, like CPython).
pub fn py_round(x: f64, ndigits: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{:.*}", ndigits, x).parse().unwrap_or(x)
}

fn json_str(out: &mut String, s: &str, ensure_ascii: bool) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c if ensure_ascii && (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    let _ = write!(out, "\\u{:04x}", u);
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn num_str(n: &serde_json::Number) -> String {
    if n.is_f64() {
        float_repr(n.as_f64().unwrap())
    } else {
        n.to_string()
    }
}

fn dumps_into(out: &mut String, v: &Value, ensure_ascii: bool) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&num_str(n)),
        Value::String(s) => json_str(out, s, ensure_ascii),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dumps_into(out, x, ensure_ascii);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                json_str(out, k, ensure_ascii);
                out.push_str(": ");
                dumps_into(out, x, ensure_ascii);
            }
            out.push('}');
        }
    }
}

/// `json.dumps(v, ensure_ascii=ensure_ascii)` with the default `", "` / `": "` separators.
pub fn dumps(v: &Value, ensure_ascii: bool) -> String {
    let mut s = String::new();
    dumps_into(&mut s, v, ensure_ascii);
    s
}

/// `repr(str)` as CPython writes it (quote choice and escapes).
pub fn str_repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c if is_printable(c) => out.push(c),
            c if (c as u32) <= 0xff => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c if (c as u32) <= 0xffff => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => {
                let _ = write!(out, "\\U{:08x}", c as u32);
            }
        }
    }
    out.push(q);
    out
}

/// Approximation of `str.isprintable()` for one character: not a control, separator (other than
/// space) or unassigned/format character.
fn is_printable(c: char) -> bool {
    let u = c as u32;
    if c == ' ' {
        return true;
    }
    if c.is_control() || c.is_whitespace() {
        return false;
    }
    // format characters and line/paragraph separators commonly met in text
    !matches!(u, 0xad | 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x2064 | 0xfeff | 0xfff9..=0xfffb | 0xe000..=0xf8ff)
}

/// `repr()` of the Python object `json.loads` would make from this value (dicts, lists, str, int,
/// float, True/False/None).
pub fn repr(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(b) => (if *b { "True" } else { "False" }).into(),
        Value::Number(n) => {
            if n.is_f64() {
                let f = n.as_f64().unwrap();
                if f.is_nan() {
                    "nan".into()
                } else if f.is_infinite() {
                    (if f > 0.0 { "inf" } else { "-inf" }).into()
                } else {
                    float_repr(f)
                }
            } else {
                n.to_string()
            }
        }
        Value::String(s) => str_repr(s),
        Value::Array(a) => format!("[{}]", a.iter().map(repr).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => {
            format!("{{{}}}", m.iter().map(|(k, x)| format!("{}: {}", str_repr(k), repr(x))).collect::<Vec<_>>().join(", "))
        }
    }
}

/// `str.splitlines()`: splits on every line boundary Python knows (\n, \r, \r\n, \v, \f, \x1c-\x1e,
/// \x85, U+2028, U+2029); no empty item for a trailing newline.
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            out.push(&s[start..i]);
            let mut next = i + c.len_utf8();
            if c == '\r' {
                if let Some((_, '\n')) = it.peek() {
                    it.next();
                    next += 1;
                }
            }
            start = next;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// Python text-mode newline translation on write: "\n" becomes the platform's line separator
/// ("\r\n" on Windows), exactly as `Path.write_text` / `open(..., "a")` write files there.
pub fn to_os_newlines(s: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(windows) && s.contains('\n') {
        std::borrow::Cow::Owned(s.replace('\n', "\r\n"))
    } else {
        std::borrow::Cow::Borrowed(s)
    }
}

/// Python universal-newline reading: "\r\n" and "\r" become "\n" (a leading UTF-8 BOM is kept, like
/// `encoding="utf-8"`).
pub fn from_os_newlines(s: String) -> String {
    if s.contains('\r') {
        s.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        s
    }
}

/// `Path.read_text(encoding="utf-8")`
pub fn read_text(p: &std::path::Path) -> std::io::Result<String> {
    let b = std::fs::read(p)?;
    let s = String::from_utf8(b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    Ok(from_os_newlines(s))
}

/// `Path.write_text(s, encoding="utf-8")`
pub fn write_text(p: &std::path::Path, s: &str) -> std::io::Result<()> {
    std::fs::write(p, to_os_newlines(s).as_bytes())
}

/// `open(p, "a", encoding="utf-8").write(s)`
pub fn append_text(p: &std::path::Path, s: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(p)?;
    f.write_all(to_os_newlines(s).as_bytes())
}

/// First `n` characters (Python `s[:n]`).
pub fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// What `datetime.fromisoformat` returns: an aware or a naive datetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsoDateTime {
    Aware(DateTime<FixedOffset>),
    Naive(NaiveDateTime),
}

impl IsoDateTime {
    pub fn aware(self) -> Option<DateTime<FixedOffset>> {
        match self {
            IsoDateTime::Aware(d) => Some(d),
            IsoDateTime::Naive(_) => None,
        }
    }

    /// `.timestamp()`: naive values are local time, like Python.
    pub fn timestamp(self) -> Option<f64> {
        match self {
            IsoDateTime::Aware(d) => Some(d.timestamp() as f64 + d.timestamp_subsec_micros() as f64 / 1e6),
            IsoDateTime::Naive(n) => {
                let l = chrono::Local.from_local_datetime(&n).earliest()?;
                Some(l.timestamp() as f64 + l.timestamp_subsec_micros() as f64 / 1e6)
            }
        }
    }
}

fn digits(s: &str, n: usize) -> Option<u32> {
    if s.len() == n && s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn parse_time(t: &str) -> Option<NaiveTime> {
    // HH[:MM[:SS[.ffffff]]] or HH[MM[SS[.ffffff]]]
    let (main, frac) = match t.find(['.', ',']) {
        Some(i) => (&t[..i], Some(&t[i + 1..])),
        None => (t, None),
    };
    let parts: Vec<&str> = if main.contains(':') {
        main.split(':').collect()
    } else {
        let mut v = Vec::new();
        let mut i = 0;
        while i < main.len() {
            v.push(main.get(i..i + 2)?);
            i += 2;
        }
        v
    };
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let h = digits(parts[0], 2)?;
    let m = if parts.len() > 1 { digits(parts[1], 2)? } else { 0 };
    let s = if parts.len() > 2 { digits(parts[2], 2)? } else { 0 };
    let mut micro = 0u32;
    if let Some(f) = frac {
        if parts.len() != 3 || f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let f6: String = f.chars().take(6).collect();
        micro = format!("{:0<6}", f6).parse().ok()?;
    }
    NaiveTime::from_hms_micro_opt(h, m, s, micro)
}

fn parse_offset(z: &str) -> Option<FixedOffset> {
    if z == "Z" {
        return FixedOffset::east_opt(0);
    }
    let sign = match z.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let t = parse_time(&z[1..])?;
    use chrono::Timelike;
    let secs = t.hour() * 3600 + t.minute() * 60 + t.second();
    FixedOffset::east_opt(sign * secs as i32)
}

/// `datetime.fromisoformat(s)` (Python 3.11+ grammar, the common forms).
pub fn fromisoformat(s: &str) -> Option<IsoDateTime> {
    let s = s.trim_end_matches('\0');
    if !s.is_ascii() || s.len() < 8 {
        return None;
    }
    let (date_s, rest) = if s.len() >= 10 && s.as_bytes()[4] == b'-' { s.split_at(10) } else { s.split_at(8) };
    let date = if date_s.len() == 10 {
        NaiveDate::from_ymd_opt(digits(&date_s[..4], 4)? as i32, digits(&date_s[5..7], 2)?, digits(&date_s[8..10], 2)?)?
    } else {
        NaiveDate::from_ymd_opt(digits(&date_s[..4], 4)? as i32, digits(&date_s[4..6], 2)?, digits(&date_s[6..8], 2)?)?
    };
    if rest.is_empty() {
        return Some(IsoDateTime::Naive(date.and_hms_opt(0, 0, 0)?));
    }
    let rest = &rest[1..]; // any single separator character
    let tz_at = rest.find(['+', '-', 'Z']);
    let (time_s, tz_s) = match tz_at {
        Some(i) => (&rest[..i], Some(&rest[i..])),
        None => (rest, None),
    };
    let time = parse_time(time_s)?;
    let naive = date.and_time(time);
    match tz_s {
        None => Some(IsoDateTime::Naive(naive)),
        Some(z) => {
            let off = parse_offset(z)?;
            Some(IsoDateTime::Aware(off.from_local_datetime(&naive).single()?))
        }
    }
}

/// `datetime.now(timezone.utc).isoformat(timespec="seconds")`
pub fn utc_now_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn float_repr_matches_python() {
        for (f, want) in [
            (2.5e-05, "2.5e-05"),
            (0.0001, "0.0001"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (0.1, "0.1"),
            (1.0, "1.0"),
            (123.456, "123.456"),
            (-0.5, "-0.5"),
            (1.5e-07, "1.5e-07"),
            (12345678901234567.0, "1.2345678901234568e+16"),
            (0.00032, "0.00032"),
        ] {
            assert_eq!(float_repr(f), want);
        }
    }

    #[test]
    fn dumps_and_repr_match_python() {
        let v = json!({"ts": "x", "n": 1, "f": 0.5, "s": "Siobhán\n", "a": [true, null]});
        assert_eq!(dumps(&v, true), r#"{"ts": "x", "n": 1, "f": 0.5, "s": "Siobh\u00e1n\n", "a": [true, null]}"#);
        assert_eq!(dumps(&v, false), "{\"ts\": \"x\", \"n\": 1, \"f\": 0.5, \"s\": \"Siobhán\\n\", \"a\": [true, null]}");
        assert_eq!(repr(&v), r#"{'ts': 'x', 'n': 1, 'f': 0.5, 's': 'Siobhán\n', 'a': [True, None]}"#);
        assert_eq!(str_repr("it's"), r#""it's""#);
        assert_eq!(dumps(&json!("😀"), true), r#""\ud83d\ude00""#);
    }

    #[test]
    fn splitlines_like_python() {
        assert_eq!(splitlines("a\nb\r\nc\rd\u{2028}e\n"), vec!["a", "b", "c", "d", "e"]);
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("\n\nx"), vec!["", "", "x"]);
    }

    #[test]
    fn round_and_iso() {
        assert_eq!(py_round(2.675, 2), 2.67); // binary value is below the half
        assert_eq!(py_round(0.125, 2), 0.12); // exact tie: to even
        let d = fromisoformat("2026-11-24T10:00:00+00:00").unwrap();
        assert!(matches!(d, IsoDateTime::Aware(_)));
        assert!(matches!(fromisoformat("2026-11-24T10:00:00").unwrap(), IsoDateTime::Naive(_)));
        assert!(matches!(fromisoformat("2026-11-24 10:00:00.123456Z").unwrap(), IsoDateTime::Aware(_)));
        assert!(fromisoformat("2026-11-24").is_some());
        assert!(fromisoformat("nope").is_none());
        assert!(fromisoformat("2026-13-01").is_none());
    }
}
