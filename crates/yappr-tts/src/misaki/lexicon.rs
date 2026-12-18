//! misaki's English `Lexicon` (misaki 0.9.4 en.py, Apache-2.0), over memory-mapped gold/silver files
//! (see tools/build_lexicon.py). Method names and logic follow the Python one to one.

use super::num;
use super::{MTok, TokenContext};
use anyhow::{bail, Context, Result};
use memmap2::Mmap;
use std::path::Path;

pub const PRIMARY: char = 'ˈ';
pub const SECONDARY: char = 'ˌ';
pub const VOWELS: &str = "AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ";
pub const CONSONANTS: &str = "bdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθ";
const US_TAUS: &str = "AIOWYiuæɑəɛɪɹʊʌ";
pub const PUNCTS: &str = ";:,.!?—…\"“”";
pub const NON_QUOTE_PUNCTS: &str = ";:,.!?—…";
const ORDINALS: [&str; 4] = ["st", "nd", "rd", "th"];

pub fn currency_units(c: &str) -> Option<(&'static str, &'static str)> {
    match c {
        "$" => Some(("dollar", "cent")),
        "£" => Some(("pound", "pence")),
        "€" => Some(("euro", "cent")),
        _ => None,
    }
}

fn symbol(w: &str) -> Option<&'static str> {
    match w {
        "%" => Some("percent"),
        "&" => Some("and"),
        "+" => Some("plus"),
        "@" => Some("at"),
        _ => None,
    }
}

fn add_symbol(w: &str) -> Option<&'static str> {
    match w {
        "." => Some("dot"),
        "/" => Some("slash"),
        _ => None,
    }
}

// ------------------------------------------------------------------ str helpers (Python semantics)

pub fn is_alpha_char(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    static L: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| regex::Regex::new(r"^\p{L}$").unwrap());
    let mut b = [0u8; 4];
    L.is_match(c.encode_utf8(&mut b))
}

/// `str.isalpha()`
pub fn isalpha(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_alpha_char)
}

pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

pub fn upper(s: &str) -> String {
    s.to_uppercase()
}

/// `str.capitalize()`
pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
        None => String::new(),
    }
}

/// `re.match(r'^[0-9]+$', text)`
pub fn is_digit(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn last_char(s: &str) -> Option<char> {
    s.chars().last()
}

fn drop_last(s: &str, n: usize) -> &str {
    let mut it = s.char_indices().rev();
    let mut cut = s.len();
    for _ in 0..n {
        match it.next() {
            Some((i, _)) => cut = i,
            None => return "",
        }
    }
    &s[..cut]
}

// ------------------------------------------------------------------ stress

pub fn apply_stress(ps: Option<String>, stress: Option<f64>) -> Option<String> {
    let ps = ps?;
    let Some(stress) = stress else { return Some(ps) };
    let has = |c: char| ps.contains(c);
    let no_stress = !has(PRIMARY) && !has(SECONDARY);
    let no_vowel = !ps.chars().any(|c| VOWELS.contains(c));
    let restress = |mark: char| -> String {
        // the mark goes right before the first vowel
        let mut out = String::new();
        let mut done = false;
        for c in ps.chars() {
            if !done && VOWELS.contains(c) {
                out.push(mark);
                done = true;
            }
            out.push(c);
        }
        out
    };
    Some(if stress < -1.0 {
        ps.replace(PRIMARY, "").replace(SECONDARY, "")
    } else if stress == -1.0 || ((stress == 0.0 || stress == -0.5) && has(PRIMARY)) {
        ps.replace(SECONDARY, "").replace(PRIMARY, &SECONDARY.to_string())
    } else if (stress == 0.0 || stress == 0.5 || stress == 1.0) && no_stress {
        if no_vowel {
            ps
        } else {
            restress(SECONDARY)
        }
    } else if stress >= 1.0 && !has(PRIMARY) && has(SECONDARY) {
        ps.replace(SECONDARY, &PRIMARY.to_string())
    } else if stress > 1.0 && no_stress {
        if no_vowel {
            ps
        } else {
            restress(PRIMARY)
        }
    } else {
        ps
    })
}

pub fn stress_weight(ps: &str) -> usize {
    ps.chars().map(|c| if "AIOQWYʤʧ".contains(c) { 2 } else { 1 }).sum()
}

// ------------------------------------------------------------------ mapped dictionary

pub enum Val<'a> {
    Str(&'a str),
    None,
    Dict(Vec<(&'a str, Option<&'a str>)>),
}

pub struct LexFile {
    map: Mmap,
    count: usize,
}

impl LexFile {
    pub fn open(path: &Path) -> Result<LexFile> {
        let f = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
        let map = unsafe { Mmap::map(&f)? };
        if map.len() < 12 || &map[..8] != b"YLEX1\0\0\0" {
            bail!("{} is not a lexicon file", path.display());
        }
        let count = u32::from_le_bytes(map[8..12].try_into().unwrap()) as usize;
        if map.len() < 12 + 4 * (count + 1) {
            bail!("{} is truncated", path.display());
        }
        Ok(LexFile { map, count })
    }

    fn off(&self, i: usize) -> usize {
        let p = 12 + 4 * i;
        u32::from_le_bytes(self.map[p..p + 4].try_into().unwrap()) as usize
    }

    fn entry(&self, i: usize) -> (&[u8], &[u8]) {
        let base = 12 + 4 * (self.count + 1);
        let e = &self.map[base + self.off(i)..base + self.off(i + 1)];
        let z = e.iter().position(|b| *b == 0).unwrap_or(e.len());
        (&e[..z], &e[(z + 1).min(e.len())..])
    }

    pub fn get(&self, key: &str) -> Option<Val<'_>> {
        let k = key.as_bytes();
        let (mut lo, mut hi) = (0usize, self.count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let (mk, v) = self.entry(mid);
            match mk.cmp(k) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Some(decode(v)),
            }
        }
        None
    }

    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

fn decode(v: &[u8]) -> Val<'_> {
    if v == [5] {
        return Val::None;
    }
    if v.first() == Some(&1) {
        let mut out = Vec::new();
        for part in v[1..].split(|b| *b == 3).filter(|p| !p.is_empty()) {
            let s = part.iter().position(|b| *b == 2).unwrap_or(part.len());
            let tag = std::str::from_utf8(&part[..s]).unwrap_or("");
            let ps = &part[(s + 1).min(part.len())..];
            out.push((tag, if ps == [4] { None } else { std::str::from_utf8(ps).ok() }));
        }
        return Val::Dict(out);
    }
    Val::Str(std::str::from_utf8(v).unwrap_or(""))
}

/// `golds.get(key)` resolved to a plain string (dict -> the caller handles tags).
fn as_plain(v: Option<Val<'_>>) -> Option<String> {
    match v {
        Some(Val::Str(s)) => Some(s.to_string()),
        Some(Val::Dict(d)) => d.iter().find(|(t, _)| *t == "DEFAULT").and_then(|(_, p)| p.map(|s| s.to_string())),
        _ => None,
    }
}

// ------------------------------------------------------------------ Lexicon

pub struct Lexicon {
    pub british: bool,
    golds: LexFile,
    silvers: LexFile,
}

type R = (Option<String>, Option<i32>);

pub fn get_parent_tag(tag: Option<&str>) -> Option<String> {
    let t = tag?;
    Some(if t.starts_with("VB") {
        "VERB".into()
    } else if t.starts_with("NN") {
        "NOUN".into()
    } else if t.starts_with("ADV") || t.starts_with("RB") {
        "ADV".into()
    } else if t.starts_with("ADJ") || t.starts_with("JJ") {
        "ADJ".into()
    } else {
        t.into()
    })
}

impl Lexicon {
    pub fn load(dir: &Path, british: bool) -> Result<Lexicon> {
        let p = if british { "gb" } else { "us" };
        Ok(Lexicon {
            british,
            golds: LexFile::open(&dir.join(format!("{p}_gold.lex")))?,
            silvers: LexFile::open(&dir.join(format!("{p}_silver.lex")))?,
        })
    }

    pub fn gold_plain(&self, k: &str) -> Option<String> {
        as_plain(self.golds.get(k))
    }

    fn gold_tagged(&self, k: &str, tag: &str) -> Option<String> {
        match self.golds.get(k) {
            Some(Val::Dict(d)) => d.iter().find(|(t, _)| *t == tag).and_then(|(_, p)| p.map(|s| s.to_string())),
            Some(Val::Str(s)) => Some(s.to_string()),
            _ => None,
        }
    }

    pub fn get_nnp(&self, word: &str) -> R {
        let mut ps = String::new();
        for c in word.chars().filter(|c| is_alpha_char(*c)) {
            match self.golds.get(&upper(&c.to_string())) {
                Some(Val::Str(s)) => ps.push_str(s),
                _ => return (None, None),
            }
        }
        let ps = apply_stress(Some(ps), Some(0.0)).unwrap();
        // ps.rsplit(SECONDARY, 1) joined with PRIMARY: the last secondary stress becomes primary
        let ps = match ps.rfind(SECONDARY) {
            Some(i) => format!("{}{}{}", &ps[..i], PRIMARY, &ps[i + SECONDARY.len_utf8()..]),
            None => ps,
        };
        (Some(ps), Some(3))
    }

    pub fn get_special_case(&self, word: &str, tag: &str, stress: Option<f64>, ctx: &TokenContext) -> R {
        if tag == "ADD" {
            if let Some(w) = add_symbol(word) {
                return self.lookup(w, None, Some(-0.5), Some(ctx));
            }
        }
        if let Some(w) = symbol(word) {
            return self.lookup(w, None, None, Some(ctx));
        }
        let stripped = word.trim_matches('.');
        if stripped.contains('.')
            && isalpha(&word.replace('.', ""))
            && word.split('.').map(|p| p.chars().count()).max().unwrap_or(0) < 3
        {
            return self.get_nnp(word);
        }
        match word {
            "a" | "A" => return (Some(if tag == "DT" { "ɐ".into() } else { "ˈA".into() }), Some(4)),
            "am" | "Am" | "AM" => {
                if tag.starts_with("NN") {
                    return self.get_nnp(word);
                } else if ctx.future_vowel.is_none() || word != "am" || stress.map_or(false, |s| s > 0.0) {
                    return (self.gold_plain("am"), Some(4));
                }
                return (Some("ɐm".into()), Some(4));
            }
            "an" | "An" | "AN" => {
                if word == "AN" && tag.starts_with("NN") {
                    return self.get_nnp(word);
                }
                return (Some("ɐn".into()), Some(4));
            }
            _ => {}
        }
        if word == "I" && tag == "PRP" {
            return (Some(format!("{SECONDARY}I")), Some(4));
        }
        if matches!(word, "by" | "By" | "BY") && get_parent_tag(Some(tag)).as_deref() == Some("ADV") {
            return (Some("bˈI".into()), Some(4));
        }
        if matches!(word, "to" | "To") || (word == "TO" && (tag == "TO" || tag == "IN")) {
            return (
                match ctx.future_vowel {
                    None => self.gold_plain("to"),
                    Some(false) => Some("tə".into()),
                    Some(true) => Some("tʊ".into()),
                },
                Some(4),
            );
        }
        if matches!(word, "in" | "In") || (word == "IN" && tag != "NNP") {
            let s = if ctx.future_vowel.is_none() || tag != "IN" { PRIMARY.to_string() } else { String::new() };
            return (Some(s + "ɪn"), Some(4));
        }
        if matches!(word, "the" | "The") || (word == "THE" && tag == "DT") {
            return (Some(if ctx.future_vowel == Some(true) { "ði".into() } else { "ðə".into() }), Some(4));
        }
        if tag == "IN" && (word.eq_ignore_ascii_case("vs") || word.eq_ignore_ascii_case("vs.")) {
            return self.lookup("versus", None, None, Some(ctx));
        }
        if matches!(word, "used" | "Used" | "USED") {
            if (tag == "VBD" || tag == "JJ") && ctx.future_to {
                return (self.gold_tagged("used", "VBD"), Some(4));
            }
            return (self.gold_tagged("used", "DEFAULT"), Some(4));
        }
        (None, None)
    }

    pub fn is_known(&self, word: &str, _tag: Option<&str>) -> bool {
        if self.golds.contains(word) || symbol(word).is_some() || self.silvers.contains(word) {
            return true;
        }
        if !isalpha(word) || !word.chars().all(|c| c == '\'' || c == '-' || c.is_ascii_alphabetic()) {
            return false;
        }
        if word.chars().count() == 1 {
            return true;
        }
        if word == upper(word) && self.golds.contains(&lower(word)) {
            return true;
        }
        let rest: String = word.chars().skip(1).collect();
        rest == upper(&rest)
    }

    pub fn lookup(&self, word: &str, tag: Option<&str>, stress: Option<f64>, ctx: Option<&TokenContext>) -> R {
        let mut word = word.to_string();
        let mut is_nnp = false;
        if word == upper(&word) && !self.golds.contains(&word) {
            word = lower(&word);
            is_nnp = tag == Some("NNP");
        }
        let mut rating = 4;
        let mut v = self.golds.get(&word);
        if v.is_none() || matches!(v, Some(Val::None)) {
            if !is_nnp {
                v = self.silvers.get(&word);
                rating = 3;
            }
        }
        let ps: Option<String> = match v {
            Some(Val::Str(s)) => Some(s.to_string()),
            Some(Val::None) | None => None,
            Some(Val::Dict(d)) => {
                let has = |t: &str| d.iter().any(|(k, _)| *k == t);
                let t: Option<String> = if ctx.map_or(false, |c| c.future_vowel.is_none()) && has("None") {
                    Some("None".into())
                } else if tag.map_or(true, |t| !has(t)) {
                    get_parent_tag(tag)
                } else {
                    tag.map(|s| s.to_string())
                };
                match t.as_deref().and_then(|t| d.iter().find(|(k, _)| *k == t)) {
                    Some((_, p)) => p.map(|s| s.to_string()),
                    None => d.iter().find(|(k, _)| *k == "DEFAULT").and_then(|(_, p)| p.map(|s| s.to_string())),
                }
            }
        };
        if ps.is_none() || (is_nnp && !ps.as_deref().unwrap_or("").contains(PRIMARY)) {
            let (p, r) = self.get_nnp(&word);
            if p.is_some() {
                return (p, r);
            }
        }
        (apply_stress(ps, stress), Some(rating))
    }

    fn s_suffix(&self, stem: Option<String>) -> Option<String> {
        let stem = stem?;
        let last = last_char(&stem)?;
        Some(if "ptkfθ".contains(last) {
            stem + "s"
        } else if "szʃʒʧʤ".contains(last) {
            stem + if self.british { "ɪ" } else { "ᵻ" } + "z"
        } else {
            stem + "z"
        })
    }

    pub fn stem_s(&self, word: &str, tag: Option<&str>, stress: Option<f64>, ctx: Option<&TokenContext>) -> R {
        let n = word.chars().count();
        if n < 3 || !word.ends_with('s') {
            return (None, None);
        }
        let stem: String;
        if !word.ends_with("ss") && self.is_known(drop_last(word, 1), tag) {
            stem = drop_last(word, 1).into();
        } else if (word.ends_with("'s") || (n > 4 && word.ends_with("es") && !word.ends_with("ies")))
            && self.is_known(drop_last(word, 2), tag)
        {
            stem = drop_last(word, 2).into();
        } else if n > 4 && word.ends_with("ies") && self.is_known(&format!("{}y", drop_last(word, 3)), tag) {
            stem = format!("{}y", drop_last(word, 3));
        } else {
            return (None, None);
        }
        let (ps, rating) = self.lookup(&stem, tag, stress, ctx);
        (self.s_suffix(ps), rating)
    }

    fn ed_suffix(&self, stem: Option<String>) -> Option<String> {
        let stem = stem?;
        let last = last_char(&stem)?;
        let n = stem.chars().count();
        Some(if "pkfθʃsʧ".contains(last) {
            stem + "t"
        } else if last == 'd' {
            stem + if self.british { "ɪ" } else { "ᵻ" } + "d"
        } else if last != 't' {
            stem + "d"
        } else if self.british || n < 2 {
            stem + "ɪd"
        } else if US_TAUS.contains(stem.chars().nth(n - 2).unwrap()) {
            format!("{}ɾᵻd", drop_last(&stem, 1))
        } else {
            stem + "ᵻd"
        })
    }

    pub fn stem_ed(&self, word: &str, tag: Option<&str>, stress: Option<f64>, ctx: Option<&TokenContext>) -> R {
        let n = word.chars().count();
        if n < 4 || !word.ends_with('d') {
            return (None, None);
        }
        let stem: String;
        if !word.ends_with("dd") && self.is_known(drop_last(word, 1), tag) {
            stem = drop_last(word, 1).into();
        } else if n > 4 && word.ends_with("ed") && !word.ends_with("eed") && self.is_known(drop_last(word, 2), tag) {
            stem = drop_last(word, 2).into();
        } else {
            return (None, None);
        }
        let (ps, rating) = self.lookup(&stem, tag, stress, ctx);
        (self.ed_suffix(ps), rating)
    }

    fn ing_suffix(&self, stem: Option<String>) -> Option<String> {
        let stem = stem?;
        if stem.is_empty() {
            return None;
        }
        let ch: Vec<char> = stem.chars().collect();
        if self.british {
            if "əː".contains(*ch.last().unwrap()) {
                return None;
            }
        } else if ch.len() > 1 && *ch.last().unwrap() == 't' && US_TAUS.contains(ch[ch.len() - 2]) {
            return Some(format!("{}ɾɪŋ", drop_last(&stem, 1)));
        }
        Some(stem + "ɪŋ")
    }

    pub fn stem_ing(&self, word: &str, tag: Option<&str>, stress: Option<f64>, ctx: Option<&TokenContext>) -> R {
        let n = word.chars().count();
        if n < 5 || !word.ends_with("ing") {
            return (None, None);
        }
        let base = drop_last(word, 3);
        let stem: String;
        let doubled = {
            let c: Vec<char> = word.chars().collect();
            (n >= 5 && c[n - 5] == c[n - 4] && "bcdgklmnprstvxz".contains(c[n - 4])) || word.ends_with("cking")
        };
        if n > 5 && self.is_known(base, tag) {
            stem = base.into();
        } else if self.is_known(&format!("{base}e"), tag) {
            stem = format!("{base}e");
        } else if n > 5 && doubled && self.is_known(drop_last(word, 4), tag) {
            stem = drop_last(word, 4).into();
        } else {
            return (None, None);
        }
        let (ps, rating) = self.lookup(&stem, tag, stress, ctx);
        (self.ing_suffix(ps), rating)
    }

    pub fn get_word(&self, word: &str, tag: &str, stress: Option<f64>, ctx: &TokenContext) -> R {
        let (ps, rating) = self.get_special_case(word, tag, stress, ctx);
        if ps.is_some() {
            return (ps, rating);
        }
        let mut word = word.to_string();
        let wl = lower(&word);
        let rest: String = word.chars().skip(1).collect();
        if word.chars().count() > 1
            && isalpha(&word.replace('\'', ""))
            && word != wl
            && (tag != "NNP" || word.chars().count() > 7)
            && !self.golds.contains(&word)
            && !self.silvers.contains(&word)
            && (word == upper(&word) || rest == lower(&rest))
            && (self.golds.contains(&wl)
                || self.silvers.contains(&wl)
                || self.stem_s(&wl, Some(tag), stress, Some(ctx)).0.map_or(false, |s| !s.is_empty())
                || self.stem_ed(&wl, Some(tag), stress, Some(ctx)).0.map_or(false, |s| !s.is_empty())
                || self.stem_ing(&wl, Some(tag), stress, Some(ctx)).0.map_or(false, |s| !s.is_empty()))
        {
            word = wl;
        }
        let tag_o = Some(tag);
        if self.is_known(&word, tag_o) {
            return self.lookup(&word, tag_o, stress, Some(ctx));
        } else if word.ends_with("s'") && self.is_known(&format!("{}'s", drop_last(&word, 2)), tag_o) {
            return self.lookup(&format!("{}'s", drop_last(&word, 2)), tag_o, stress, Some(ctx));
        } else if word.ends_with('\'') && self.is_known(drop_last(&word, 1), tag_o) {
            return self.lookup(drop_last(&word, 1), tag_o, stress, Some(ctx));
        }
        let r = self.stem_s(&word, tag_o, stress, Some(ctx));
        if r.0.is_some() {
            return r;
        }
        let r = self.stem_ed(&word, tag_o, stress, Some(ctx));
        if r.0.is_some() {
            return r;
        }
        let r = self.stem_ing(&word, tag_o, Some(stress.unwrap_or(0.5)), Some(ctx));
        if r.0.is_some() {
            return r;
        }
        (None, None)
    }

    fn is_currency(word: &str) -> bool {
        if !word.contains('.') {
            return true;
        }
        if word.matches('.').count() > 1 {
            return false;
        }
        let cents = word.split('.').nth(1).unwrap_or("");
        cents.chars().count() < 3
    }

    pub fn get_number(&self, word: &str, currency: Option<&str>, is_head: bool, num_flags: &str) -> R {
        // suffix = re.search(r"[a-z']+$", word)
        let suf_start = word
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_ascii_lowercase() || *c == '\'')
            .last()
            .map(|(i, _)| i);
        let suffix: Option<String> = suf_start.map(|i| word[i..].to_string());
        let mut word: String = match suf_start {
            Some(i) => word[..i].to_string(),
            None => word.to_string(),
        };
        let mut result: Vec<(Option<String>, Option<i32>)> = Vec::new();
        if word.starts_with('-') {
            result.push(self.lookup("minus", None, None, None));
            word = word[1..].to_string();
        }
        let extend = |result: &mut Vec<(Option<String>, Option<i32>)>, words: Vec<String>, first: bool| {
            // words = re.split(r'[^a-z]+', text)
            let n = words.len();
            for (i, w) in words.iter().enumerate() {
                if w != "and" || num_flags.contains('&') {
                    if first && i == 0 && n > 1 && w == "one" && num_flags.contains('a') {
                        result.push((Some("ə".into()), Some(4)));
                    } else {
                        result.push(self.lookup(w, None, if w == "point" { Some(-2.0) } else { None }, None));
                    }
                } else if w == "and" && num_flags.contains('n') && !result.is_empty() {
                    let last = result.last_mut().unwrap();
                    last.0 = last.0.take().map(|p| p + "ən");
                }
            }
        };
        let split_words = |s: &str| -> Vec<String> { num::split_non_alpha(s) };
        let cardinal = |s: &str| -> Vec<String> { split_words(&num::cardinal_str(s)) };
        let suffix_ord = suffix.as_deref().map_or(false, |s| ORDINALS.contains(&s));
        if is_digit(&word) && suffix_ord {
            extend(&mut result, split_words(&num::ordinal_str(&word)), true);
        } else if is_digit(&word) && word.len() > 2 && word.starts_with('0') {
            // Yappr: a leading zero belongs to the number (phone numbers, codes, 007): read digit by digit.
            // Two digits ("01" in a date) keep misaki's reading ("one").
            // Python misaki would read "0137" as a year ("one thirty-seven").
            for d in word.chars() {
                extend(&mut result, cardinal(&d.to_string()), false);
            }
        } else if result.is_empty() && word.chars().count() == 4 && currency_units(currency.unwrap_or("")).is_none() && is_digit(&word) {
            extend(&mut result, split_words(&num::year_str(&word)), true);
        } else if !is_head && !word.contains('.') {
            let n: String = word.replace(',', "");
            let ch: Vec<char> = n.chars().collect();
            if ch.is_empty() {
            } else if ch[0] == '0' || ch.len() > 3 {
                for d in &ch {
                    extend(&mut result, cardinal(&d.to_string()), false);
                }
            } else if ch.len() == 3 && !n.ends_with("00") {
                extend(&mut result, cardinal(&ch[0].to_string()), true);
                if ch[1] == '0' {
                    result.push(self.lookup("O", None, Some(-2.0), None));
                    extend(&mut result, cardinal(&ch[2].to_string()), false);
                } else {
                    extend(&mut result, cardinal(&ch[1..].iter().collect::<String>()), false);
                }
            } else {
                extend(&mut result, cardinal(&n), true);
            }
        } else if word.matches('.').count() > 1 || !is_head {
            let mut first = true;
            let w2 = word.replace(',', "");
            for n in w2.split('.') {
                let ch: Vec<char> = n.chars().collect();
                if ch.is_empty() {
                } else if ch[0] == '0' || (ch.len() != 2 && ch[1..].iter().any(|c| *c != '0')) {
                    for d in &ch {
                        extend(&mut result, cardinal(&d.to_string()), false);
                    }
                } else {
                    extend(&mut result, cardinal(n), first);
                }
                first = false;
            }
        } else if let (Some(units), true) = (currency_units(currency.unwrap_or("")), Self::is_currency(&word)) {
            let w2 = word.replace(',', "");
            let mut pairs: Vec<(u128, &str)> = w2
                .split('.')
                .zip([units.0, units.1])
                .map(|(n, u)| (if n.is_empty() { 0 } else { n.parse::<u128>().unwrap_or(0) }, u))
                .collect();
            if pairs.len() > 1 {
                if pairs[1].0 == 0 {
                    pairs.truncate(1);
                } else if pairs[0].0 == 0 {
                    pairs.remove(0);
                }
            }
            for (i, (n, unit)) in pairs.iter().enumerate() {
                if i > 0 {
                    result.push(self.lookup("and", None, None, None));
                }
                extend(&mut result, cardinal(&n.to_string()), i == 0);
                if *n != 1 && *unit != "pence" {
                    result.push(self.stem_s(&format!("{unit}s"), None, None, None));
                } else {
                    result.push(self.lookup(unit, None, None, None));
                }
            }
        } else {
            let text = if is_digit(&word) {
                num::cardinal_str(&word)
            } else if !word.contains('.') {
                let n = word.replace(',', "");
                if suffix_ord {
                    num::ordinal_str(&n)
                } else {
                    num::cardinal_str(&n)
                }
            } else {
                let w2 = word.replace(',', "");
                if let Some(rest) = w2.strip_prefix('.') {
                    let mut s = String::from("point");
                    for d in rest.chars() {
                        s.push(' ');
                        s.push_str(&num::cardinal_str(&d.to_string()));
                    }
                    s
                } else {
                    num::float_str(&w2)
                }
            };
            extend(&mut result, split_words(&text), true);
        }
        if result.is_empty() || result.iter().any(|(p, _)| p.is_none()) {
            log::debug!("misaki: no number reading for {word:?}");
            return (None, None);
        }
        let rating = result.iter().filter_map(|(_, r)| *r).min();
        let joined = result.into_iter().map(|(p, _)| p.unwrap()).collect::<Vec<_>>().join(" ");
        match suffix.as_deref() {
            Some("s") | Some("'s") => (self.s_suffix(Some(joined)), rating),
            Some("ed") | Some("'d") => (self.ed_suffix(Some(joined)), rating),
            Some("ing") => (self.ing_suffix(Some(joined)), rating),
            _ => (Some(joined), rating),
        }
    }

    fn append_currency(&self, ps: String, currency: Option<&str>) -> String {
        let Some(c) = currency else { return ps };
        if c.is_empty() {
            return ps;
        }
        match currency_units(c).and_then(|u| self.stem_s(&format!("{}s", u.0), None, None, None).0) {
            Some(cur) => format!("{ps} {cur}"),
            None => ps,
        }
    }

    pub fn is_number(word: &str, is_head: bool) -> bool {
        if !word.chars().any(|c| c.is_ascii_digit()) {
            return false;
        }
        let mut w = word;
        for s in ["ing", "'d", "ed", "'s", "st", "nd", "rd", "th", "s"] {
            if let Some(x) = w.strip_suffix(s) {
                w = x;
                break;
            }
        }
        w.chars().enumerate().all(|(i, c)| c.is_ascii_digit() || c == ',' || c == '.' || (is_head && i == 0 && c == '-'))
    }

    /// `Lexicon.__call__(tk, ctx)`
    pub fn call(&self, tk: &MTok, ctx: &TokenContext) -> R {
        let w0 = tk.alias.clone().unwrap_or_else(|| tk.text.clone()).replace('\u{2018}', "'").replace('\u{2019}', "'");
        let w1: String = unicode_normalization::UnicodeNormalization::nfkc(w0.as_str()).collect();
        let word: String = w1.chars().map(num::numeric_if_needed).collect();
        let stress = if word == lower(&word) { None } else if word == upper(&word) { Some(2.0) } else { Some(0.5) };
        let (ps, rating) = self.get_word(&word, &tk.tag, stress, ctx);
        if let Some(ps) = ps {
            return (apply_stress(Some(self.append_currency(ps, tk.currency.as_deref())), tk.stress), rating);
        }
        if Self::is_number(&word, tk.is_head) {
            let (ps, rating) = self.get_number(&word, tk.currency.as_deref(), tk.is_head, &tk.num_flags);
            return (apply_stress(ps, tk.stress), rating);
        }
        (None, None)
    }
}
