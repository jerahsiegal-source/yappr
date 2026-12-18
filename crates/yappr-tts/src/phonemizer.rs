//! Port of what kokoro-onnx 0.6.1 runs for every chunk:
//! `phonemizer.phonemize(text, lang, preserve_punctuation=True, with_stress=True)` with the espeak
//! backend (the installed phonemizer: punctuation preserved, decimal separators between digits kept,
//! chunks separated only by inline marks also phonemized together "in context"), default separator
//! (phone '', word ' '), strip=False, language switch 'keep-flags', words mismatch 'ignore'.

use crate::espeak::Espeak;
use crate::pyre::{self, is_space, strip};
use anyhow::Result;
use fancy_regex::Regex;
use once_cell::sync::Lazy;

const INLINE_MARKS: &str = "\"«»“”‘’„‹›()[]{}";

/// `(\s*(?:[others]|(?<![0-9])[,.]|[,.](?![0-9]))+\s*)+` for the default marks `;:,.!?¡¿—…"«»“”(){}[]`.
static MARKS: Lazy<Regex> = Lazy::new(|| {
    pyre::rx(r#"(\s*(?:[;:!?¡¿—…"«»“”(){}\[\]]|(?<![0-9])[,.]|[,.](?![0-9]))+\s*)+"#)
});
static UNDERSCORES: Lazy<Regex> = Lazy::new(|| pyre::rx("_+"));

#[derive(Debug, Clone)]
enum Part {
    Chunk(usize),
    Mark(String),
}

/// `Punctuation.preserve` for one line.
fn preserve(lines: &[&str]) -> (Vec<String>, Vec<Vec<Part>>) {
    let mut chunks: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for line in lines {
        let mut parts = Vec::new();
        let mut cursor = 0;
        for m in MARKS.find_iter(line) {
            let Ok(m) = m else { break };
            if m.start() > cursor {
                parts.push(Part::Chunk(chunks.len()));
                chunks.push(line[cursor..m.start()].to_string());
            }
            parts.push(Part::Mark(m.as_str().to_string()));
            cursor = m.end();
        }
        if cursor < line.len() {
            parts.push(Part::Chunk(chunks.len()));
            chunks.push(line[cursor..].to_string());
        }
        out.push(parts);
    }
    (chunks, out)
}

fn is_inline(mark: &str) -> bool {
    let m: String = mark.chars().filter(|c| !is_space(*c)).collect();
    !m.is_empty() && m.chars().all(|c| INLINE_MARKS.contains(c))
}

/// `Punctuation.inline_groups`
fn inline_groups(lines: &[Vec<Part>]) -> Vec<Vec<usize>> {
    let mut groups = Vec::new();
    for parts in lines {
        let mut group: Vec<usize> = Vec::new();
        for (num, part) in parts.iter().enumerate() {
            let Part::Chunk(c) = part else { continue };
            let joins = !group.is_empty()
                && num >= 2
                && matches!(parts[num - 2], Part::Chunk(p) if p == *group.last().unwrap())
                && matches!(&parts[num - 1], Part::Mark(m) if is_inline(m));
            if joins {
                group.push(*c);
            } else {
                if group.len() > 1 {
                    groups.push(std::mem::take(&mut group));
                }
                group = vec![*c];
            }
        }
        if group.len() > 1 {
            groups.push(group);
        }
    }
    groups
}

fn words(text: &str) -> Vec<&str> {
    text.split(' ').filter(|w| !w.is_empty()).collect()
}

/// `Punctuation._context` with the default separator (word ' ').
fn context_split(text: &[String], group: &[usize], phonemized: &str) -> Option<Vec<String>> {
    let counts: Vec<usize> = group.iter().map(|&c| words(&text[c]).len()).collect();
    if counts.iter().any(|&c| c == 0) || words(phonemized).len() != counts.iter().sum::<usize>() {
        return None;
    }
    let mut starts = std::collections::HashSet::new();
    let mut acc = 0;
    for c in &counts[..counts.len() - 1] {
        acc += c;
        starts.insert(acc);
    }
    let pieces: Vec<&str> = phonemized.split(' ').collect();
    let mut cuts = vec![0usize];
    let mut nwords = 0;
    for (num, piece) in pieces.iter().enumerate() {
        if !piece.is_empty() {
            if starts.contains(&nwords) {
                cuts.push(num);
            }
            nwords += 1;
        }
    }
    cuts.push(pieces.len());
    Some(cuts.windows(2).map(|w| pieces[w[0]..w[1]].join(" ")).collect())
}

/// `Punctuation.restore` (separator word ' ', strip False).
fn restore(text: &[String], lines: &[Vec<Part>], context: &[(Vec<usize>, String)]) -> Vec<String> {
    let mut position = std::collections::HashMap::new();
    for (num, parts) in lines.iter().enumerate() {
        for (pos, part) in parts.iter().enumerate() {
            if let Part::Chunk(c) = part {
                position.insert(*c, (num, pos));
            }
        }
    }
    let mut in_context: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
    for (group, phonemized) in context {
        let places: Vec<Option<&(usize, usize)>> = group.iter().map(|c| position.get(c)).collect();
        if places.iter().any(|p| p.is_none()) {
            continue;
        }
        let places: Vec<(usize, usize)> = places.into_iter().map(|p| *p.unwrap()).collect();
        let bad = places.windows(2).any(|w| {
            let (first, second) = (w[0], w[1]);
            second != (first.0, first.1 + 2)
                || !matches!(&lines[first.0].get(first.1 + 1), Some(Part::Mark(m)) if is_inline(m))
        });
        if bad {
            continue;
        }
        if let Some(parts) = context_split(text, group, phonemized) {
            for (c, p) in group.iter().zip(parts) {
                in_context.insert(*c, p);
            }
        }
    }

    let mut out = Vec::new();
    for line in lines {
        let mut punctuated = String::new();
        let mut mark: Option<String> = None;
        for part in line {
            match part {
                Part::Mark(m) => {
                    if punctuated.ends_with(' ') {
                        punctuated.pop();
                    }
                    let m = m.clone(); // ' ' -> word separator ' '
                    punctuated.push_str(&m);
                    mark = Some(m);
                }
                Part::Chunk(c) => {
                    let chunk = in_context.get(c).unwrap_or(&text[*c]);
                    if !chunk.is_empty() {
                        punctuated.push_str(chunk);
                        mark = None;
                    }
                }
            }
        }
        if let Some(m) = mark {
            if !m.ends_with(' ') {
                punctuated.push(' ');
            }
        }
        out.push(punctuated);
    }
    out
}

/// `EspeakBackend._postprocess_line` (with_stress, phone separator '', word ' ', strip False);
/// `tie`: phonemizer's `tie='^'` (U+0361 ties shown as '^', no '_' handling).
fn postprocess_line(line: &str, tie: bool) -> String {
    let mut line = strip(line).replace('\n', " ").replace("  ", " ");
    if line.contains("__") {
        line = pyre::sub(&UNDERSCORES, &line, "_");
    }
    let line = line.replace("_ ", " ");
    if line.is_empty() {
        return String::new();
    }
    let words: Vec<String> = if tie {
        line.split(' ').map(|w| strip(w).replace('\u{361}', "^")).collect()
    } else {
        line.split(' ').map(|w| format!("{}_", strip(w)).replace('_', "")).collect()
    };
    let mut out = words.join(" ");
    out.push(' ');
    out
}

/// `phonemizer.phonemize(text, language, preserve_punctuation=True, with_stress=True)` for a str.
pub fn phonemize(espeak: &Espeak, text: &str, language: &str) -> Result<String> {
    // _phonemize: str2list, strip '\r\n' per line, drop blank lines
    let lines: Vec<&str> = text
        .trim_matches(['\r', '\n'])
        .split('\n')
        .map(|l| l.trim_end_matches('\r').trim_matches(['\r', '\n']))
        .filter(|l| !strip(l).is_empty())
        .collect();
    if lines.is_empty() {
        return Ok(String::new());
    }
    Ok(phonemize_lines(espeak, &lines, language, false)?.join("\n"))
}

/// `EspeakBackend(language, preserve_punctuation=True, with_stress=True, tie=...).phonemize(lines)`
pub fn phonemize_lines(espeak: &Espeak, lines: &[&str], language: &str, tie: bool) -> Result<Vec<String>> {
    let (chunks, marks) = preserve(lines);
    let groups = inline_groups(&marks);
    let mut all: Vec<String> = chunks.clone();
    for g in &groups {
        all.push(g.iter().map(|&c| chunks[c].as_str()).collect::<Vec<_>>().join(" "));
    }
    let mut phonemized = Vec::with_capacity(all.len());
    for line in &all {
        let raw = espeak.text_to_phonemes_mode(line, language, tie)?;
        phonemized.push(postprocess_line(&raw, tie));
    }
    let n = chunks.len();
    let context: Vec<(Vec<usize>, String)> = groups.into_iter().zip(phonemized[n..].iter().cloned()).collect();
    Ok(restore(&phonemized[..n], &marks, &context))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_splits_at_marks_but_not_decimals() {
        let (c, l) = preserve(&["hello, my world! It costs 19,99 or 1.5"]);
        assert_eq!(c, vec!["hello", "my world", "It costs 19,99 or 1.5"]);
        assert_eq!(l[0].len(), 5);
    }

    #[test]
    fn inline_marks_group_chunks() {
        let (_, l) = preserve(&["say \"hi there\" now, ok"]);
        assert_eq!(inline_groups(&l), vec![vec![0, 1, 2]]);
    }
}
