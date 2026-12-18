//! Turn highlighted text (often AI output) into something pleasant to listen to.
//! Exact port of `yappr/speech_text.py` (same rules, thresholds and outputs).
//!
//! - File paths are read as just the file name ("C:\...\yappr\app.py:42" -> "app.py").
//! - URLs are read as the site name ("https://www.github.com/a/b" -> "github.com").
//! - Markdown symbols (**, #, bullets, table pipes, backticks, links) are not read out.
//! - Fenced code blocks inside prose are replaced by "Code block." (read in full if the
//!   whole selection is code).
//!
//! `chunks()` then splits the result into short pieces so the first words can be spoken
//! almost immediately while the rest is synthesized in the background.

use crate::pyre::{self, clen, cslice, is_match, rfind, rx, rx_full, strip, sub, sub_fn, sub_group};
use fancy_regex::Regex;
use once_cell::sync::Lazy;

// ---------------------------------------------------------------- paths + URLs
const EXT: &str = r"\.[A-Za-z0-9]{1,8}";
const URL_P: &str = r#"(?i)(?<![\w])(?:https?://|ftp://|www\.)[^\s<>()\[\]"'`]+"#;
const WIN_PATH_P: &str = r#"(?<![\w/])(?:[A-Za-z]:[\\/]|\\\\[\w.$-]+\\)[^\s"'`<>|*?]*"#;
const REL_WIN_PATH_P: &str = r#"(?<![\w\\/:])(?:\.{1,2}\\|[\w.@+-]+\\)[^\s"'`<>|*?]+"#;

fn unix_path_p() -> String {
    format!(
        r"(?<![\w:/.\\-])(?:(?:~|\.{{1,2}})?/[\w.@+-]+(?:/[\w.@+-]*)+|(?:~|\.{{1,2}})/[\w.@+-]+|[\w.@+-]+(?:/[\w.@+-]+)+/(?![\w.])|[\w@+-][\w.@+-]*(?:/[\w.@+-]+)*/[\w.@+-]*{EXT}(?![\w/]))(?::\d+(?::\d+)?(?:-\d+)?)?"
    )
}

static URL: Lazy<Regex> = Lazy::new(|| rx(URL_P));
static URL_FULL: Lazy<Regex> = Lazy::new(|| rx_full(URL_P));
static WIN_PATH: Lazy<Regex> = Lazy::new(|| rx(WIN_PATH_P));
static WIN_PATH_FULL: Lazy<Regex> = Lazy::new(|| rx_full(WIN_PATH_P));
static UNIX_PATH: Lazy<Regex> = Lazy::new(|| rx(&unix_path_p()));
static UNIX_PATH_FULL: Lazy<Regex> = Lazy::new(|| rx_full(&unix_path_p()));
static REL_WIN_PATH: Lazy<Regex> = Lazy::new(|| rx(REL_WIN_PATH_P));
static LINE_SUFFIX: Lazy<Regex> = Lazy::new(|| rx(r":\d+(?::\d+)?(?:-\d+)?\z"));
static QUOTED: Lazy<Regex> = Lazy::new(|| rx(r#"(`+|")([^`"\n]{2,400}?)\1"#));
static PATH_START: Lazy<Regex> = Lazy::new(|| rx(r"\A(?:[A-Za-z]:[\\/]|\\\\|~?/|\.{1,2}/)"));
static ABS_PATH_FULL: Lazy<Regex> = Lazy::new(|| rx_full(r#"(?:[A-Za-z]:[\\/]|\\\\)[^\n"`<>|*?]*"#));
static DRIVE_FULL: Lazy<Regex> = Lazy::new(|| rx_full(r"[A-Za-z]:"));
static SEP: Lazy<Regex> = Lazy::new(|| rx(r"[\\/]"));
static SCHEME: Lazy<Regex> = Lazy::new(|| rx(r"(?i)\A(?:https?|ftp)://"));
static HOST_END: Lazy<Regex> = Lazy::new(|| rx(r"[/?#]"));
static WWW: Lazy<Regex> = Lazy::new(|| rx(r"(?i)\Awww\."));
static PORT: Lazy<Regex> = Lazy::new(|| rx(r":\d+\z"));
static AUTOLINK: Lazy<Regex> = Lazy::new(|| rx(r"<((?:https?|ftp)://[^>\s]+)>"));
static NUMERIC_FULL: Lazy<Regex> = Lazy::new(|| rx_full(r"[\d/.-]+"));
static TRAIL_PUNCT: Lazy<Regex> = Lazy::new(|| rx(r"[.,;:!?)]+\z"));
static ENDS_EXT: Lazy<Regex> = Lazy::new(|| rx(r"\.[A-Za-z0-9]{1,8}\z"));

fn looks_like_path(s: &str) -> bool {
    let s = strip(s);
    if s.contains(' ') && !is_match(&PATH_START, s) {
        return false;
    }
    is_match(&WIN_PATH_FULL, s) || is_match(&ABS_PATH_FULL, s) || is_match(&UNIX_PATH_FULL, s)
}

/// Last meaningful component of a path, without :line suffixes or trailing separators.
pub fn file_name(path: &str) -> String {
    let p0 = sub(&LINE_SUFFIX, strip(path), "");
    let p = p0.trim_end_matches(['\\', '/']);
    if is_match(&DRIVE_FULL, p) {
        return format!("{} drive", p.chars().next().unwrap());
    }
    let p = p.trim_end_matches(['.', ',', ';', ':']);
    pyre::split(&SEP, p).into_iter().filter(|x| !x.is_empty()).last().unwrap_or("").to_string()
}

pub fn site_name(url: &str) -> String {
    let u = sub(&SCHEME, strip(url), "");
    let host = pyre::split(&HOST_END, &u)[0].to_string();
    let host = sub(&WWW, &host, "");
    let host = host.rsplit('@').next().unwrap_or("").to_string();
    let host = sub(&PORT, &host, "");
    host.trim_end_matches(['.', ',', ';', ':']).to_string()
}

fn paths_and_urls(text: &str) -> String {
    let text = sub_group(&AUTOLINK, text, 1); // markdown autolinks
    // quoted / backticked paths may contain spaces: `D:\home\me\Text to speech tool`
    let text = sub_fn(&QUOTED, &text, |m| {
        let inner = m.get(2).unwrap().as_str();
        if is_match(&URL_FULL, strip(inner)) {
            return site_name(inner);
        }
        if looks_like_path(inner) {
            return file_name(inner);
        }
        m.get(0).unwrap().as_str().to_string()
    });
    let text = sub_fn(&URL, &text, |m| {
        let s = m.get(0).unwrap().as_str();
        site_name(s.trim_end_matches(['.', ',', ';', ':', '!', '?', ')'])) + &trail(s)
    });
    let text = sub_fn(&WIN_PATH, &text, |m| {
        let s = m.get(0).unwrap().as_str();
        file_name(s) + &trail(s)
    });
    let text = sub_fn(&REL_WIN_PATH, &text, |m| {
        let s = m.get(0).unwrap().as_str();
        file_name(s) + &trail(s)
    });
    sub_fn(&UNIX_PATH, &text, |m| {
        let s = m.get(0).unwrap().as_str();
        let core = sub(&LINE_SUFFIX, s, "");
        // leave fractions/dates and "and/or" style word pairs alone
        if is_match(&NUMERIC_FULL, &core) {
            return s.to_string();
        }
        file_name(s) + &trail(s)
    })
}

/// Sentence punctuation that the path/URL regex swallowed.
fn trail(s: &str) -> String {
    let m = match TRAIL_PUNCT.find(s) {
        Ok(Some(m)) => m,
        _ => return String::new(),
    };
    if is_match(&LINE_SUFFIX, s) {
        return String::new();
    }
    if is_match(&ENDS_EXT, s) {
        String::new()
    } else {
        m.as_str().to_string()
    }
}

// ---------------------------------------------------------------- markdown
static FENCE: Lazy<Regex> = Lazy::new(|| rx(r"(?sm)^[ \t]*(```|~~~)[^\n]*\n(.*?)(?:^[ \t]*\1[ \t]*$|\z)"));
static EMOJI: Lazy<Regex> = Lazy::new(|| {
    rx("[\u{1F000}-\u{1FAFF}\u{2600}-\u{27BF}\u{1F1E6}-\u{1F1FF}\u{2B00}-\u{2BFF}\u{FE0F}\u{200D}\u{20E3}]")
});

enum Rep {
    Lit(&'static str),
    Sharp,
}

static SYMBOLS: Lazy<Vec<(Regex, Rep)>> = Lazy::new(|| {
    vec![
        (rx(r"\s*(?:->|→|=>|⇒|⟶)\s*"), Rep::Lit(" to ")),
        (rx(r"\s*(?:<-|←)\s*"), Rep::Lit(" from ")),
        (rx(r"(?<=\s)&(?=\s)"), Rep::Lit("and")),
        (rx(r"(?<![\w])([CF])#(?!\w)"), Rep::Sharp),
        (rx(r"(?<=\d)\s*[*×]\s*(?=\d)"), Rep::Lit(" times ")),
        (rx(r"(?<![\w~])~(?=\s?\$?\d)"), Rep::Lit("about ")),
        (rx(r"≈\s*"), Rep::Lit("about ")),
        (rx(r"\s*(?:≥|>=)\s*"), Rep::Lit(" at least ")),
        (rx(r"\s*(?:≤|<=)\s*"), Rep::Lit(" at most ")),
        (rx(r"(?<=\w)\s*<\s*(?=\d)"), Rep::Lit(" below ")), // numpy<2
        (rx(r"(?<=\w)\s*>\s*(?=\d)"), Rep::Lit(" above ")),
        (rx(r"\s+/\s+(?=[$\d])"), Rep::Lit(" per ")), // $15 / 1M chars
        (rx(r"\s+/\s+"), Rep::Lit(" or ")),
        (rx(r"[|*#_~^`<>{}\[\]\\]+"), Rep::Lit(" ")),
    ]
});

static IMAGE: Lazy<Regex> = Lazy::new(|| rx(r"!\[([^\]]*)\]\([^)]*\)"));
static LINK: Lazy<Regex> = Lazy::new(|| rx(r"\[([^\]]+)\]\([^)]*\)"));
static LINK_LINE: Lazy<Regex> = Lazy::new(|| rx(&format!(r"(\w{EXT}):\d+(?::\d+)?(?=\n?\z)")));
static HTML_TAG: Lazy<Regex> = Lazy::new(|| rx(r"</?[A-Za-z][^>\n]{0,80}>"));
static TABLE_SEP: Lazy<Regex> = Lazy::new(|| rx_full(r"\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?"));
static HRULE: Lazy<Regex> = Lazy::new(|| rx_full(r"(?:[-*_]\s*){3,}"));
static HEADING: Lazy<Regex> = Lazy::new(|| rx(r"^#{1,6}\s+"));
static QUOTE: Lazy<Regex> = Lazy::new(|| rx(r"^(?:>\s*)+"));
static BULLET: Lazy<Regex> = Lazy::new(|| rx(r"^[-*+•▪◦]\s+"));
static TASK: Lazy<Regex> = Lazy::new(|| rx(r"^\[[ xX]\]\s+"));
static BOLD: Lazy<Regex> = Lazy::new(|| rx(r"(\*\*|__)(.+?)\1"));

/// `re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"\1", s)` (and the same with `_`), matched
/// by hand: the backtracking regex is quadratic per line, which Python's C engine absorbs but the
/// fancy-regex VM does not. Same semantics: leftmost start, shortest body, `.` excludes newlines.
fn emphasis(s: &str, m: char) -> String {
    if !s.contains(m) {
        return s.to_string();
    }
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    let edge = |x: char| x == m || pyre::is_word(x);
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < n {
        if c[i] == m && (i == 0 || !edge(c[i - 1])) && i + 1 < n && !pyre::is_space(c[i + 1]) && c[i + 1] != '\n' {
            let mut found = None;
            let mut j = i + 2;
            while j < n {
                if c[j - 1] == '\n' {
                    break;
                }
                if c[j] == m && !pyre::is_space(c[j - 1]) && (j + 1 == n || !edge(c[j + 1])) {
                    found = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(j) = found {
                out.extend(&c[i + 1..j]);
                i = j + 1;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}
static CODE_SPAN: Lazy<Regex> = Lazy::new(|| rx(r"`+([^`]*)`+"));
static ENDS_PUNCT: Lazy<Regex> = Lazy::new(|| rx(r"[.!?:;,]\z"));

fn markdown(text: &str) -> String {
    // code blocks
    let outside = sub(&FENCE, text, "");
    let text = if !strip(&outside).is_empty() {
        sub(&FENCE, text, "\nCode block.\n")
    } else {
        sub_group(&FENCE, text, 2)
    };

    let text = sub_group(&IMAGE, &text, 1); // images -> alt text
    // links -> link text (a file link like [app.py:42](...) is read as "app.py")
    let text = sub_fn(&LINK, &text, |m| sub_group(&LINK_LINE, m.get(1).unwrap().as_str(), 1));
    let text = sub(&HTML_TAG, &text, " "); // html tags

    let mut lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let s = strip(line);
        if is_match(&TABLE_SEP, s) || is_match(&HRULE, s) {
            continue;
        }
        let mut s = sub(&HEADING, s, "");
        s = sub(&QUOTE, &s, "");
        s = sub(&BULLET, &s, "");
        s = sub(&TASK, &s, "");
        if s.starts_with('|') || s.matches('|').count() >= 2 {
            // table row -> comma separated cells
            let cells: Vec<&str> = s.trim_matches('|').split('|').map(strip).filter(|c| !c.is_empty()).collect();
            s = cells.join(", ");
        }
        s = sub_group(&BOLD, &s, 2);
        s = emphasis(&s, '*');
        s = emphasis(&s, '_');
        s = sub_group(&CODE_SPAN, &s, 1);
        if !s.is_empty() {
            lines.push(s);
        }
    }
    // every line is its own phrase: add a full stop where a line ends without punctuation
    let out: Vec<String> = lines
        .into_iter()
        .map(|s| if is_match(&ENDS_PUNCT, &s) { s } else { s + "." })
        .collect();
    out.join("\n")
}

pub const MAX_CHARS: usize = 100_000; // ~15,000 words, over an hour of listening
pub const MAX_LINE: usize = 2_000; // some rules are slow on pathological single lines

/// Break very long lines at sentence ends (else at spaces) so no regex sees a huge line.
fn wrap_long_line(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= MAX_LINE {
        return line.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    let mut rest: &[char] = &chars;
    while rest.len() > MAX_LINE {
        let window = &rest[..MAX_LINE];
        let mut cut = rfind(window, ". ").max(rfind(window, "? ")).max(rfind(window, "! "));
        if cut < (MAX_LINE / 2) as isize {
            cut = rfind(window, " ");
        }
        if cut <= 0 {
            cut = MAX_LINE as isize - 1;
        }
        let cut = cut as usize;
        out.push(rest[..cut + 1].iter().collect());
        rest = &rest[cut + 1..];
    }
    out.push(rest.iter().collect());
    out.join("\n")
}

static SNAKE: Lazy<Regex> = Lazy::new(|| rx(r"(?<=[A-Za-z])_(?=[A-Za-z0-9])"));
static EMPTY_PARENS: Lazy<Regex> = Lazy::new(|| rx(r"\(\s*\)"));
static SPACES: Lazy<Regex> = Lazy::new(|| rx("[ \u{a0}]+"));
static SPACE_BEFORE_PUNCT: Lazy<Regex> = Lazy::new(|| rx(r#"\s+([.,;:!?])(?=\s|\z|["')\]])"#));
static REPEATED_DOTS: Lazy<Regex> = Lazy::new(|| rx(r"([.!?])[.]+"));
static NEWLINES: Lazy<Regex> = Lazy::new(|| rx(r"\s*\n\s*"));

pub fn clean_for_speech(text: &str) -> String {
    let n = clen(text);
    let text = cslice(text, 0, n.min(MAX_CHARS));
    let text: Vec<String> = text.split('\n').map(wrap_long_line).collect();
    let text = text.join("\n").replace("\r\n", "\n").replace('\r', "\n").replace('\t', " ");
    let text = paths_and_urls(&text); // before markdown, so backticked paths with spaces are seen whole
    let text = markdown(&text);
    let mut text = sub(&EMOJI, &text, "");
    for (r, rep) in SYMBOLS.iter() {
        text = match rep {
            Rep::Lit(s) => sub(r, &text, s),
            Rep::Sharp => sub_fn(r, &text, |m| format!("{} sharp", m.get(1).unwrap().as_str())),
        };
    }
    let text = sub(&SNAKE, &text, " "); // snake_case
    let text = sub(&EMPTY_PARENS, &text, "");
    let text = sub(&SPACES, &text, " ");
    let text = sub_group(&SPACE_BEFORE_PUNCT, &text, 1); // but keep "a .venv folder"
    let text = sub_group(&REPEATED_DOTS, &text, 1);
    let text = sub(&NEWLINES, &text, "\n");
    strip(&text).to_string()
}

// ---------------------------------------------------------------- chunking
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub text: String,
    /// seconds of silence after it, at 1.0x
    pub pause: f64,
}

pub const FIRST_MAX: usize = 30; // first chunk: short, so the first words arrive in well under a second
pub const CHUNK_MAX: usize = 150; // later chunks: about a sentence, so speed changes land quickly
pub const SENTENCE_PAUSE: f64 = 0.22;
pub const CLAUSE_PAUSE: f64 = 0.06;
pub const LINE_PAUSE: f64 = 0.32;
static SENT: Lazy<Regex> = Lazy::new(|| rx(r#"(?<=[.!?])["')\]]*\s+(?=["'(\[]?[A-Z0-9])"#));
static ABBREV: Lazy<Regex> =
    Lazy::new(|| rx(r"(?i)(?<![\w])(?:e\.g|i\.e|etc|vs|Mr|Mrs|Ms|Dr|St|approx|No)\.\z"));
static ALNUM: Lazy<Regex> = Lazy::new(|| rx(r"[A-Za-z0-9]"));

fn sentences(text: &str) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let line = strip(line);
        if line.is_empty() {
            continue;
        }
        let mut parts: Vec<String> = Vec::new();
        let mut buf = String::new();
        for piece in pyre::split(&SENT, line) {
            buf = if !buf.is_empty() {
                strip(&format!("{buf} {piece}")).to_string()
            } else {
                strip(piece).to_string()
            };
            if !is_match(&ABBREV, &buf) {
                parts.push(std::mem::take(&mut buf));
            }
        }
        if !buf.is_empty() {
            parts.push(buf);
        }
        let n = parts.len();
        for (i, p) in parts.into_iter().enumerate() {
            out.push((p, if i == n - 1 { LINE_PAUSE } else { SENTENCE_PAUSE }));
        }
    }
    out
}

/// Split one sentence at clause marks, then at spaces, into pieces of at most ~limit chars.
fn split_long(s: &str, limit: usize) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= limit {
        return vec![s.to_string()];
    }
    let mut pieces = Vec::new();
    let mut rest: Vec<char> = chars;
    while rest.len() > limit {
        let window = &rest[..(limit + 1).min(rest.len())];
        let mut cut = [", ", "; ", ": ", " - ", " — "].iter().map(|n| rfind(window, n)).max().unwrap();
        if (cut as f64) < limit as f64 * 0.35 {
            cut = rfind(window, " ");
        }
        if cut <= 0 {
            cut = limit as isize;
        }
        let cut = cut as usize;
        let head: String = rest[..(cut + 1).min(rest.len())].iter().collect();
        pieces.push(strip(&head).to_string());
        let tail: String = rest[(cut + 1).min(rest.len())..].iter().collect();
        rest = strip(&tail).chars().collect();
    }
    if !rest.is_empty() {
        pieces.push(rest.iter().collect());
    }
    pieces
}

pub const FIRST_MIN: usize = 20; // don't open with a lone "Done." and then make the listener wait
/// Synthesis runs ~3x faster than speech, so the audio already queued covers the next chunk if it is
/// no longer than ~1.2x everything before it.
pub const GROWTH: f64 = 1.2;
pub const NEXT_MIN: usize = 60;

/// Rough length of the speech: digits are read as whole words, so they count four times.
pub fn spoken_len(s: &str) -> usize {
    s.chars().count() + 3 * s.chars().filter(|&c| pyre::is_digit(c)).count()
}

fn head_within(s: &str, room: usize) -> String {
    let mut r = room;
    let mut head = split_long(s, r).swap_remove(0);
    while spoken_len(&head) > room && r > 12 {
        r = (r as f64 * 0.8) as usize;
        head = split_long(s, r).swap_remove(0);
    }
    head
}

/// Short opener, then chunks that grow with the audio already queued, up to chunk_max, so
/// playback never has to wait for the next chunk. Sizes are measured in spoken length.
pub fn chunks(text: &str) -> Vec<Chunk> {
    chunks_with(text, FIRST_MAX, CHUNK_MAX)
}

pub fn chunks_with(text: &str, first_max: usize, chunk_max: usize) -> Vec<Chunk> {
    chunks_impl(text, first_max, chunk_max, false)
}

/// Longest opener `chunks_natural` allows when that ends it at a sentence or clause boundary.
/// About 0.2 s more synthesis than a 30-character opener at worst (measured on the quantized model).
pub const OPENER_STRETCH: usize = 48;

/// Like `chunks`, but the opener is never cut mid-clause when a natural break is close: a first
/// sentence of up to OPENER_STRETCH is read whole, a longer one is cut after its last comma/semicolon/
/// colon within OPENER_STRETCH. Only when there is no such break does it fall back to the plain
/// opener (cut at a space within FIRST_MAX). Everything after the opener is identical to `chunks`.
pub fn chunks_natural(text: &str) -> Vec<Chunk> {
    chunks_impl(text, FIRST_MAX, CHUNK_MAX, true)
}

/// Text up to and including the last clause mark (",;:" + space, or a dash) whose spoken length is
/// within `max`, if at least FIRST_MIN long.
fn clause_head(s: &str, max: usize) -> Option<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut best = None;
    for i in 0..chars.len().saturating_sub(1) {
        let mark = matches!(chars[i], ',' | ';' | ':') && chars[i + 1] == ' ' || (chars[i] == '\u{2014}' && i > 0);
        if !mark {
            continue;
        }
        let head: String = chars[..=i].iter().collect();
        let n = spoken_len(&head);
        if n > max {
            break;
        }
        if n >= FIRST_MIN {
            best = Some(head);
        }
    }
    best
}

fn chunks_impl(text: &str, first_max: usize, chunk_max: usize, natural: bool) -> Vec<Chunk> {
    let mut queue: std::collections::VecDeque<(String, f64)> =
        sentences(text).into_iter().filter(|(s, _)| is_match(&ALNUM, s)).collect();
    let mut out: Vec<Chunk> = Vec::new();
    let mut total: usize = 0;
    while !queue.is_empty() {
        let limit = if out.is_empty() {
            first_max
        } else {
            chunk_max.min(NEXT_MIN.max((total as f64 * GROWTH) as usize))
        };
        let mut parts: Vec<String> = Vec::new();
        let mut length: usize = 0;
        let mut pause = CLAUSE_PAUSE;
        if natural && out.is_empty() {
            let (s, p) = queue[0].clone();
            let n = spoken_len(&s);
            if n > first_max && n <= OPENER_STRETCH {
                queue.pop_front();
                total += n;
                out.push(Chunk { text: s, pause: p });
                continue;
            }
            if n > OPENER_STRETCH {
                if let Some(head) = clause_head(&s, OPENER_STRETCH) {
                    let rest = strip(cslice(&s, clen(&head), clen(&s))).to_string();
                    queue[0] = (rest, p);
                    total += spoken_len(&head);
                    out.push(Chunk { text: head, pause: CLAUSE_PAUSE });
                    continue;
                }
            }
        }
        while let Some((s, p)) = queue.front().cloned() {
            let sep = if parts.is_empty() { 0 } else { 1 };
            if length + sep + spoken_len(&s) <= limit {
                length += sep + spoken_len(&s);
                parts.push(s);
                pause = p;
                queue.pop_front();
                continue;
            }
            let room = limit as isize - length as isize - sep as isize;
            if (parts.is_empty() || (out.is_empty() && length < FIRST_MIN)) && room >= 12 {
                let head = head_within(&s, room as usize);
                let rest = strip(cslice(&s, clen(&head), clen(&s))).to_string();
                parts.push(head);
                pause = CLAUSE_PAUSE;
                if !rest.is_empty() {
                    queue[0] = (rest, p);
                } else {
                    queue.pop_front();
                    pause = p;
                }
            } else if parts.is_empty() {
                // limit too small to split sensibly: take the sentence whole
                parts.push(s);
                pause = p;
                queue.pop_front();
            }
            break;
        }
        let text = parts.join(" ");
        total += spoken_len(&text);
        out.push(Chunk { text, pause });
    }
    out
}
