//! misaki: Kokoro's own English G2P (hexgrad/misaki 0.9.4, `en.G2P`, Apache-2.0), ported to Rust.
//!
//! Kokoro v1.0 was trained on misaki phonemes (lexicon based: diphthong symbols A I O W Y, ᵊ, T for
//! the flap, its own stress conventions), while kokoro-onnx feeds raw espeak IPA. This module gives the
//! model the input it was trained on: gold/silver lexicons (en-us for a*/am_* voices, en-gb for b*_),
//! misaki's number/currency/ordinal/year readings, its stress and context rules (the/a/to/in before
//! vowels), and espeak only as the fallback for unknown words, mapped to misaki symbols.
//!
//! Differences from the Python package: spaCy's tokenizer and tagger are replaced by a small rule
//! tokenizer (`tokenize`) and a context tagger that decides the part-of-speech only where the lexicon
//! needs it (heteronyms like read/live/record, a/an/the/I/that/used/in), see `tag`.

pub mod lexicon;
pub mod num;

use crate::espeak::Espeak;
use anyhow::Result;
use fancy_regex::Regex;
use lexicon::{apply_stress, is_alpha_char, stress_weight, Lexicon, CONSONANTS, NON_QUOTE_PUNCTS, PRIMARY, PUNCTS, VOWELS};
use once_cell::sync::Lazy;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct MTok {
    pub text: String,
    pub tag: String,
    pub whitespace: String,
    pub phonemes: Option<String>,
    pub is_head: bool,
    pub alias: Option<String>,
    pub stress: Option<f64>,
    pub currency: Option<String>,
    pub num_flags: String,
    pub prespace: bool,
    pub rating: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct TokenContext {
    pub future_vowel: Option<bool>,
    pub future_to: bool,
}

const SUBTOKEN_JUNKS: &str = "',-._‘’/";
const PUNCT_TAGS: [&str; 11] = [".", ",", "-LRB-", "-RRB-", "``", "\"\"", "''", ":", "$", "#", "NFP"];

fn punct_tag_phonemes(tag: &str) -> Option<&'static str> {
    match tag {
        "-LRB-" => Some("("),
        "-RRB-" => Some(")"),
        "``" => Some("\u{201c}"),
        "\"\"" | "''" => Some("\u{201d}"),
        _ => None,
    }
}

static SUBTOKEN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^['‘’]+|\p{Lu}(?=\p{Lu}\p{Ll})|(?:^-)?(?:\d?[,.]?\d)+|[-_]+|['‘’]{2,}|\p{L}*?(?:['‘’]\p{L})*?\p{Ll}(?=\p{Lu})|\p{L}+(?:['‘’]\p{L})*|[^-_\p{L}'‘’\d]|['‘’]+$").unwrap()
});

/// `regex.findall(SUBTOKEN_REGEX, word)`
pub fn subtokenize(word: &str) -> Vec<String> {
    SUBTOKEN.find_iter(word).filter_map(|m| m.ok()).map(|m| m.as_str().to_string()).filter(|s| !s.is_empty()).collect()
}

/// `merge_tokens(tokens, unk)`
fn merge_tokens(tokens: &[MTok], unk: Option<&str>) -> MTok {
    let stress: std::collections::BTreeSet<i64> = tokens.iter().filter_map(|t| t.stress).map(|s| (s * 2.0) as i64).collect();
    let currency = tokens.iter().filter_map(|t| t.currency.clone()).max();
    let phonemes = unk.map(|unk| {
        let mut p = String::new();
        for tk in tokens {
            if tk.prespace && !p.is_empty() && !p.chars().last().unwrap().is_whitespace() && tk.phonemes.as_deref().map_or(false, |x| !x.is_empty()) {
                p.push(' ');
            }
            p.push_str(tk.phonemes.as_deref().unwrap_or(unk));
        }
        p
    });
    let caseness = |t: &MTok| t.text.chars().map(|c| if c.to_lowercase().eq(std::iter::once(c)) { 1 } else { 2 }).sum::<usize>();
    let mut best = &tokens[0];
    for t in tokens {
        if caseness(t) > caseness(best) {
            best = t;
        }
    }
    let mut flags: Vec<char> = tokens.iter().flat_map(|t| t.num_flags.chars()).collect();
    flags.sort();
    flags.dedup();
    let rating = if tokens.iter().any(|t| t.rating.is_none()) { None } else { tokens.iter().filter_map(|t| t.rating).min() };
    let n = tokens.len();
    MTok {
        text: tokens[..n - 1].iter().map(|t| format!("{}{}", t.text, t.whitespace)).collect::<String>() + &tokens[n - 1].text,
        tag: best.tag.clone(),
        whitespace: tokens[n - 1].whitespace.clone(),
        phonemes,
        is_head: tokens[0].is_head,
        alias: None,
        stress: if stress.len() == 1 { Some(*stress.iter().next().unwrap() as f64 / 2.0) } else { None },
        currency,
        num_flags: flags.into_iter().collect(),
        prespace: tokens[0].prespace,
        rating,
    }
}

// ------------------------------------------------------------------ tokenizer + tagger (spaCy stand-in)

const OPEN_PUNCT: &str = "\"'“‘«([{¿¡";
const CLOSE_PUNCT: &str = "\"'”’»)]}.,;:!?…%";
const ABBREVIATIONS: [&str; 15] = ["mr.", "mrs.", "ms.", "dr.", "st.", "jr.", "sr.", "vs.", "etc.", "e.g.", "i.e.", "approx.", "inc.", "ltd.", "co."];
/// Leading-apostrophe words that keep their apostrophe ('em, 'til, '90s).
const APOS_WORDS: [&str; 6] = ["em", "til", "cause", "bout", "n", "tis"];
/// spaCy's contraction split: "that's" -> "that" + "'s", "don't" -> "do" + "n't".
const CONTRACTIONS: [&str; 7] = ["n't", "'s", "'m", "'re", "'ve", "'ll", "'d"];

fn is_currency_sym(s: &str) -> bool {
    matches!(s, "$" | "£" | "€")
}

/// Splits one whitespace-free chunk into tokens: leading/trailing punctuation and currency symbols
/// come off, words (with inner apostrophes, hyphens, dots, digits) stay whole, inner dashes, ellipses
/// and quotes are their own tokens, like spaCy's English prefix/suffix/infix rules.
fn split_chunk(chunk: &str) -> Vec<String> {
    let mut pre: Vec<String> = Vec::new();
    let mut suf: Vec<String> = Vec::new();
    let mut s: &str = chunk;
    loop {
        let Some(c) = s.chars().next() else { break };
        let rest = &s[c.len_utf8()..];
        if (OPEN_PUNCT.contains(c) || is_currency_sym(&c.to_string()) || c == '#' || c == '*' || c == '~') && !rest.is_empty() {
            // a leading apostrophe stays on contractions like 'em / 'til / '90s
            if (c == '\'' || c == '’') && !rest.contains(['\'', '’']) {
                let low = rest.trim_end_matches(|x: char| !x.is_alphanumeric()).to_lowercase();
                if APOS_WORDS.contains(&low.as_str()) || (low.len() == 3 && low.ends_with('s') && low[..2].chars().all(|d| d.is_ascii_digit())) {
                    break;
                }
            }
            pre.push(c.to_string());
            s = rest;
        } else {
            break;
        }
    }
    loop {
        let Some(c) = s.chars().last() else { break };
        let head = &s[..s.len() - c.len_utf8()];
        if head.is_empty() {
            break;
        }
        if c == '.' {
            if s.ends_with("...") && s.len() > 3 {
                suf.push("...".into());
                s = &s[..s.len() - 3];
                continue;
            }
            let low = s.to_lowercase();
            // abbreviations and dotted initialisms keep their final dot ("Dr.", "e.g.", "U.S.")
            if ABBREVIATIONS.contains(&low.as_str()) || (head.contains('.') && head.split('.').all(|p| p.chars().count() == 1 && p.chars().all(is_alpha_char))) {
                break;
            }
        }
        if (c == '\'' || c == '’') && head.ends_with(['s', 'S']) {
            break; // plural possessive: "students'"
        }
        if CLOSE_PUNCT.contains(c) || c == '*' {
            suf.push(c.to_string());
            s = head;
        } else {
            break;
        }
    }
    let mut mid: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let infix = matches!(c, '—' | '…' | '“' | '”' | '"' | '(' | ')' | ';' | '!' | '?')
            || (c == '-' && i + 1 < chars.len() && chars[i + 1] == '-');
        if infix && !(cur.is_empty() && mid.is_empty() && i == 0 && chars.len() == 1) {
            if !cur.is_empty() {
                mid.push(std::mem::take(&mut cur));
            }
            if c == '-' {
                mid.push("--".into());
                i += 2;
                continue;
            }
            mid.push(c.to_string());
        } else {
            cur.push(c);
        }
        i += 1;
    }
    if !cur.is_empty() {
        mid.push(cur);
    }
    if let Some(last) = mid.last().cloned() {
        let low = last.to_lowercase().replace('’', "'");
        for c in CONTRACTIONS {
            if low.len() > c.len() && low.ends_with(c) {
                let cut = last.char_indices().rev().nth(c.chars().count() - 1).unwrap().0;
                let head = &last[..cut];
                if head.chars().all(is_alpha_char) {
                    mid.pop();
                    mid.push(head.to_string());
                    mid.push(last[cut..].to_string());
                }
                break;
            }
        }
    }
    pre.into_iter().chain(mid).chain(suf.into_iter().rev()).collect()
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

const DT: [&str; 17] = ["the", "a", "an", "this", "these", "those", "every", "each", "some", "any", "no", "another", "either", "neither", "all", "both", "such"];
const PRPS: [&str; 7] = ["my", "your", "his", "its", "our", "their", "her"];
const IN: [&str; 40] = [
    "in", "on", "at", "of", "for", "with", "by", "from", "about", "into", "over", "under", "after", "before", "between",
    "through", "during", "without", "within", "against", "among", "across", "behind", "beyond", "near", "since",
    "until", "upon", "via", "per", "than", "as", "if", "because", "while", "whether", "though", "although", "unless", "vs",
];
const PRP: [&str; 12] = ["i", "you", "he", "she", "it", "we", "they", "me", "him", "us", "them", "one"];
const MD: [&str; 9] = ["can", "could", "will", "would", "shall", "should", "may", "might", "must"];
const TO_VERB: [&str; 34] = [
    "n't", "'ll", "'d", "then", "also", "just", "to", "can", "could", "will", "would", "shall", "should", "may", "might", "must", "do", "does", "did", "don't",
    "doesn't", "didn't", "won't", "wouldn't", "can't", "couldn't", "shouldn't", "let's", "please", "i'll", "we'll",
    "you'll", "they'll", "cannot",
];
const AUX_PERFECT: [&str; 24] = [
    "'s", "'re", "'m", "'ve",
    "have", "has", "had", "having", "i've", "we've", "you've", "they've", "was", "were", "been", "be", "being", "is",
    "are", "am", "get", "got", "gets", "it's",
];
const VERB_PARTICLE: [&str; 16] = ["come", "came", "log", "logged", "sign", "signed", "check", "checked", "plug", "plugged", "give", "gave", "fill", "filled", "turn", "turned"];

fn is_punct_text(t: &str) -> bool {
    !t.is_empty() && t.chars().all(|c| !c.is_alphanumeric())
}

/// Part-of-speech tags (Penn Treebank, like spaCy's `tag_`) for the tokens, by rule.
fn tag(tokens: &mut [MTok]) {
    let n = tokens.len();
    let mut quote_open = false;
    let attached: Vec<bool> = (0..n).map(|i| i > 0 && tokens[i - 1].whitespace.is_empty()).collect();
    let spaced_after: Vec<bool> = (0..n).map(|i| !tokens[i].whitespace.is_empty() || i + 1 == n).collect();
    let texts: Vec<String> = tokens.iter().map(|t| t.text.clone()).collect();
    let lows: Vec<String> = texts.iter().map(|t| lower(t)).collect();
    let mut sentence_start = true;
    for i in 0..n {
        let t = texts[i].as_str();
        let l = lows[i].as_str();
        let prev = if i > 0 { lows[i - 1].as_str() } else { "" };
        let next = if i + 1 < n { lows[i + 1].as_str() } else { "" };
        let prev_tag = if i > 0 { tokens[i - 1].tag.clone() } else { String::new() };
        let prev_nounish = matches!(prev_tag.as_str(), "NN" | "NNS" | "NNP" | "PRP");
        let next_det = DT.contains(&next) || PRPS.contains(&next);
        let be_prev = matches!(prev, "is" | "are" | "was" | "were" | "be" | "been" | "being" | "am" | "'s" | "'re" | "'m" | "so" | "very" | "too" | "it's");
        let tg: String = if is_punct_text(t) {
            match t {
                "." | "!" | "?" | "..." | "…" | "?!" | "!?" => ".".into(),
                "," => ",".into(),
                ";" | ":" | "-" | "–" | "—" | "--" => ":".into(),
                "(" | "[" | "{" => "-LRB-".into(),
                ")" | "]" | "}" => "-RRB-".into(),
                "“" | "‘" => "``".into(),
                "”" | "’" => "''".into(),
                "\"" | "'" => {
                    // attached to the word before and free after: closing; else opening; else alternate
                    quote_open = if attached[i] && (spaced_after[i] || is_punct_text(next)) {
                        false
                    } else if !attached[i] && !spaced_after[i] {
                        true
                    } else {
                        !quote_open
                    };
                    if quote_open { "``".into() } else { "''".into() }
                }
                "=" | "+" | "<" | ">" | "^" | "/" | "\\" | "@" | "×" | "÷" => "SYM".into(),
                "$" | "£" | "€" => "$".into(),
                "#" => "#".into(),
                "%" => "NN".into(),
                "&" => "CC".into(),
                _ => "NFP".into(),
            }
        } else if t.chars().next().map_or(false, |c| c.is_ascii_digit()) || (t.starts_with('-') && t[1..].starts_with(|c: char| c.is_ascii_digit())) {
            "CD".into()
        } else if t.contains('@') || (t.contains('.') && !t.ends_with('.') && t.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'))
            && t.split('.').last().map_or(false, |p| p.chars().all(|c| c.is_ascii_lowercase()) && p.len() >= 2))
        {
            "ADD".into() // emails, domains: "github.com" -> "github dot com"
        } else if matches!(l, "hundred" | "thousand" | "million" | "billion" | "trillion") {
            "CD".into() // spaCy: "$4.2 million" -> the currency goes on "million" ("four point two million dollars")
        } else if l == "to" {
            "TO".into()
        } else if CONTRACTIONS.contains(&l.replace('’', "'").as_str()) && attached[i] {
            match l.replace('’', "'").as_str() {
                "n't" => "RB".into(),
                "'ll" | "'d" => "MD".into(),
                "'s" => if PRP.contains(&prev) || matches!(prev, "that" | "this" | "what" | "there" | "here" | "who" | "where" | "how" | "it" | "let") { "VBZ".into() } else { "POS".into() },
                _ => "VBP".into(),
            }
        } else if l == "i" && t == "I" {
            "PRP".into()
        } else if l == "that" {
            // determiner/demonstrative ("that is", "that one") vs complementizer/relative ("said that")
            let after_verbish = matches!(prev, "said" | "says" | "say" | "think" | "thought" | "know" | "knew" | "believe" | "so" | "such" | "means" | "mean" | "sure" | "fact" | "hope" | "show" | "shows" | "ensure" | "make");
            let next_is_clause = PRP.contains(&next) || DT.contains(&next) || PRPS.contains(&next);
            if sentence_start || i == 0 || matches!(prev, "is" | "was" | "like" | "do" | "did" | "all") || matches!(next, "is" | "was" | "'s" | "will" | "would" | "one" | "") || is_punct_text(next) {
                "DT".into()
            } else if after_verbish || next_is_clause || (prev_nounish && prev_tag != "PRP") {
                "IN".into()
            } else {
                "DT".into()
            }
        } else if DT.contains(&l) {
            "DT".into()
        } else if PRPS.contains(&l) {
            "PRP$".into()
        } else if l == "in" {
            if next.is_empty() || is_punct_text(next) || VERB_PARTICLE.contains(&prev) { "RP".into() } else { "IN".into() }
        } else if l == "by" {
            if next.is_empty() || is_punct_text(next) { "RB".into() } else { "IN".into() }
        } else if IN.contains(&l) || l == "vs." {
            "IN".into()
        } else if PRP.contains(&l) {
            "PRP".into()
        } else if MD.contains(&l) {
            "MD".into()
        } else if matches!(l, "and" | "or" | "but" | "nor") {
            "CC".into()
        } else if l == "used" {
            if AUX_PERFECT.contains(&prev) { "VBN".into() } else { "VBD".into() }
        } else if t.chars().count() > 1 && t.chars().all(|c| !c.is_lowercase()) && t.chars().any(|c| c.is_uppercase()) {
            "NNP".into() // acronyms
        } else if !sentence_start && t.chars().next().map_or(false, |c| c.is_uppercase()) {
            "NNP".into()
        } else if TO_VERB.contains(&prev) {
            "VB".into()
        } else if prev_tag == "POS" {
            "NN".into()
        } else if AUX_PERFECT.contains(&prev) || be_prev {
            if l.ends_with("ing") {
                "VBG".into()
            } else if be_prev && !l.ends_with("ed") && !l.ends_with("en") && !matches!(l, "read" | "used" | "made" | "done" | "set" | "put" | "built" | "sent" | "left" | "found" | "told" | "paid" | "won" | "shut" | "cut" | "hit" | "lost" | "kept" | "held") {
                "JJ".into()
            } else {
                "VBN".into()
            }
        } else if matches!(prev, "both" | "all") && i >= 2 && matches!(lows[i - 2].as_str(), "we" | "they" | "you") {
            "VBP".into()
        } else if matches!(prev, "both" | "all") && (i < 2 || !DT.contains(&lows[i - 2].as_str())) && !l.ends_with('s') && !sentence_start {
            "VBP".into()
        } else if (sentence_start || matches!(prev, "and" | "or" | "then" | "please")) && next_det {
            "VB".into()
        } else if prev_nounish && next_det && prev_tag != "PRP" {
            if l.ends_with('s') { "VBZ".into() } else { "VBD".into() }
        } else if prev_tag == "POS" || prev_tag == "CD" {
            "NN".into()
        } else if DT.contains(&prev) || PRPS.contains(&prev) || prev.chars().next().map_or(false, |c| c.is_ascii_digit()) {
            if l.ends_with("ly") { "RB".into() } else { "NN".into() }
        } else if matches!(prev, "i" | "you" | "we" | "they") {
            if l.ends_with("ed") { "VBD".into() } else { "VBP".into() }
        } else if matches!(prev, "he" | "she" | "it" | "who" | "which") {
            if l.ends_with('s') { "VBZ".into() } else { "VBD".into() }
        } else if l.ends_with("ly") {
            "RB".into()
        } else if l.ends_with("ing") {
            "VBG".into()
        } else if l.ends_with("ed") {
            "VBD".into()
        } else {
            "NN".into()
        };
        sentence_start = matches!(tg.as_str(), "." | ":") || (sentence_start && matches!(tg.as_str(), "``" | "-LRB-"));
        tokens[i].tag = tg;
    }
}

/// Text -> tokens with trailing whitespace and tags.
pub fn tokenize(text: &str) -> Vec<MTok> {
    let mut out: Vec<MTok> = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let start = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
        rest = &rest[start..];
        if rest.is_empty() {
            break;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let chunk = &rest[..end];
        rest = &rest[end..];
        let parts = split_chunk(chunk);
        let last = parts.len().saturating_sub(1);
        for (i, p) in parts.into_iter().enumerate() {
            out.push(MTok {
                text: p,
                whitespace: if i == last && !rest.is_empty() { " ".into() } else { String::new() },
                is_head: true,
                ..Default::default()
            });
        }
    }
    // "No. 7": the dot stays on "No" (number abbreviation) only before a number
    let mut i = 0;
    while i + 2 < out.len() {
        if out[i].text.eq_ignore_ascii_case("no") && out[i].whitespace.is_empty() && out[i + 1].text == "." && out[i + 2].text.starts_with(|c: char| c.is_ascii_digit()) {
            let dot = out.remove(i + 1);
            out[i].text.push('.');
            out[i].whitespace = dot.whitespace;
        }
        i += 1;
    }
    tag(&mut out);
    out
}

// ------------------------------------------------------------------ G2P

enum Word {
    One(MTok),
    Many(Vec<MTok>),
}

/// `G2P.retokenize`
fn retokenize(tokens: Vec<MTok>) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut currency: Option<String> = None;
    let n = tokens.len();
    for i in 0..n {
        let token = &tokens[i];
        let mut tks: Vec<MTok> = if token.alias.is_none() && token.phonemes.is_none() {
            subtokenize(&token.text)
                .into_iter()
                .map(|t| MTok {
                    text: t,
                    tag: token.tag.clone(),
                    whitespace: String::new(),
                    phonemes: None,
                    is_head: true,
                    alias: None,
                    stress: token.stress,
                    currency: None,
                    num_flags: token.num_flags.clone(),
                    prespace: false,
                    rating: None,
                })
                .collect()
        } else {
            vec![token.clone()]
        };
        if tks.is_empty() {
            continue;
        }
        tks.last_mut().unwrap().whitespace = token.whitespace.clone();
        let m = tks.len();
        for j in 0..m {
            let (prev_last, next_first) = (
                if j > 0 { tks[j - 1].text.chars().last() } else { None },
                if j + 1 < m { tks[j + 1].text.chars().next() } else { None },
            );
            let tk = &mut tks[j];
            if tk.alias.is_some() || tk.phonemes.is_some() {
            } else if tk.tag == "$" && lexicon::currency_units(&tk.text).is_some() {
                currency = Some(tk.text.clone());
                tk.phonemes = Some(String::new());
                tk.rating = Some(4);
            } else if tk.tag == ":" && (tk.text == "-" || tk.text == "–") {
                tk.phonemes = Some("—".into());
                tk.rating = Some(3);
            } else if PUNCT_TAGS.contains(&tk.tag.as_str()) && !tk.text.chars().all(|c| c.to_lowercase().all(|l| l.is_ascii_lowercase())) {
                tk.phonemes = Some(match punct_tag_phonemes(&tk.tag) {
                    Some(p) => p.into(),
                    None => tk.text.chars().filter(|c| PUNCTS.contains(*c)).collect(),
                });
                tk.rating = Some(4);
            } else if currency.is_some() {
                if tk.tag != "CD" {
                    currency = None;
                } else if j + 1 == m && (i + 1 == n || tokens[i + 1].tag != "CD") {
                    tk.currency = currency.clone();
                }
            } else if j > 0 && j + 1 < m && tk.text == "2" {
                if let (Some(a), Some(b)) = (prev_last, next_first) {
                    if is_alpha_char(a) && is_alpha_char(b) {
                        tk.alias = Some("to".into());
                    }
                }
            }
            let tk = tks[j].clone();
            if tk.alias.is_some() || tk.phonemes.is_some() {
                words.push(Word::One(tk));
            } else if let Some(Word::Many(last)) = words.last_mut() {
                if last.last().unwrap().whitespace.is_empty() {
                    let mut tk = tk;
                    tk.is_head = false;
                    last.push(tk);
                } else if tk.whitespace.is_empty() {
                    words.push(Word::Many(vec![tk]));
                } else {
                    words.push(Word::One(tk));
                }
            } else if tk.whitespace.is_empty() {
                words.push(Word::Many(vec![tk]));
            } else {
                words.push(Word::One(tk));
            }
        }
    }
    words
        .into_iter()
        .map(|w| match w {
            Word::Many(mut v) if v.len() == 1 => Word::One(v.pop().unwrap()),
            w => w,
        })
        .collect()
}

/// `G2P.token_context`
fn token_context(ctx: &TokenContext, ps: Option<&str>, token: &MTok) -> TokenContext {
    let mut vowel = ctx.future_vowel;
    if let Some(ps) = ps.filter(|p| !p.is_empty()) {
        for c in ps.chars() {
            if VOWELS.contains(c) || CONSONANTS.contains(c) || NON_QUOTE_PUNCTS.contains(c) {
                vowel = if NON_QUOTE_PUNCTS.contains(c) { None } else { Some(VOWELS.contains(c)) };
                break;
            }
        }
    }
    let future_to = matches!(token.text.as_str(), "to" | "To") || (token.text == "TO" && (token.tag == "TO" || token.tag == "IN"));
    TokenContext { future_vowel: vowel, future_to }
}

/// `G2P.resolve_tokens`
fn resolve_tokens(tokens: &mut [MTok]) {
    let n = tokens.len();
    let text = tokens[..n - 1].iter().map(|t| format!("{}{}", t.text, t.whitespace)).collect::<String>() + &tokens[n - 1].text;
    let classes: std::collections::HashSet<u8> = text
        .chars()
        .filter(|c| !SUBTOKEN_JUNKS.contains(*c))
        .map(|c| if is_alpha_char(c) { 0 } else if c.is_ascii_digit() { 1 } else { 2 })
        .collect();
    let prespace = text.contains(' ') || text.contains('/') || classes.len() > 1;
    for i in 0..n {
        let tk = &mut tokens[i];
        if tk.phonemes.is_none() {
            if i == n - 1 && NON_QUOTE_PUNCTS.contains(tk.text.as_str()) && tk.text.chars().count() == 1 {
                tk.phonemes = Some(tk.text.clone());
                tk.rating = Some(3);
            } else if tk.text.chars().all(|c| SUBTOKEN_JUNKS.contains(c)) {
                tk.phonemes = Some(String::new());
                tk.rating = Some(3);
            }
        } else if i > 0 {
            tk.prespace = prespace;
        }
    }
    if prespace {
        return;
    }
    let mut indices: Vec<(bool, usize, usize)> = tokens
        .iter()
        .enumerate()
        .filter(|(_, t)| t.phonemes.as_deref().map_or(false, |p| !p.is_empty()))
        .map(|(i, t)| (t.phonemes.as_deref().unwrap().contains(PRIMARY), stress_weight(t.phonemes.as_deref().unwrap()), i))
        .collect();
    if indices.len() == 2 && tokens[indices[0].2].text.chars().count() == 1 {
        let i = indices[1].2;
        tokens[i].phonemes = apply_stress(tokens[i].phonemes.take(), Some(-0.5));
        return;
    }
    if indices.len() < 2 || indices.iter().filter(|x| x.0).count() <= (indices.len() + 1) / 2 {
        return;
    }
    indices.sort();
    let half = indices.len() / 2;
    for &(_, _, i) in &indices[..half] {
        tokens[i].phonemes = apply_stress(tokens[i].phonemes.take(), Some(-0.5));
    }
}

/// espeak-ng fallback for words the lexicon doesn't know (`misaki.espeak.EspeakFallback`).
fn espeak_fallback(es: &Espeak, text: &str, british: bool) -> (Option<String>, Option<i32>) {
    let lang = if british { "en-gb" } else { "en-us" };
    let ps = match crate::phonemizer::phonemize_lines(es, &[text], lang, true) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("espeak fallback failed: {e:#}");
            return (None, None);
        }
    };
    let Some(first) = ps.into_iter().next() else { return (None, None) };
    let mut ps = crate::pyre::strip(&first).to_string();
    const E2M: [(&str, &str); 20] = [
        ("ʔˌn\u{329}", "ʔn"),
        ("ʔn\u{329}", "ʔn"),
        ("a^ɪ", "I"),
        ("a^ʊ", "W"),
        ("d^ʒ", "ʤ"),
        ("e^ɪ", "A"),
        ("t^ʃ", "ʧ"),
        ("ɔ^ɪ", "Y"),
        ("ə^l", "ᵊl"),
        ("ʲo", "jo"),
        ("ʲə", "jə"),
        ("e", "A"),
        ("ʲ", ""),
        ("ɚ", "əɹ"),
        ("r", "ɹ"),
        ("x", "k"),
        ("ç", "k"),
        ("ɐ", "ə"),
        ("ɬ", "l"),
        ("\u{303}", ""),
    ];
    for (old, new) in E2M {
        ps = ps.replace(old, new);
    }
    // re.sub(r'(\S)\u0329', r'ᵊ\1', ps).replace(chr(809), '')
    let mut out = String::new();
    let chars: Vec<char> = ps.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i + 1] == '\u{329}' && !chars[i].is_whitespace() {
            out.push('ᵊ');
            out.push(chars[i]);
            i += 2;
            continue;
        }
        if chars[i] != '\u{329}' {
            out.push(chars[i]);
        }
        i += 1;
    }
    let mut ps = out;
    if british {
        ps = ps.replace("e^ə", "ɛː").replace("iə", "ɪə").replace("ə^ʊ", "Q");
    } else {
        ps = ps.replace("o^ʊ", "O").replace("ɜːɹ", "ɜɹ").replace("ɜː", "ɜɹ").replace("ɪə", "iə").replace('ː', "");
    }
    ps = ps.replace('o', "ɔ").replace('ɾ', "T").replace('ʔ', "t");
    (Some(ps.replace('^', "")), Some(2))
}

pub struct G2p {
    us: Lexicon,
    gb: Lexicon,
}

impl G2p {
    pub fn load(dir: &Path) -> Result<G2p> {
        Ok(G2p { us: Lexicon::load(dir, false)?, gb: Lexicon::load(dir, true)? })
    }

    /// misaki `G2P(text)` tokens -> Kokoro phoneme string (`KPipeline.tokens_to_ps`), unk = ''.
    pub fn phonemize(&self, text: &str, british: bool, es: &Espeak) -> Result<String> {
        let lex = if british { &self.gb } else { &self.us };
        let text = text.trim_start();
        let tokens = retokenize(tokenize(text));
        let mut words = tokens;
        let mut ctx = TokenContext::default();
        for wi in (0..words.len()).rev() {
            match &mut words[wi] {
                Word::One(w) => {
                    if w.phonemes.is_none() {
                        let (p, r) = lex.call(w, &ctx);
                        w.phonemes = p;
                        w.rating = r;
                    }
                    if w.phonemes.is_none() {
                        let (p, r) = espeak_fallback(es, &w.text, british);
                        w.phonemes = p;
                        w.rating = r;
                    }
                    ctx = token_context(&ctx, w.phonemes.as_deref(), w);
                }
                Word::Many(w) => {
                    let (mut left, mut right) = (0usize, w.len());
                    let mut should_fallback = false;
                    while left < right {
                        let tk = if w[left..right].iter().any(|t| t.alias.is_some() || t.phonemes.is_some()) {
                            None
                        } else {
                            Some(merge_tokens(&w[left..right], None))
                        };
                        let (ps, rating) = match &tk {
                            None => (None, None),
                            Some(tk) => lex.call(tk, &ctx),
                        };
                        if let Some(ps) = ps {
                            w[left].phonemes = Some(ps.clone());
                            w[left].rating = rating;
                            for x in &mut w[left + 1..right] {
                                x.phonemes = Some(String::new());
                                x.rating = rating;
                            }
                            ctx = token_context(&ctx, Some(&ps), tk.as_ref().unwrap());
                            right = left;
                            left = 0;
                        } else if left + 1 < right {
                            left += 1;
                        } else {
                            right -= 1;
                            let tk = &mut w[right];
                            if tk.phonemes.is_none() {
                                if tk.text.chars().all(|c| SUBTOKEN_JUNKS.contains(c)) {
                                    tk.phonemes = Some(String::new());
                                    tk.rating = Some(3);
                                } else {
                                    should_fallback = true;
                                    break;
                                }
                            }
                            left = 0;
                        }
                    }
                    if should_fallback {
                        let tk = merge_tokens(w, None);
                        let (p, r) = espeak_fallback(es, &tk.text, british);
                        w[0].phonemes = p;
                        w[0].rating = r;
                        for x in &mut w[1..] {
                            x.phonemes = Some(String::new());
                            x.rating = r;
                        }
                    } else {
                        resolve_tokens(w);
                    }
                }
            }
        }
        let merged: Vec<MTok> = words
            .into_iter()
            .map(|w| match w {
                Word::One(t) => t,
                Word::Many(v) => merge_tokens(&v, Some("")),
            })
            .collect();
        let mut ps = String::new();
        for t in &merged {
            let p = t.phonemes.as_deref().unwrap_or("").replace('ɾ', "T").replace('ʔ', "t");
            ps.push_str(&p);
            if !t.whitespace.is_empty() {
                ps.push(' ');
            }
        }
        Ok(crate::pyre::strip(&ps).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtokens() {
        assert_eq!(subtokenize("well-known"), vec!["well", "-", "known"]);
        assert_eq!(subtokenize("1,299.99"), vec!["1,299.99"]);
        assert_eq!(subtokenize("iPhone"), vec!["i", "Phone"]);
        assert_eq!(subtokenize("don't"), vec!["don't"]);
        assert_eq!(subtokenize("8.5%"), vec!["8.5", "%"]);
    }

    #[test]
    fn tokens() {
        let t: Vec<String> = tokenize("Hi, Dr. Smith: it's $1,299.99 (really)!").into_iter().map(|t| t.text).collect();
        assert_eq!(t, vec!["Hi", ",", "Dr.", "Smith", ":", "it", "'s", "$", "1,299.99", "(", "really", ")", "!"]);
    }
}
