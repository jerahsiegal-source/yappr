//! Learn spellings from the user's own fixes (port of yappr/learn.py).
//!
//! After Yappr pastes a dictation, it keeps an eye on the text box it pasted into (through UI Automation,
//! for up to a couple of minutes, only while that box keeps focus). When the user respells a word Yappr
//! typed ("Brian" -> "Bryan") and stops typing, the new spelling goes into the dictionary with what Yappr
//! heard as its "sounds like", and the bar offers Undo.
//!
//! Only true respellings count: a word replaced by a similar-looking word, inside the pasted text, in a
//! small edit. Rewrites, deletions, added words, grammar swaps between common words ("their" -> "there")
//! and edits to text the user typed themselves teach nothing. Nothing is stored except the dictionary entry.

use crate::config::{Entry, Store};
use crate::difflib::{SequenceMatcher, Tag};
use crate::pyre;
use fancy_regex::Regex;
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

static TOKEN: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[\w][\w'’.@+-]*[\w]|[\w]"));
static NOT_WORD: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[^\w]"));
static ASCII_LETTER: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[A-Za-z]"));
static NAME_SHAPE: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[a-z][A-Z]|[A-Z]{2}|\d"));
static INNER_CAPS: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[a-z][A-Z]|[A-Z]{2}"));
static O_NAME: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"^(?:[A-Z]['’][A-Z]\w+)$"));
static ENDS_SENTENCE: LazyLock<Regex> = LazyLock::new(|| pyre::re(r"[.!?]$"));

const COMMON_WORDS: &str = "
a about above after again against all almost alone along already also although always am among an and
another any anyone anything are around as ask at away back be became because become been before began
behind being below best better between big both bring but buy by call came can cannot car case change
city come could country course cut day did different do does doing done don't down during each early
easy eight end enough even ever every eye face fact family far feel few find fine first five for form
four free friend from full gave get give go going gone good got great group had hand hard has have he
head hear heard help her here hers herself high him himself his hold home hour house how however i if
important in into is it its it's itself just keep kind knew know known large last late later least
leave left less let life light like line little live long look lot made make man many may maybe me
mean men might mind more morning most move much must my myself name near need never new next nice night
nine no none nor not nothing now number of off often old on once one only open or other our ours out
over own part people place plan play point put quite rather read real really right road room run said
same saw say see seem seen send set seven several she should show side since six small so some
someone something sometimes soon sound start still stop such sure take talk tell ten than thank thanks
that that's the their theirs them themselves then there there's these they they're thing things think
third this those though thought three through time to today together told too took toward town tried
true try turn two under until up upon us use used very want was way we we're well went were what
when where whether which while who whole whom whose why will with within without word words work
world would write wrong year yes yet you you're your yours yourself
accept except affect effect allowed aloud ate eight bare bear brake break buy by bye cell sell cite
sight site complement compliment dear deer die dye fair fare flour flower for four fore hear here hole
whole hour our its knew new know no knot not lead led loose lose made maid mail male meat meet one won
pair pear passed past peace piece plain plane principal principle rain reign rein right write rite
road rode role roll sale sail scene seen sea see sew so sow some sum son sun stair stare stationary
stationery steal steel tail tale than then their there they're threw through to too two wait weight
waste waist weak week wear where weather whether which witch whose who's wood would your you're
";

const NAME_WORDS_LIST: &str = "mark rob bill ray pat sue jack grant chase drew frank will may june april august rose art gene
dawn faith hope joy sky summer guy max nick don dean wade page cliff glen heath hunter carol rich sandy penny ruby
amber ivy lily jean bob sage reed lane cole ward bud buck dale rusty skip victor earl norm harry jerry";

/// Everyday words. A swap between two of these is grammar or wording, not a spelling to learn.
pub static COMMON: LazyLock<HashSet<&'static str>> = LazyLock::new(|| COMMON_WORDS.split_whitespace().collect());

/// Names that are also everyday words: at the start of a sentence they're probably the word ("Mark the date"),
/// and they're never learned as a "sounds like" (an alias "mark" for Marc would turn every "mark" into Marc).
pub static NAME_WORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| NAME_WORDS_LIST.split_whitespace().collect());

pub fn tokens(text: &str) -> Vec<String> {
    pyre::findall(&TOKEN, text).into_iter().map(str::to_string).collect()
}

fn letters(s: &str) -> String {
    pyre::sub_str(&NOT_WORD, s, "").to_lowercase()
}

/// Where the pasted words sit in the field's words, as a [start, end) range (None if not found).
pub fn locate(pasted: &[String], field: &[String]) -> Option<(usize, usize)> {
    if pasted.is_empty() {
        return None;
    }
    let f: Vec<String> = field.iter().map(|w| w.to_lowercase()).collect();
    let p: Vec<String> = pasted.iter().map(|w| w.to_lowercase()).collect();
    let blocks: Vec<_> = SequenceMatcher::new(&f, &p, false).get_matching_blocks().into_iter().filter(|b| b.size > 0).collect();
    if blocks.is_empty() {
        return None;
    }
    // the densest run of matches: start at the first block, keep blocks that follow closely
    let mut best: Option<(usize, usize, usize)> = None; // (matched, first, last) indices into blocks
    for (i, first) in blocks.iter().enumerate() {
        let (mut matched, mut last) = (first.size, i);
        for (k, b) in blocks.iter().enumerate().skip(i + 1) {
            let l = &blocks[last];
            if b.a as i64 - (l.a + l.size) as i64 > 3 {
                break;
            }
            matched += b.size;
            last = k;
        }
        if best.is_none_or(|(m, _, _)| matched > m) {
            best = Some((matched, i, last));
        }
    }
    let (matched, first, last) = best.unwrap();
    let (first, last) = (blocks[first], blocks[last]);
    if (matched as f64) < f64::max(1.0, 0.6 * pasted.len() as f64) {
        return None; // the paste isn't really in this box
    }
    let start = (first.a as i64 - first.b as i64).max(0) as usize;
    let end = (field.len() as i64).min(last.a as i64 + last.size as i64 + (pasted.len() as i64 - last.b as i64 - last.size as i64));
    Some((start, end.max(0) as usize))
}

const SUFFIXES: &[&str] = &["s", "es", "'s", "’s", "ed", "d", "ing", "er", "ers", "ly", "ies", "ied", "n't"];

/// One word is the other plus an ending ("meeting"/"meetings", "Brian"/"Brian's", "send"/"sending").
fn inflection(a: &str, b: &str) -> bool {
    // sorted((a, b), key=len): stable, so a comes first on equal lengths
    let (short, long) = if b.chars().count() < a.chars().count() { (b, a) } else { (a, b) };
    let cut = |s: &str| -> String {
        let mut c: Vec<char> = s.chars().collect();
        c.pop();
        c.into_iter().collect()
    };
    SUFFIXES.iter().any(|suf| {
        long == format!("{short}{suf}")
            || (short.ends_with('e') && long == format!("{}{suf}", cut(short)))
            || (short.ends_with('y') && long == format!("{}{suf}", cut(short)))
    })
}

/// True if `typed` is the user's spelling of a name or term Yappr wrote as `said` (both 1-3 words).
///
/// Only names and terms are learned: the new spelling must have a capital letter (not just the one every
/// sentence starts with), a digit or inner capitals. Plurals, tenses, possessives, contractions, regional
/// spellings, email addresses and everyday words are edits, not spellings.
pub fn is_respelling(said: &str, typed: &str, sentence_start: bool) -> bool {
    let (a, b) = (letters(said), letters(typed));
    if a.is_empty() || b.is_empty() || b.chars().count() < 2 || said == typed {
        return false;
    }
    if said.contains('@') || typed.contains('@') || !pyre::search(&ASCII_LETTER, typed) {
        return false; // addresses, numbers and symbols aren't spellings
    }
    let name_like = if pyre::search(&NAME_SHAPE, typed) {
        true // "iPhone", "McKenzie", "GPT4"
    } else {
        let tw = pyre::words(typed);
        let caps = tw.iter().filter(|w| pyre::first_is_upper(w)).count();
        // a sentence's first word has a capital anyway: there it only counts when it isn't an everyday word
        caps > 0 && !(sentence_start && tw.len() == 1 && COMMON.contains(typed.to_lowercase().as_str()))
    };
    if !name_like {
        return false;
    }
    if a == b {
        // only capitals changed: "iphone" -> "iPhone", but not "not" -> "NOT" for emphasis
        return !COMMON.contains(said.to_lowercase().as_str()) && pyre::search(&INNER_CAPS, typed);
    }
    let apos = |s: &str| s.contains('\'') || s.contains('’');
    if apos(typed) != apos(said) && !pyre::search(&O_NAME, typed) {
        return false; // "I will" -> "I'll"; but "Obrien" -> "O'Brien" is a name
    }
    let (sl, tl) = (said.to_lowercase(), typed.to_lowercase());
    if pyre::words(&sl).iter().all(|w| COMMON.contains(w)) && pyre::words(&tl).iter().all(|w| COMMON.contains(w)) {
        return false; // "their" -> "there", "then" -> "than": wording, not a name
    }
    if inflection(&a, &b) {
        return false;
    }
    let ratio = crate::difflib::ratio_str(&a, &b);
    if pyre::first_is_upper(said) && pyre::words(said).len() == 1 {
        return ratio >= 0.65; // name to name: "Brian" -> "Bryan" yes, "Brian" -> "Bruno" (another person) no
    }
    ratio >= 0.6 || (a.chars().next() == b.chars().next() && ratio >= 0.5)
}

fn non_equal_ops(a: &[String], b: &[String]) -> Vec<crate::difflib::Opcode> {
    SequenceMatcher::new(a, b, false).get_opcodes().into_iter().filter(|o| o.tag != Tag::Equal).collect()
}

/// The (said, typed) respellings the user made to `pasted` between two readings of the text box.
///
/// Empty when the edit was anything other than one or two small respellings inside the pasted text.
pub fn respellings(pasted: &str, before: &str, after: &str, heard: Option<&HashMap<String, String>>) -> Vec<(String, String)> {
    let (p, f0, f1) = (tokens(pasted), tokens(before), tokens(after));
    let Some((s0, e0)) = locate(&p, &f0) else { return vec![] };
    let ops = non_equal_ops(&f0, &f1);
    let inside: Vec<_> = ops
        .into_iter()
        .filter(|op| (op.i1 < e0 && op.i2 > s0) || (op.tag == Tag::Insert && s0 < op.i1 && op.i1 < e0))
        .collect();
    if inside.is_empty() || inside.len() > 2 {
        return vec![]; // nothing changed in the pasted words, or a bigger rewrite
    }
    let mut out = Vec::new();
    for op in inside {
        if op.tag != Tag::Replace || op.i1 < s0 || op.i2 > e0 {
            return vec![]; // added or deleted words, or an edit that spills outside what Yappr typed
        }
        if op.i2 - op.i1 > 3 || op.j2 - op.j1 > 2 {
            return vec![];
        }
        let said = f0[op.i1..op.i2].join(" ");
        let typed = f1[op.j1..op.j2].join(" ");
        let start = op.i1 == 0 || pyre::search(&ENDS_SENTENCE, &f0[op.i1 - 1]) || op.i1 == s0;
        // a word Yappr learned a moment ago is judged as the word it heard ("Brain" was "Brian")
        let judged = heard.and_then(|h| h.get(&said)).cloned().unwrap_or_else(|| said.clone());
        if is_respelling(&judged, &typed, start) {
            out.push((said, typed));
        }
        // a small word swap that isn't a spelling ("sent" -> "send") teaches nothing but doesn't block the other
    }
    out
}

/// Takes a learned change back out of a later version of the entries.
pub type UndoEntries = Box<dyn Fn(&[Entry]) -> Vec<Entry> + Send + Sync>;

/// New entries with `typed` spelled the user's way when `said` is heard, plus a function that takes that
/// change back out of a later version of the entries (for Undo).
pub fn add_to_dictionary(entries: &[Entry], said: &str, typed: &str) -> (Vec<Entry>, UndoEntries) {
    let alias = said.to_lowercase();
    let typed_low = typed.to_lowercase();
    let mut out: Vec<Entry> = entries.to_vec();
    // the old spelling must stop being a word of its own (an entry "Brian" would turn "Bryan" back)
    let mut removed: Vec<(String, String)> = Vec::new(); // (word, alias) taken off the old spelling's entry
    for e in out.iter_mut() {
        if e.word.to_lowercase() == alias && e.word != typed {
            for x in e.sounds_like.iter().filter(|x| x.to_lowercase() == typed_low) {
                removed.push((e.word.clone(), x.clone()));
            }
            e.sounds_like.retain(|x| x.to_lowercase() != typed_low);
        }
    }
    let idx = out.iter().position(|e| e.word == typed);
    let created = idx.is_none();
    let idx = idx.unwrap_or_else(|| {
        out.push(Entry { word: typed.to_string(), sounds_like: vec![] });
        out.len() - 1
    });
    // an everyday word ("mark", "sky") never becomes a "sounds like": the new spelling is kept as a word only
    let added_alias = alias != typed_low
        && !out[idx].sounds_like.iter().any(|x| x.to_lowercase() == alias)
        && !COMMON.contains(alias.as_str())
        && !NAME_WORDS.contains(alias.as_str());
    if added_alias {
        out[idx].sounds_like.push(alias.clone());
    }
    let typed = typed.to_string();
    let undo = move |current: &[Entry]| -> Vec<Entry> {
        let mut res = Vec::new();
        for e in current {
            let mut e = e.clone();
            if e.word == typed {
                if created {
                    continue;
                }
                if added_alias {
                    e.sounds_like.retain(|x| x.to_lowercase() != alias);
                }
            }
            let back: Vec<String> =
                removed.iter().filter(|(w, x)| *w == e.word && !e.sounds_like.contains(x)).map(|(_, x)| x.clone()).collect();
            e.sounds_like.extend(back);
            res.push(e);
        }
        res
    };
    (out, Box::new(undo))
}

/// The text box Yappr pasted into, as UI Automation (or a test) sees it.
pub trait TextSource: Send + Sync + 'static {
    type Element;
    /// The element with keyboard focus, if any.
    fn focused(&self) -> Option<Self::Element>;
    /// The element's text (None if it can't be read).
    fn element_text(&self, el: &Self::Element) -> Option<String>;
    /// Both are the same element.
    fn same(&self, a: &Self::Element, b: &Self::Element) -> bool;
}

/// Undo for a learned spelling (the toast's button).
pub type Undo = Arc<dyn Fn() + Send + Sync>;
/// (message, undo) -> shows the toast.
pub type OnLearned = Arc<dyn Fn(&str, Undo) + Send + Sync>;

/// How the watcher paces itself (seconds).
#[derive(Clone, Copy, Debug)]
pub struct Timings {
    pub poll_s: f64,
    /// after the first `fast_s` seconds: fixes come soon after a paste, and big documents are costly to read
    pub slow_poll_s: f64,
    pub fast_s: f64,
    /// the text must sit still this long before an edit counts (so "Bry" mid-typing isn't learned)
    pub settle_s: f64,
    pub watch_s: f64,
    /// let the paste land before the first reading
    pub land_s: f64,
}

impl Default for Timings {
    fn default() -> Self {
        Timings { poll_s: 0.6, slow_poll_s: 1.5, fast_s: 20.0, settle_s: 3.0, watch_s: 120.0, land_s: 0.35 }
    }
}

struct Inner<S: TextSource> {
    store: Arc<Store>,
    on_learned: OnLearned,
    source: Arc<S>,
    gen: AtomicU64,
    learned: Arc<Mutex<HashMap<String, (String, Undo)>>>, // spelling -> (word as heard, undo)
    timings: Mutex<Timings>,
}

/// Watches the text box Yappr just pasted into and learns the user's respellings.
pub struct Learner<S: TextSource> {
    inner: Arc<Inner<S>>,
}

impl<S: TextSource> Learner<S> {
    pub fn new(store: Arc<Store>, on_learned: OnLearned, source: Arc<S>) -> Self {
        Learner {
            inner: Arc::new(Inner {
                store,
                on_learned,
                source,
                gen: AtomicU64::new(0),
                learned: Arc::new(Mutex::new(HashMap::new())),
                timings: Mutex::new(Timings::default()),
            }),
        }
    }

    pub fn set_timings(&self, t: Timings) {
        *self.inner.timings.lock() = t;
    }

    pub fn stop(&self) {
        self.inner.gen.fetch_add(1, Ordering::SeqCst);
    }

    /// Start watching after a paste (stops any earlier watch).
    pub fn watch(&self, pasted: &str) {
        if !self.inner.store.settings().learn_from_edits || pasted.trim().is_empty() {
            return;
        }
        let gen = self.inner.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let inner = self.inner.clone();
        let pasted = pasted.to_string();
        let called = Instant::now(); // the paste lands `land_s` after this call, however late the thread starts
        let _ = std::thread::Builder::new().name("learn-watch".into()).spawn(move || {
            if let Err(e) = inner.watch_loop(pasted, gen, called) {
                log::error!("learn watcher failed: {e}");
            }
        });
    }
}

fn sleep_s(s: f64) {
    std::thread::sleep(Duration::from_secs_f64(s.max(0.0)));
}

impl<S: TextSource> Inner<S> {
    fn alive(&self, gen: u64) -> bool {
        gen == self.gen.load(Ordering::SeqCst)
    }

    fn watch_loop(self: &Arc<Self>, mut pasted: String, gen: u64, called: Instant) -> anyhow::Result<()> {
        let u = &self.source;
        let t = *self.timings.lock();
        LazyLock::force(&TOKEN); // compile before the first reading, not during it
        sleep_s(t.land_s - called.elapsed().as_secs_f64());
        let Some(el) = u.focused() else {
            log::info!("learn: can't see the pasted text in this app; not watching");
            return Ok(());
        };
        let before = u.element_text(&el).unwrap_or_default();
        if before.is_empty() || locate(&tokens(&pasted), &tokens(&before)).is_none() {
            log::info!("learn: can't see the pasted text in this app; not watching");
            return Ok(());
        }
        let mut before = before;
        self.learned.lock().clear();
        let start = Instant::now();
        let (mut last, mut last_change, mut judged) = (before.clone(), start, before.clone());
        let end = start + Duration::from_secs_f64(t.watch_s);
        while self.alive(gen) && Instant::now() < end {
            sleep_s(if start.elapsed().as_secs_f64() < t.fast_s { t.poll_s } else { t.slow_poll_s });
            let left = match u.focused() {
                Some(f) => !u.same(&f, &el),
                None => true,
            };
            let text = if left { None } else { u.element_text(&el) };
            if let Some(text) = text {
                if text != last {
                    last = text;
                    last_change = Instant::now();
                    continue;
                }
            }
            // leaving the box only counts what had already sat still (a half-typed word doesn't)
            if last_change.elapsed().as_secs_f64() >= t.settle_s && last != judged {
                let (p, b) = self.learn(&pasted, &before, &last)?;
                pasted = p;
                before = b;
                judged = last.clone(); // each settled state is judged once
            }
            if left {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Learn from the edit between `before` and `after`; returns the (pasted words, box text) to compare
    /// the next edit against.
    fn learn(self: &Arc<Self>, pasted: &str, before: &str, after: &str) -> anyhow::Result<(String, String)> {
        let heard_as: HashMap<String, String> = self.learned.lock().iter().map(|(k, v)| (k.clone(), v.0.clone())).collect();
        let found = respellings(pasted, before, after, Some(&heard_as));
        let mut pasted = pasted.to_string();
        for (said, typed) in &found {
            let mut heard = said.clone();
            let prior = self.learned.lock().remove(said);
            if let Some((h, undo_prior)) = prior {
                // the user changed a spelling learned moments ago ("Bry" -> "Bryan", "Brain" -> "Bryan"):
                // take the earlier one back and learn the new spelling for the word as it was heard
                heard = h;
                undo_prior();
            }
            let undo_entries: Arc<UndoEntries> = Arc::new(self.store.update_dictionary(|e| add_to_dictionary(e, &heard, typed))?);
            let done = Arc::new(Mutex::new(false));
            // Undo outlives the watch (the toast keeps it): hold the store, not the watcher
            let store = self.store.clone();
            let learned = Arc::downgrade(&self.learned);
            let typed_c = typed.clone();
            let do_undo: Undo = Arc::new(move || {
                {
                    let mut d = done.lock();
                    if *d {
                        return; // Undo on the toast and a later re-edit must not take it back twice
                    }
                    *d = true;
                }
                if let Some(l) = learned.upgrade() {
                    l.lock().remove(&typed_c);
                }
                let ue = undo_entries.clone();
                if let Err(e) = store.update_dictionary(|e| (ue(e), ())) {
                    log::error!("undo of a learned spelling failed: {e}");
                }
            });
            self.learned.lock().insert(typed.clone(), (heard.clone(), do_undo.clone()));
            log::info!("learned a spelling from an edit");
            (self.on_learned)(&format!("Added {typed} to dictionary"), do_undo);
            let re = pyre::cached(&format!(r"(?<!\w){}(?!\w)", pyre::escape(said)));
            pasted = pyre::sub_str(&re, &pasted, typed);
        }
        if !found.is_empty() {
            return Ok((pasted, after.to_string()));
        }
        if one_word_swap(&pasted, before, after) {
            return Ok((pasted, before.to_string())); // maybe a word still being typed ("Bry"): judge it against the original later
        }
        Ok((rebase(&pasted, after), after.to_string()))
    }
}

fn one_word_swap(pasted: &str, before: &str, after: &str) -> bool {
    let (tb, ta) = (tokens(before), tokens(after));
    let Some(span) = locate(&tokens(pasted), &tb) else { return false };
    let ops = non_equal_ops(&tb, &ta);
    if !(ops.len() == 1 && ops[0].tag == Tag::Replace && span.0 <= ops[0].i1 && ops[0].i2 <= span.1) {
        return false;
    }
    let op = ops[0];
    if op.i2 - op.i1 != 1 || op.j2 - op.j1 != 1 {
        return false;
    }
    let (old, new) = (&tb[op.i1], &ta[op.j1]);
    let first_low = |s: &str| s.chars().next().map(|c| c.to_lowercase().collect::<String>());
    new.chars().count() < old.chars().count() && first_low(new) == first_low(old) // looks half-typed ("Bry" for "Brian")
}

/// After an edit that taught nothing, keep watching the pasted words as they now read.
fn rebase(pasted: &str, after: &str) -> String {
    let (p, f) = (tokens(pasted), tokens(after));
    match locate(&p, &f) {
        Some((s, e)) => f[s..e].join(" "),
        None => pasted.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleanup::apply_dictionary;

    const P: &str = "Thanks Brian, I'll send the deck to Kaitlyn before Friday.";
    const Q: &str = "I'll send the meeting notes to Brian tomorrow.";

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    fn e(word: &str, sl: &[&str]) -> Entry {
        Entry { word: word.into(), sounds_like: sl.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn respellings_are_learned() {
        let hi = format!("Hi all,\n{P}\nBest");
        let cases: Vec<(String, String, Vec<(&str, &str)>)> = vec![
            (P.into(), P.replace("Brian", "Bryan"), vec![("Brian", "Bryan")]),
            (P.into(), P.replace("Kaitlyn", "Caitlin"), vec![("Kaitlyn", "Caitlin")]),
            (hi.clone(), hi.replace("Brian", "Bryan"), vec![("Brian", "Bryan")]),
            ("We moved the cluster to cooper netties last week.".into(), "We moved the cluster to Kubernetes last week.".into(), vec![("cooper netties", "Kubernetes")]),
            ("My new iphone is great.".into(), "My new iPhone is great.".into(), vec![("iphone", "iPhone")]),
            ("Ask Mackenzie about it.".into(), "Ask McKenzie about it.".into(), vec![("Mackenzie", "McKenzie")]),
            (P.into(), P.replace("Brian", "Bryan").replace("Kaitlyn", "Caitlin"), vec![("Brian", "Bryan"), ("Kaitlyn", "Caitlin")]),
            ("Meet with Shawn at Acme.".into(), "Meet with Sean at Acme.".into(), vec![("Shawn", "Sean")]),
            ("Brian said hi.".into(), "Bryan said hi.".into(), vec![("Brian", "Bryan")]),
            ("Brian, can you send the deck?".into(), "Bryan, can you send the deck?".into(), vec![("Brian", "Bryan")]),
            ("We use nasa data.".into(), "We use NASA data.".into(), vec![("nasa", "NASA")]),
        ];
        for (before, after, want) in cases {
            let pasted = if before.contains(P) { P.to_string() } else { before.clone() };
            assert_eq!(respellings(&pasted, &before, &after, None), pairs(&want), "{before} -> {after}");
        }
    }

    #[test]
    fn other_edits_teach_nothing() {
        let cases: Vec<(String, String, &str)> = vec![
            (P.into(), "Thanks, I'll get the slides over to the whole team on Monday.".into(), "rewrite"),
            (P.into(), P.replace("send the deck to Kaitlyn", "share the slides with everyone"), "partial rewrite"),
            (P.into(), P.replace(" before Friday", ""), "deletion"),
            (P.into(), "".into(), "cleared the box"),
            (P.into(), P.replace("Friday", "Friday morning"), "added word"),
            (P.into(), format!("{P} Let me know if anything changes."), "added sentence"),
            ("I think their going to love it.".into(), "I think they're going to love it.".into(), "grammar"),
            ("It's better then last time.".into(), "It's better than last time.".into(), "then/than"),
            ("Send it to the team.".into(), "Send it to the group.".into(), "synonym"),
            ("Thanks Brian.".into(), "Thanks Brian!".into(), "punctuation"),
            ("brian said hi.".into(), "Brian said hi.".into(), "capitalising a sentence start"),
            ("We need 3 copies.".into(), "We need 4 copies.".into(), "a number"),
            ("Send the deck to Kaitlyn.".into(), "Send the deck to Steve.".into(), "a different person"),
            (Q.into(), Q.replace("meeting notes", "meetings notes"), "plural"),
            (Q.into(), Q.replace("notes", "note"), "singular"),
            (Q.into(), Q.replace("send", "sent"), "tense"),
            (Q.into(), Q.replace("Brian", "Brian's"), "possessive"),
            ("I walked to work.".into(), "I walking to work.".into(), "-ing"),
            ("Please schedule it.".into(), "Please scheduled it.".into(), "-ed"),
            ("I will call you.".into(), "I'll call you.".into(), "contraction"),
            ("That was a great talk.".into(), "That was a grand talk.".into(), "synonym"),
            ("I like the color.".into(), "I like the colour.".into(), "regional spelling"),
            ("We should analyze it.".into(), "We should analyse it.".into(), "regional spelling"),
            ("The organization grew.".into(), "The organisation grew.".into(), "regional spelling"),
            (Q.into(), Q.replace("tomorrow", "tomorow"), "a typo the user made"),
            ("Write to bryan.kim@example.com today.".into(), "Write to bryan.kim@example.com.au today.".into(), "editing an email address"),
            ("Great, see you there.".into(), "Grand, see you there.".into(), "first word of a sentence, capitalised anyway"),
            ("Please do not merge it yet.".into(), "Please do NOT merge it yet.".into(), "capitals for emphasis"),
            ("That is very good.".into(), "That is VERY good.".into(), "capitals for emphasis"),
            (P.into(), P.replace("Kaitlyn", "Katie"), "a different person with a similar name"),
            (P.into(), P.replace("Brian", "Bruno"), "a different person"),
        ];
        for (before, after, why) in cases {
            assert_eq!(respellings(&before, &before, &after, None), vec![], "{why}");
        }
    }

    #[test]
    fn fixing_my_own_typo_outside_the_paste_teaches_nothing() {
        let mine = "Hey Jon, quick qeustion about the invoice.";
        let before = format!("{mine} {P}");
        let after = before.replace("qeustion", "question").replace("Jon", "John");
        assert_eq!(respellings(P, &before, &after, None), vec![]);
    }

    #[test]
    fn paste_not_in_box_teaches_nothing() {
        assert_eq!(respellings(P, "Something else entirely.", "Something else entirely!", None), vec![]);
    }

    #[test]
    fn learned_spelling_is_used_next_time() {
        let (entries, _) = add_to_dictionary(&[], "Brian", "Bryan");
        assert_eq!(entries, vec![e("Bryan", &["brian"])]);
        assert_eq!(apply_dictionary("Ask Brian and brian.", &entries), "Ask Bryan and Bryan.");
    }

    #[test]
    fn a_name_that_is_an_everyday_word_never_rewrites_that_word() {
        for (said, typed, text) in [
            ("Mark", "Marc", "please mark the date and add a question mark"),
            ("Sky", "Skye", "the sky is blue"),
            ("Max", "Maxx", "set it to max volume"),
        ] {
            let (entries, _) = add_to_dictionary(&[], said, typed);
            assert_eq!(entries, vec![e(typed, &[])]); // kept as a spelling, not as a "sounds like"
            assert_eq!(apply_dictionary(text, &entries), text);
        }
    }

    #[test]
    fn undo_removes_the_entry_completely() {
        let old = vec![e("Acme", &["akmi"])];
        let (entries, undo) = add_to_dictionary(&old, "Brian", "Bryan");
        assert_eq!(undo(&entries), old);
        // an existing entry only loses the alias that was added
        let old2 = vec![e("Bryan", &["bry an"])];
        let (entries, undo) = add_to_dictionary(&old2, "Brian", "Bryan");
        assert_eq!(entries, vec![e("Bryan", &["bry an", "brian"])]);
        assert_eq!(undo(&entries), old2);
    }

    #[test]
    fn undo_puts_back_what_it_took_from_a_hand_added_entry() {
        let old = vec![e("Brian", &["bryan"])];
        let (entries, undo) = add_to_dictionary(&old, "Brian", "Bryan");
        assert_eq!(undo(&entries), old);
    }

    #[test]
    fn old_spelling_entry_cannot_undo_the_new_one() {
        let old = vec![e("Brian", &["bryan"])];
        let (entries, _) = add_to_dictionary(&old, "Brian", "Bryan");
        assert_eq!(apply_dictionary("Thanks Brian.", &entries), "Thanks Bryan.");
    }

    #[test]
    fn two_fixes_at_once_learn_only_the_name() {
        let p2 = "Thanks Brian, I'll sent the deck.";
        assert_eq!(respellings(p2, p2, "Thanks Bryan, I'll send the deck.", None), pairs(&[("Brian", "Bryan")]));
    }

    // ---- the watcher, over a scripted text box ----
    #[derive(Clone, Copy, PartialEq)]
    enum El {
        Box,
        Other,
    }

    struct FakeUia {
        t0: Instant,
        script: Vec<(f64, String)>,
        leave_at: Option<f64>,
    }

    impl TextSource for FakeUia {
        type Element = El;
        fn focused(&self) -> Option<El> {
            let t = self.t0.elapsed().as_secs_f64();
            Some(if self.leave_at.is_some_and(|l| t >= l) { El::Other } else { El::Box })
        }
        fn element_text(&self, _el: &El) -> Option<String> {
            let t = self.t0.elapsed().as_secs_f64();
            self.script.iter().rev().find(|(at, _)| t >= *at).map(|(_, s)| s.clone())
        }
        fn same(&self, a: &El, b: &El) -> bool {
            a == b
        }
    }

    type Toasts = Arc<Mutex<Vec<(String, Undo)>>>;

    fn learner(script: Vec<(f64, String)>, leave_at: Option<f64>, settings_on: bool, watch_s: f64) -> (Arc<Store>, Toasts, Learner<FakeUia>) {
        let store = Arc::new(Store::new(Some(crate::storage::tmp_dir("learn"))));
        store.update_settings(|s| s.learn_from_edits = settings_on);
        let toasts: Toasts = Arc::new(Mutex::new(Vec::new()));
        let t2 = toasts.clone();
        let src = Arc::new(FakeUia { t0: Instant::now(), script, leave_at });
        let ln = Learner::new(store.clone(), Arc::new(move |m: &str, u: Undo| t2.lock().push((m.to_string(), u))), src);
        ln.set_timings(Timings { poll_s: 0.05, settle_s: 0.3, watch_s, ..Timings::default() });
        (store, toasts, ln)
    }

    fn run(script: Vec<(f64, String)>, leave_at: Option<f64>, settings_on: bool) -> (Arc<Store>, Toasts) {
        let (store, toasts, ln) = learner(script, leave_at, settings_on, 2.0);
        ln.watch(P);
        std::thread::sleep(Duration::from_secs_f64(2.6));
        ln.stop();
        (store, toasts)
    }

    fn s(at: f64, t: &str) -> (f64, String) {
        (at, t.to_string())
    }

    #[test]
    fn watcher_learns_after_typing_settles_and_undo_works() {
        // typing "Bryan" letter by letter: the half-typed "Bry" must not be learned
        let script = vec![s(0.0, P), s(0.6, &P.replace("Brian", "B")), s(0.7, &P.replace("Brian", "Bry")), s(0.8, &P.replace("Brian", "Bryan"))];
        let (store, toasts) = run(script, None, true);
        assert_eq!(*store.dictionary(), vec![e("Bryan", &["brian"])]);
        assert_eq!(toasts.lock().iter().map(|(m, _)| m.clone()).collect::<Vec<_>>(), vec!["Added Bryan to dictionary"]);
        let undo = toasts.lock()[0].1.clone();
        undo();
        assert_eq!(*store.dictionary(), vec![]);
    }

    #[test]
    fn a_new_dictation_stops_watching_the_last_paste() {
        // the app calls stop() when a dictation starts; a fix made after that belongs to nobody
        let (store, toasts, ln) = learner(vec![s(0.0, P), s(0.9, &P.replace("Brian", "Bryan"))], None, true, 2.0);
        ln.watch(P);
        std::thread::sleep(Duration::from_millis(500));
        ln.stop();
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(*store.dictionary(), vec![]);
        assert!(toasts.lock().is_empty());
    }

    #[test]
    fn half_typed_word_left_to_sit_is_replaced_by_the_finished_one() {
        // "Bry" sits still long enough to count, then gets finished: only Bryan stays learned
        let script = vec![s(0.0, P), s(0.4, &P.replace("Brian", "Bry")), s(1.2, &P.replace("Brian", "Bryan"))];
        let (store, _) = run(script, None, true);
        assert_eq!(*store.dictionary(), vec![e("Bryan", &["brian"])]);
    }

    #[test]
    fn a_slip_then_a_fix_never_learns_from_its_own_result() {
        let script = vec![s(0.0, P), s(0.4, &P.replace("Brian", "Brain")), s(1.2, &P.replace("Brian", "Bryan"))];
        let (store, _) = run(script, None, true);
        assert_eq!(*store.dictionary(), vec![e("Bryan", &["brian"])]);
        assert_eq!(apply_dictionary("My brain hurts, ask Brian.", &store.dictionary()), "My brain hurts, ask Bryan.");
    }

    #[test]
    fn a_learned_spelling_survives_the_sentence_being_deleted() {
        let script = vec![s(0.0, P), s(0.4, &P.replace("Brian", "Bryan")), s(1.2, "See you Friday.")];
        let (store, _) = run(script, None, true);
        assert_eq!(*store.dictionary(), vec![e("Bryan", &["brian"])]);
    }

    #[test]
    fn undo_then_hand_added_entry_is_never_removed_by_a_later_edit() {
        let script = vec![s(0.0, P), s(0.4, &P.replace("Brian", "Bryan")), s(1.6, &P.replace("Brian", "Bryn"))];
        let (store, toasts, ln) = learner(script, None, true, 2.4);
        ln.watch(P);
        std::thread::sleep(Duration::from_secs_f64(1.1));
        let undo = toasts.lock()[0].1.clone();
        undo(); // the user clicks Undo
        store
            .update_dictionary(|e| {
                let mut v = e.to_vec();
                v.push(Entry { word: "Bryan".into(), sounds_like: vec![] });
                (v, ())
            })
            .unwrap(); // and adds it by hand
        std::thread::sleep(Duration::from_secs_f64(2.0));
        ln.stop();
        assert!(store.dictionary().contains(&e("Bryan", &[])));
    }

    #[test]
    fn a_grammar_fix_first_doesnt_stop_a_name_fix_after_it() {
        let p2 = "Thanks Brian, I'll sent the deck.";
        for first in [p2.replace("sent", "send"), p2.replace("deck", "slides")] {
            let script = vec![s(0.0, p2), s(0.4, &first), s(1.2, &first.replace("Brian", "Bryan"))];
            let (store, _, ln) = learner(script, None, true, 2.0);
            ln.watch(p2);
            std::thread::sleep(Duration::from_secs_f64(2.4));
            ln.stop();
            assert_eq!(*store.dictionary(), vec![e("Bryan", &["brian"])], "{first}");
        }
    }

    #[test]
    fn watcher_off_switch() {
        let (store, toasts) = run(vec![s(0.0, P), s(0.6, &P.replace("Brian", "Bryan"))], None, false);
        assert!(store.dictionary().is_empty() && toasts.lock().is_empty());
    }

    #[test]
    fn leaving_the_box_stops_watching_it() {
        // the user clicks away before fixing anything: a later change in that box teaches nothing
        let script = vec![s(0.0, P), s(0.4, P), s(1.2, &P.replace("Brian", "Bryan"))];
        let (store, toasts) = run(script, Some(0.8), true);
        assert!(store.dictionary().is_empty() && toasts.lock().is_empty());
    }
}
