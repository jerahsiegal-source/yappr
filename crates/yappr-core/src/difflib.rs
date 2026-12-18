//! Exact port of CPython's `difflib.SequenceMatcher` (isjunk=None), generic over hashable items.
//!
//! Same algorithm, same tie-breaking, same "popular element" autojunk rule (b of 200+ items: an item
//! appearing more than len(b)/100 + 1 times is dropped from the index), so matching blocks, opcodes and
//! ratios equal Python's.

use std::collections::HashMap;
use std::hash::Hash;

/// (i, j, size): a[i..i+size] == b[j..j+size]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Match {
    pub a: usize,
    pub b: usize,
    pub size: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Replace,
    Delete,
    Insert,
    Equal,
}

impl Tag {
    pub fn as_str(&self) -> &'static str {
        match self {
            Tag::Replace => "replace",
            Tag::Delete => "delete",
            Tag::Insert => "insert",
            Tag::Equal => "equal",
        }
    }
}

/// (tag, i1, i2, j1, j2) like Python's get_opcodes tuples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opcode {
    pub tag: Tag,
    pub i1: usize,
    pub i2: usize,
    pub j1: usize,
    pub j2: usize,
}

pub struct SequenceMatcher<'s, T: Eq + Hash> {
    a: &'s [T],
    b: &'s [T],
    b2j: HashMap<&'s T, Vec<usize>>,
    matching_blocks: Option<Vec<Match>>,
}

impl<'s, T: Eq + Hash> SequenceMatcher<'s, T> {
    /// `SequenceMatcher(None, a, b, autojunk=autojunk)`
    pub fn new(a: &'s [T], b: &'s [T], autojunk: bool) -> Self {
        let mut b2j: HashMap<&'s T, Vec<usize>> = HashMap::new();
        for (i, elt) in b.iter().enumerate() {
            b2j.entry(elt).or_default().push(i);
        }
        let n = b.len();
        if autojunk && n >= 200 {
            let ntest = n / 100 + 1;
            b2j.retain(|_, idxs| idxs.len() <= ntest);
        }
        SequenceMatcher { a, b, b2j, matching_blocks: None }
    }

    /// Longest matching block in a[alo..ahi] and b[blo..bhi] (earliest in a, then in b, on ties).
    pub fn find_longest_match(&self, alo: usize, ahi: usize, blo: usize, bhi: usize) -> Match {
        let (a, b) = (self.a, self.b);
        let (mut besti, mut bestj, mut bestsize) = (alo, blo, 0usize);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        #[allow(clippy::needless_range_loop)] // kept index-shaped like CPython
        for i in alo..ahi {
            let mut newj2len: HashMap<usize, usize> = HashMap::new();
            if let Some(js) = self.b2j.get(&a[i]) {
                for &j in js {
                    if j < blo {
                        continue;
                    }
                    if j >= bhi {
                        break;
                    }
                    let k = if j > 0 { j2len.get(&(j - 1)).copied().unwrap_or(0) } else { 0 } + 1;
                    newj2len.insert(j, k);
                    if k > bestsize {
                        besti = i + 1 - k;
                        bestj = j + 1 - k;
                        bestsize = k;
                    }
                }
            }
            j2len = newj2len;
        }
        // No junk set (isjunk=None), so only the "not junk" extension loops can do anything; popular
        // elements are not junk and are matched here, exactly like CPython.
        while besti > alo && bestj > blo && a[besti - 1] == b[bestj - 1] {
            besti -= 1;
            bestj -= 1;
            bestsize += 1;
        }
        while besti + bestsize < ahi && bestj + bestsize < bhi && a[besti + bestsize] == b[bestj + bestsize] {
            bestsize += 1;
        }
        Match { a: besti, b: bestj, size: bestsize }
    }

    pub fn get_matching_blocks(&mut self) -> Vec<Match> {
        if let Some(m) = &self.matching_blocks {
            return m.clone();
        }
        let (la, lb) = (self.a.len(), self.b.len());
        let mut queue = vec![(0usize, la, 0usize, lb)];
        let mut blocks = Vec::new();
        while let Some((alo, ahi, blo, bhi)) = queue.pop() {
            let x = self.find_longest_match(alo, ahi, blo, bhi);
            let (i, j, k) = (x.a, x.b, x.size);
            if k > 0 {
                blocks.push(x);
                if alo < i && blo < j {
                    queue.push((alo, i, blo, j));
                }
                if i + k < ahi && j + k < bhi {
                    queue.push((i + k, ahi, j + k, bhi));
                }
            }
        }
        blocks.sort();
        let (mut i1, mut j1, mut k1) = (0, 0, 0);
        let mut out = Vec::new();
        for m in blocks {
            if i1 + k1 == m.a && j1 + k1 == m.b {
                k1 += m.size;
            } else {
                if k1 > 0 {
                    out.push(Match { a: i1, b: j1, size: k1 });
                }
                i1 = m.a;
                j1 = m.b;
                k1 = m.size;
            }
        }
        if k1 > 0 {
            out.push(Match { a: i1, b: j1, size: k1 });
        }
        out.push(Match { a: la, b: lb, size: 0 });
        self.matching_blocks = Some(out.clone());
        out
    }

    pub fn get_opcodes(&mut self) -> Vec<Opcode> {
        let (mut i, mut j) = (0, 0);
        let mut answer = Vec::new();
        for m in self.get_matching_blocks() {
            let (ai, bj, size) = (m.a, m.b, m.size);
            let tag = if i < ai && j < bj {
                Some(Tag::Replace)
            } else if i < ai {
                Some(Tag::Delete)
            } else if j < bj {
                Some(Tag::Insert)
            } else {
                None
            };
            if let Some(tag) = tag {
                answer.push(Opcode { tag, i1: i, i2: ai, j1: j, j2: bj });
            }
            i = ai + size;
            j = bj + size;
            if size > 0 {
                answer.push(Opcode { tag: Tag::Equal, i1: ai, i2: i, j1: bj, j2: j });
            }
        }
        answer
    }

    pub fn ratio(&mut self) -> f64 {
        let matches: usize = self.get_matching_blocks().iter().map(|m| m.size).sum();
        let length = self.a.len() + self.b.len();
        if length > 0 {
            2.0 * matches as f64 / length as f64
        } else {
            1.0
        }
    }
}

/// `SequenceMatcher(None, a, b).ratio()` on two strings (compared per character, autojunk on).
pub fn ratio_str(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    SequenceMatcher::new(&a, &b, true).ratio()
}

/// Opcodes of two strings compared per character.
pub fn opcodes_str(a: &str, b: &str, autojunk: bool) -> Vec<Opcode> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    SequenceMatcher::new(&a, &b, autojunk).get_opcodes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn check<T: Eq + Hash>(a: &[T], b: &[T], aj: bool, case: &Value, n: usize) {
        let mut sm = SequenceMatcher::new(a, b, aj);
        let blocks: Vec<Vec<usize>> = sm.get_matching_blocks().iter().map(|m| vec![m.a, m.b, m.size]).collect();
        let want: Vec<Vec<usize>> = serde_json::from_value(case["blocks"].clone()).unwrap();
        assert_eq!(blocks, want, "blocks, case {n}");
        let ops: Vec<(String, usize, usize, usize, usize)> =
            sm.get_opcodes().iter().map(|o| (o.tag.as_str().to_string(), o.i1, o.i2, o.j1, o.j2)).collect();
        let want: Vec<(String, usize, usize, usize, usize)> = serde_json::from_value(case["opcodes"].clone()).unwrap();
        assert_eq!(ops, want, "opcodes, case {n}");
        assert_eq!(sm.ratio(), case["ratio"].as_f64().unwrap(), "ratio, case {n}");
    }

    #[test]
    fn matches_python_on_random_cases() {
        let raw = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/difflib_cases.json"));
        let cases: Vec<Value> = serde_json::from_str(raw).unwrap();
        assert!(cases.len() >= 100);
        for (n, c) in cases.iter().enumerate() {
            let aj = c["autojunk"].as_bool().unwrap();
            if c["str"].as_bool().unwrap() {
                let a: Vec<char> = c["a"].as_str().unwrap().chars().collect();
                let b: Vec<char> = c["b"].as_str().unwrap().chars().collect();
                check(&a, &b, aj, c, n);
                assert_eq!(ratio_str(c["a"].as_str().unwrap(), c["b"].as_str().unwrap()), c["ratio"].as_f64().unwrap());
            } else {
                let a: Vec<i64> = serde_json::from_value(c["a"].clone()).unwrap();
                let b: Vec<i64> = serde_json::from_value(c["b"].clone()).unwrap();
                check(&a, &b, aj, c, n);
            }
        }
    }

    #[test]
    fn docs_examples() {
        // from the CPython docs
        let a: Vec<char> = "qabxcd".chars().collect();
        let b: Vec<char> = "abycdf".chars().collect();
        let ops = SequenceMatcher::new(&a, &b, true).get_opcodes();
        let got: Vec<_> = ops.iter().map(|o| (o.tag.as_str(), o.i1, o.i2, o.j1, o.j2)).collect();
        assert_eq!(
            got,
            vec![("delete", 0, 1, 0, 0), ("equal", 1, 3, 0, 2), ("replace", 3, 4, 2, 3), ("equal", 4, 6, 3, 5), ("insert", 6, 6, 5, 6)]
        );
        assert_eq!(ratio_str("", ""), 1.0);
        assert!((ratio_str("abcd", "bcde") - 0.75).abs() < 1e-12);
    }
}
