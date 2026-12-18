use regex::{Captures, Regex};
use std::{collections::VecDeque, sync::LazyLock};
macro_rules! rx {
    ($p:literal) => {{
        static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($p).unwrap());
        &*R
    }};
}
pub(crate) use rx;

pub fn file_name(p: &str) -> String {
    let p = rx!(r":\d+(?::\d+)?(?:-\d+)?$").replace(p.trim(), "");
    let p = p.trim_end_matches(['/', '\\']);
    if rx!("^[a-zA-Z]:$").is_match(p) {
        return format!("{} drive", &p[..1]);
    }
    p.trim_end_matches(['.', ',', ';', ':'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .into()
}
pub fn site_name(url: &str) -> String {
    let host = rx!(r"(?i)^(?:(?:https?|ftp)://)?(?:www\.)?").replace(url.trim(), "");
    let host = host
        .split(['/', '?', '#'])
        .next()
        .unwrap()
        .rsplit('@')
        .next()
        .unwrap();
    rx!(r":\d+$")
        .replace(host, "")
        .trim_end_matches(['.', ',', ';', ':'])
        .into()
}
fn paths(s: &str) -> String {
    let s = rx!(r"<((?:https?|ftp)://[^>\s]+)>").replace_all(s, "$1");
    let s = rx!(r#"[\x60"]([^\x60"\n]{2,400})[\x60"]"#).replace_all(&s, |c: &Captures| {
        let x = c[1].trim();
        if rx!(r"(?i)^(?:https?://|ftp://|www\.)\S+$").is_match(x) {
            site_name(x)
        } else if rx!(r"^(?:[a-zA-Z]:[\\/]|\\\\|~?/|\.{1,2}/)").is_match(x) {
            file_name(x)
        } else {
            c[0].to_owned()
        }
    });
    rx!(r#"(?i)\b(?:https?://|ftp://|www\.)[^\s<>()\[\]"'\x60]+|(?:[a-z]:[\\/]|\\\\|[\w.@+-]+\\)[^\s"'\x60<>|*?]*|(?:[~.]?\.?/)?[\w.@+-]+(?:/[\w.@+-]*)+(?::\d+(?::\d+)?(?:-\d+)?)?"#).replace_all(&s, replace_location).into_owned()
}
fn replace_location(c: &Captures) -> String {
    let x = &c[0];
    let core = x.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
    let name = if core.contains("://")
        || core
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case("www."))
    {
        site_name(core)
    } else if core.contains('\\')
        || core.contains(":/")
        || ["~/", "./", "../", "/"].iter().any(|p| core.starts_with(p))
        || core.ends_with('/')
        || rx!(r"/[^/]*\.[a-zA-Z0-9]{1,8}(?::[\d:-]+)?$").is_match(core)
    {
        if core
            .chars()
            .all(|v| v.is_ascii_digit() || "/.-".contains(v))
        {
            return x.to_string();
        }
        file_name(core)
    } else {
        return x.to_string();
    };
    format!("{name}{}", &x[core.len()..])
}
pub fn clean_for_speech(input: &str) -> String {
    let text = input
        .chars()
        .take(100000)
        .collect::<String>()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', " ");
    let mut wrapped = String::new();
    for mut line in text.lines() {
        while let Some((end, _)) = line.char_indices().nth(2000) {
            let w = &line[..end];
            let cut = [". ", "? ", "! "]
                .iter()
                .filter_map(|p| w.rfind(p))
                .max()
                .filter(|&i| i >= end / 2)
                .or_else(|| w.rfind(' '))
                .map_or(end, |i| i + 1);
            wrapped.push_str(&line[..cut]);
            wrapped.push('\n');
            line = &line[cut..];
        }
        wrapped.push_str(line);
        wrapped.push('\n');
    }
    let text = paths(&wrapped);
    let mut fence = None;
    let mut prose = Vec::new();
    let mut code = Vec::new();
    let mut outside = false;
    for line in text.lines() {
        let s = line.trim();
        if let Some(mark) = fence {
            if s == mark {
                fence = None
            } else {
                code.push(s)
            }
        } else if s.starts_with("\x60\x60\x60") || s.starts_with("~~~") {
            fence = Some(&s[..3]);
            prose.push("Code block.")
        } else if !s.is_empty() {
            outside = true;
            prose.push(s)
        }
    }
    let mut lines = Vec::new();
    for s in if outside { prose } else { code } {
        if rx!(r"^(?:\|?\s*:?-{2,}:?\s*(?:\|\s*:?-{2,}:?\s*)*\|?|(?:[-*_]\s*){3,})$").is_match(s) {
            continue;
        }
        let s = rx!(r"!?\[([^\]]*)\]\([^)]*\)").replace_all(s, |c: &Captures| {
            rx!(r"(\.\w{1,8}):\d+(?::\d+)?$")
                .replace(&c[1], "$1")
                .into_owned()
        });
        let s = rx!(r"</?[A-Za-z][^>\n]{0,80}>").replace_all(&s, " ");
        let s = rx!(r"^(?:#{1,6}\s+)?(?:>\s*)*(?:[-*+•▪◦]\s+)?(?:\[[ xX]\]\s+)?").replace(&s, "");
        let mut s = if s.starts_with('|') || s.matches('|').count() >= 2 {
            s.split('|')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            s.trim().to_string()
        };
        // Remove matched emphasis before adding line punctuation, so a
        // closing question mark inside bold text stays a question.
        for re in [
            rx!(r"\*\*([^*]+)\*\*"),
            rx!(r"__([^_]+)__"),
            rx!(r"\x60+([^\x60]+)\x60+"),
        ] {
            if let std::borrow::Cow::Owned(plain) = re.replace_all(&s, "$1") {
                s = plain
            }
        }
        if !s.ends_with(['.', '!', '?', ':', ';', ',']) {
            s.push('.')
        }
        lines.push(s);
    }
    let mut s = lines.join("\n");
    macro_rules! sub {
        ($p:literal,$r:literal) => {
            if let std::borrow::Cow::Owned(t) = rx!($p).replace_all(&s, $r) {
                s = t
            }
        };
    }
    sub!(r"[\x{1F000}-\x{1FAFF}☀-➿⬀-⯿\uFE0F\u200D\u20E3]", "");
    sub!(r"->|→|=>|⇒|⟶", " to ");
    sub!(r"<-|←", " from ");
    sub!(r" & ", " and ");
    sub!(r"\b([CF])#", "$1 sharp");
    sub!(r"(\d)\s*[*×]\s*(\d)", "$1 times $2");
    sub!(r"~\s*(\$?\d)", "about $1");
    sub!("≈", "about ");
    sub!(r"≥|>=", " at least ");
    sub!(r"≤|<=", " at most ");
    sub!(r"(\w) *< *(\d)", "$1 below $2");
    sub!(r"(\w) *> *(\d)", "$1 above $2");
    sub!(r" +/ +([$0-9])", " per $1");
    sub!(r" +/ +", " or ");
    sub!(r"[|*#_~^\x60<>{}\[\]\\]+", " ");
    sub!(r"\(\s*\)", "");
    sub!(r"[ \u00a0]+", " ");
    sub!(r#" +([.,;:!?])(\s|$|["')\]])"#, "$1$2");
    sub!(r"([.!?])\.+", "$1");
    sub!(r" *\n *", "\n");
    s.trim().to_owned()
}
#[derive(Debug, Clone)]
pub struct Chunk {
    pub text: String,
    pub pause: f32,
}
pub fn spoken_len(s: &str) -> usize {
    s.chars()
        .map(|c| if c.is_ascii_digit() { 4 } else { 1 })
        .sum()
}
fn head(s: &str, room: usize) -> usize {
    let mut n = 0;
    let mut space = 0;
    let mut clause = 0;
    let mut phrase = 0;
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            space = i;
            if n * 100 >= room * 35 && s[..i].ends_with([',', ';', ':', '—', '-']) {
                clause = i
            }
            if n * 4 >= room * 3
                && [" and ", " but ", " or ", " with ", " so ", " because "]
                    .iter()
                    .any(|w| s[i..].starts_with(w))
            {
                phrase = i
            }
        }
        n += if c.is_ascii_digit() { 4 } else { 1 };
        if n > room {
            return [clause, phrase, space, i]
                .into_iter()
                .find(|&v| v > 0)
                .unwrap_or(c.len_utf8());
        }
    }
    s.len()
}
pub fn chunks(text: &str) -> Vec<Chunk> {
    let mut queue = VecDeque::new();
    for line in text.lines() {
        let mut rest = line.trim();
        for m in rx!(r#"[.!?]["')\]]*\s+["'(\[]?[A-Z0-9]"#).find_iter(rest) {
            let end = m.as_str().find(char::is_whitespace).unwrap() + m.start();
            let offset = line.trim().len() - rest.len();
            let part = &rest[..end - offset];
            if rx!(r"(?i)\b(?:e\.g|i\.e|etc|vs|Mr|Mrs|Ms|Dr|St|approx|No)\.$").is_match(part) {
                continue;
            }
            queue.push_back((part, 0.22));
            rest = rest[end - offset..].trim_start();
        }
        queue.push_back((rest, 0.32));
    }
    queue.retain(|(s, _)| s.chars().any(char::is_alphanumeric));
    let mut out = vec![];
    let mut total: usize = 0;
    while !queue.is_empty() {
        let limit = if out.is_empty() {
            30
        } else {
            (total * 6 / 5).clamp(60, 150)
        };
        let mut part = String::new();
        let mut pause = 0.0;
        let mut len = 0;
        while let Some(&(s, p)) = queue.front() {
            let room = limit.saturating_sub(len + usize::from(len > 0));
            if room == 0 {
                break;
            }
            let cut = head(s, room);
            if cut < s.len() && len > 0 && (!out.is_empty() || len >= 20 || room < 12) {
                break;
            }
            if len > 0 {
                part.push(' ');
                len += 1
            }
            part.push_str(&s[..cut]);
            len += spoken_len(&s[..cut]);
            queue.pop_front();
            if cut < s.len() {
                queue.push_front((s[cut..].trim_start(), p));
                pause = if part.ends_with([',', ';', ':']) {
                    0.09
                } else {
                    0.015
                };
                break;
            }
            pause = p;
            if p == 0.32 && len >= 20 {
                break;
            }
        }
        total += len;
        out.push(Chunk { text: part, pause });
    }
    out
}
