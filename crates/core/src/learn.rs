use crate::{patterns::*, Entry};
use std::collections::HashMap;
pub(crate) fn common(s: &str) -> bool {
    COMMON.split_whitespace().any(|x| x == s)
}
pub(crate) fn name_word(s: &str) -> bool {
    NAME_WORDS.split_whitespace().any(|x| x == s)
}
pub fn tokens(s: &str) -> Vec<String> {
    re!(TOKEN).find_iter(s).map(|m| m.as_str().into()).collect()
}
type Block = (usize, usize, usize);
// SequenceMatcher without autojunk: longest contiguous match, earliest left then right,
// followed by independent searches on the two unmatched ranges.
fn blocks<T: Eq + std::hash::Hash>(a: &[T], b: &[T]) -> Vec<Block> {
    let mut index = HashMap::new();
    for (j, x) in b.iter().enumerate() {
        index.entry(x).or_insert_with(Vec::new).push(j)
    }
    let mut out = vec![];
    let mut todo = vec![(0, a.len(), 0, b.len())];
    while let Some((al, ah, bl, bh)) = todo.pop() {
        let mut prev = HashMap::new();
        let mut best = (0, 0, 0);
        for (i, x) in a.iter().enumerate().take(ah).skip(al) {
            let mut next = HashMap::new();
            for &j in index.get(x).into_iter().flatten() {
                if j < bl || j >= bh {
                    continue;
                }
                let n = prev.get(&j).unwrap_or(&0) + 1;
                next.insert(j + 1, n);
                if n > best.2 {
                    best = (i + 1 - n, j + 1 - n, n)
                }
            }
            prev = next
        }
        let (i, j, n) = best;
        if n == 0 {
            continue;
        }
        out.push(best);
        if i > al && j > bl {
            todo.push((al, i, bl, j))
        }
        if i + n < ah && j + n < bh {
            todo.push((i + n, ah, j + n, bh))
        }
    }
    out.sort();
    out
}
pub fn locate(p: &[String], f: &[String]) -> Option<(usize, usize)> {
    let lower = |v: &[String]| v.iter().map(|x| x.to_lowercase()).collect::<Vec<_>>();
    let bs = blocks(&lower(f), &lower(p));
    let mut best = 0;
    let mut span = None;
    for (i, &(a, b, _)) in bs.iter().enumerate() {
        let (mut n, mut last) = (0, a);
        for &(x, y, z) in &bs[i..] {
            if x > last + 3 {
                break;
            }
            last = x + z;
            n += z;
            if n > best {
                best = n;
                span = Some((a.saturating_sub(b), f.len().min(x + (p.len() - y))))
            }
        }
    }
    if best * 5 < p.len() * 3 {
        None
    } else {
        span
    }
}
fn letters(s: &str) -> String {
    re!(r"[^\w]").replace_all(s, "").to_lowercase()
}
pub fn is_respelling(said: &str, typed: &str, start: bool) -> bool {
    let (a, b) = (letters(said), letters(typed));
    if a.is_empty()
        || b.chars().count() < 2
        || said == typed
        || said.contains('@')
        || typed.contains('@')
        || !re!("[A-Za-z]").is_match(typed)
    {
        return false;
    }
    let inner = re!("[a-z][A-Z]|[A-Z]{2}").is_match(typed);
    if !inner
        && !re!(r"\d").is_match(typed)
        && (!typed
            .split_whitespace()
            .any(|s| s.starts_with(char::is_uppercase))
            || (start && typed.split_whitespace().count() == 1 && common(&typed.to_lowercase())))
    {
        return false;
    }
    if a == b {
        return !common(&said.to_lowercase()) && inner;
    }
    if said.contains(['\'', '’']) != typed.contains(['\'', '’'])
        && !re!(r"^[A-Z]['’][A-Z]\w+$").is_match(typed)
    {
        return false;
    }
    if [said, typed]
        .iter()
        .all(|s| s.to_lowercase().split_whitespace().all(common))
    {
        return false;
    }
    let (s, l) = if a.chars().count() <= b.chars().count() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    if [
        "s", "es", "'s", "’s", "ed", "d", "ing", "er", "ers", "ly", "ies", "ied", "n't",
    ]
    .iter()
    .any(|x| {
        l.strip_suffix(x)
            .is_some_and(|base| base == s || Some(base) == s.strip_suffix(['e', 'y']))
    }) {
        return false;
    }
    let (a, b) = (a.chars().collect::<Vec<_>>(), b.chars().collect::<Vec<_>>());
    let ratio =
        2.0 * blocks(&a, &b).iter().map(|v| v.2).sum::<usize>() as f64 / (a.len() + b.len()) as f64;
    if said.starts_with(char::is_uppercase) && said.split_whitespace().count() == 1 {
        ratio >= 0.65
    } else {
        ratio >= 0.6 || a[0] == b[0] && ratio >= 0.5
    }
}
fn edits(a: &[String], b: &[String]) -> Vec<(usize, usize, usize, usize)> {
    let (mut x, mut y) = (0, 0);
    let mut ops = vec![];
    for (i, j, n) in blocks(a, b).into_iter().chain([(a.len(), b.len(), 0)]) {
        if x < i || y < j {
            ops.push((x, i, y, j))
        }
        x = i + n;
        y = j + n
    }
    ops
}
pub fn respellings(
    pasted: &str,
    before: &str,
    after: &str,
    heard: &HashMap<String, String>,
) -> Vec<(String, String)> {
    let (p, a, b) = (tokens(pasted), tokens(before), tokens(after));
    let Some((s, e)) = locate(&p, &a) else {
        return vec![];
    };
    let inside: Vec<_> = edits(&a, &b)
        .into_iter()
        .filter(|&(i, j, _, _)| i < e && j > s)
        .collect();
    if inside.len() > 2 {
        return vec![];
    }
    let mut out = vec![];
    for (i, j, k, l) in inside {
        if i == j || k == l || i < s || j > e || j - i > 3 || l - k > 2 {
            return vec![];
        }
        let (said, typed) = (a[i..j].join(" "), b[k..l].join(" "));
        if is_respelling(
            heard.get(&said).unwrap_or(&said),
            &typed,
            i == s || i == 0 || a[i - 1].ends_with(['.', '!', '?']),
        ) {
            out.push((said, typed))
        }
    }
    out
}
pub fn one_word_swap(pasted: &str, before: &str, after: &str) -> bool {
    let (a, b) = (tokens(before), tokens(after));
    let Some((s, e)) = locate(&tokens(pasted), &a) else {
        return false;
    };
    if let [(i, j, k, l)] = edits(&a, &b)[..] {
        return i >= s
            && j <= e
            && j - i == 1
            && l - k == 1
            && b[k].chars().count() < a[i].chars().count()
            && b[k].to_lowercase().chars().next() == a[i].to_lowercase().chars().next();
    }
    false
}
pub fn rebase(pasted: &str, after: &str) -> String {
    let f = tokens(after);
    locate(&tokens(pasted), &f).map_or_else(|| pasted.into(), |(i, j)| f[i..j].join(" "))
}
pub struct Undo {
    typed: String,
    created: bool,
    added: Option<String>,
    removed: Vec<(String, String)>,
}
impl Undo {
    pub fn apply(self, current: &[Entry]) -> Vec<Entry> {
        let mut v = current.to_vec();
        v.retain(|e| !self.created || e.word != self.typed);
        for e in &mut v {
            if e.word == self.typed {
                if let Some(alias) = &self.added {
                    e.sounds_like.retain(|x| x.to_lowercase() != *alias)
                }
            }
            for (w, x) in &self.removed {
                if w == &e.word && !e.sounds_like.contains(x) {
                    e.sounds_like.push(x.clone())
                }
            }
        }
        v
    }
}
pub fn add_to_dictionary(entries: &[Entry], said: &str, typed: &str) -> (Vec<Entry>, Undo) {
    let alias = said.to_lowercase();
    let mut v = entries.to_vec();
    let mut removed = vec![];
    for e in &mut v {
        if e.word.to_lowercase() == alias && e.word != typed {
            e.sounds_like.retain(|x| {
                if x.to_lowercase() == typed.to_lowercase() {
                    removed.push((e.word.clone(), x.clone()));
                    false
                } else {
                    true
                }
            })
        }
    }
    let i = v.iter().position(|e| e.word == typed);
    let created = i.is_none();
    let idx = i.unwrap_or_else(|| {
        v.push(Entry {
            word: typed.into(),
            sounds_like: vec![],
        });
        v.len() - 1
    });
    let aliases = &mut v[idx].sounds_like;
    let added = if alias != typed.to_lowercase()
        && !aliases.iter().any(|x| x.to_lowercase() == alias)
        && !common(&alias)
        && !name_word(&alias)
    {
        aliases.push(alias.clone());
        Some(alias)
    } else {
        None
    };
    (
        v,
        Undo {
            typed: typed.into(),
            created,
            added,
            removed,
        },
    )
}
/// Per-paste state. Toast IDs are consumed by undo or superseded by a later edit.
#[derive(Default)]
pub struct Session {
    learned: HashMap<String, (String, Undo, u64)>,
    next: u64,
}
impl Session {
    pub fn undo(&mut self, id: u64, store: &crate::Store) -> std::io::Result<()> {
        if let Some(word) = self
            .learned
            .iter()
            .find(|(_, v)| v.2 == id)
            .map(|(k, _)| k.clone())
        {
            let (_, u, _) = self.learned.remove(&word).unwrap();
            store.update_dictionary(|d| (u.apply(d), ()))?
        }
        Ok(())
    }
    pub fn learn(
        &mut self,
        store: &crate::Store,
        pasted: &mut String,
        before: &mut String,
        after: &str,
    ) -> std::io::Result<Vec<(u64, String)>> {
        let heard = self
            .learned
            .iter()
            .map(|(k, v)| (k.clone(), v.0.clone()))
            .collect();
        let found = respellings(pasted, before, after, &heard);
        let mut notices = vec![];
        if found.is_empty() {
            if one_word_swap(pasted, before, after) {
                return Ok(notices);
            }
            *pasted = rebase(pasted, after)
        }
        for (said, typed) in found {
            let prior = self.learned.remove(&said);
            let original = heard.get(&said).unwrap_or(&said).clone();
            let undo = store.update_dictionary(|d| {
                let old = prior.map(|(_, u, _)| u.apply(d));
                add_to_dictionary(old.as_deref().unwrap_or(d), &original, &typed)
            })?;
            self.next += 1;
            self.learned
                .insert(typed.clone(), (original, undo, self.next));
            notices.push((self.next, format!("Added {typed} to dictionary")));
            if let Ok(r) =
                fancy_regex::Regex::new(&format!(r"(?<!\w){}(?!\w)", regex::escape(&said)))
            {
                *pasted = r
                    .replace_all(pasted, |_: &fancy_regex::Captures| typed.clone())
                    .into_owned()
            }
        }
        *before = after.into();
        Ok(notices)
    }
}
