//! Kokoro 82M v1.0 on ONNX Runtime: the parts of kokoro-onnx 0.6.1 that `Kokoro.create(text,
//! voice=style, speed)` runs for this model (no duration output, so no timed pauses): vocab filter,
//! batches of <= 510 phonemes balanced like `chunker.split_phonemes`, style row
//! `voice[min(len(tokens), N) - 1]`, input `[0, *tokens, 0]`, librosa-style trim (top_db 60, frame
//! 2048, hop 512) of every batch and `pause_after` silence between batches (0.25 s / 0.1 s).

use anyhow::{anyhow, bail, Context, Result};
use once_cell::sync::Lazy;
use ort::session::{RunOptions, Session};
use ort::value::Tensor;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

pub const MAX_PHONEME_LENGTH: usize = 510;
pub const SAMPLE_RATE: usize = 24_000;
pub const SENTENCE_MARKS: &str = ".!?…";
pub const CLAUSE_MARKS: &str = ",;:";
pub const STYLE_DIM: usize = 256;

/// kokoro-onnx's DEFAULT_VOCAB (config.json; the ONNX export carries no embedded vocab).
pub static VOCAB: Lazy<HashMap<char, i64>> = Lazy::new(|| {
    let m: HashMap<String, i64> = serde_json::from_str(include_str!("../data/kokoro_vocab.json")).unwrap();
    m.into_iter().map(|(k, v)| (k.chars().next().unwrap(), v)).collect()
});

pub fn in_vocab(c: char) -> bool {
    VOCAB.contains_key(&c)
}

pub fn tokenize(phonemes: &str) -> Result<Vec<i64>> {
    if phonemes.chars().count() > MAX_PHONEME_LENGTH {
        bail!("text is too long, must be less than {MAX_PHONEME_LENGTH} phonemes");
    }
    Ok(phonemes.chars().filter_map(|c| VOCAB.get(&c).copied()).collect())
}

// ------------------------------------------------------------------ batching (chunker.py)

fn is_ws(c: char) -> bool {
    crate::pyre::is_space(c)
}

/// re.split(r"(?<=[marks])\s+") / re.split(r"\s+") on a char vector
fn split_at(s: &[char], after: Option<&str>) -> Vec<Vec<char>> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if is_ws(c) && after.map_or(true, |m| i > 0 && m.contains(s[i - 1])) {
            let mut j = i;
            while j < s.len() && is_ws(s[j]) {
                j += 1;
            }
            out.push(std::mem::take(&mut cur));
            i = j;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    out.push(cur);
    out
}

fn strip_chars(s: &[char]) -> Vec<char> {
    let a = s.iter().position(|c| !is_ws(*c)).unwrap_or(s.len());
    let b = s.iter().rposition(|c| !is_ws(*c)).map_or(a, |p| p + 1);
    s[a..b.max(a)].to_vec()
}

fn atoms(ph: &[char], max_length: usize, level: usize, out: &mut Vec<Vec<char>>) {
    if ph.len() <= max_length {
        if !ph.is_empty() {
            out.push(ph.to_vec());
        }
        return;
    }
    let bounds = [Some(SENTENCE_MARKS), Some(CLAUSE_MARKS), None];
    for (index, b) in bounds.iter().enumerate().skip(level) {
        let pieces = split_at(ph, *b);
        if pieces.len() > 1 {
            for p in pieces {
                atoms(&strip_chars(&p), max_length, index + 1, out);
            }
            return;
        }
    }
    for chunk in ph.chunks(max_length) {
        out.push(chunk.to_vec());
    }
}

fn pack(lengths: &[usize], limit: usize) -> Vec<(usize, usize)> {
    let mut batches = Vec::new();
    let (mut start, mut size) = (0usize, 0usize);
    for (index, &length) in lengths.iter().enumerate() {
        let candidate = if index == start { length } else { size + 1 + length };
        if candidate > limit && index > start {
            batches.push((start, index));
            start = index;
            size = length;
        } else {
            size = candidate;
        }
    }
    if !lengths.is_empty() {
        batches.push((start, lengths.len()));
    }
    batches
}

/// `chunker.split_phonemes`: balanced batches of at most `max_length` phonemes.
pub fn split_phonemes(phonemes: &str, max_length: usize) -> Vec<String> {
    let chars: Vec<char> = phonemes.chars().collect();
    let mut at = Vec::new();
    atoms(&strip_chars(&chars), max_length, 0, &mut at);
    if at.is_empty() {
        return vec![];
    }
    let lengths: Vec<usize> = at.iter().map(|a| a.len()).collect();
    let fewest = pack(&lengths, max_length).len();
    let (mut low, mut high) = (*lengths.iter().max().unwrap(), max_length);
    while low < high {
        let middle = (low + high) / 2;
        if pack(&lengths, middle).len() <= fewest {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    pack(&lengths, low)
        .into_iter()
        .map(|(s, e)| at[s..e].iter().map(|a| a.iter().collect::<String>()).collect::<Vec<_>>().join(" "))
        .collect()
}

/// `chunker.pause_after`
pub fn pause_after(phonemes: &str, sentence: f64, clause: f64) -> f64 {
    match phonemes.trim_end_matches(is_ws).chars().last() {
        Some(c) if SENTENCE_MARKS.contains(c) => sentence,
        Some(c) if CLAUSE_MARKS.contains(c) => clause,
        _ => 0.0,
    }
}

// ------------------------------------------------------------------ trim (librosa)

/// numpy's pairwise summation for float32 (what `np.mean` uses along a contiguous axis).
fn pairwise_sum(a: &[f32]) -> f32 {
    let n = a.len();
    if n < 8 {
        let mut res = -0.0f32;
        for &x in a {
            res += x;
        }
        res
    } else if n <= 128 {
        let mut r = [0f32; 8];
        r.copy_from_slice(&a[..8]);
        let mut i = 8;
        while i < n - (n % 8) {
            for j in 0..8 {
                r[j] += a[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        while i < n {
            res += a[i];
            i += 1;
        }
        res
    } else {
        let mut n2 = n / 2;
        n2 -= n2 % 8;
        pairwise_sum(&a[..n2]) + pairwise_sum(&a[n2..])
    }
}

/// `librosa.effects.trim(y, top_db=60, frame_length=2048, hop_length=512)` -> (start, end)
pub fn trim_bounds(y: &[f32]) -> (usize, usize) {
    const FRAME: usize = 2048;
    const HOP: usize = 512;
    let mut padded = vec![0f32; y.len() + FRAME];
    padded[FRAME / 2..FRAME / 2 + y.len()].copy_from_slice(y);
    let n_frames = 1 + (padded.len() - FRAME) / HOP;
    let mut sq = vec![0f32; FRAME];
    let mut rms = Vec::with_capacity(n_frames);
    for f in 0..n_frames {
        let fr = &padded[f * HOP..f * HOP + FRAME];
        for (d, &x) in sq.iter_mut().zip(fr) {
            *d = x * x;
        }
        let power = pairwise_sum(&sq) / FRAME as f32;
        rms.push(power.sqrt());
    }
    let ref_v = rms.iter().cloned().fold(f32::MIN, f32::max).abs();
    let amin = 1e-10f32;
    let ref_db = 10.0f32 * (amin.max(ref_v * ref_v)).log10();
    let mut first = None;
    let mut last = None;
    for (i, &m) in rms.iter().enumerate() {
        let p = m * m;
        let db = 10.0f32 * amin.max(p).log10() - ref_db;
        if db > -60.0 {
            first.get_or_insert(i);
            last = Some(i);
        }
    }
    match (first, last) {
        (Some(a), Some(b)) => (a * HOP, ((b + 1) * HOP).min(y.len())),
        _ => (0, 0),
    }
}

// ------------------------------------------------------------------ model

/// ort allows one environment per process, and speech recognition shares this exe: use its environment.
fn environment() -> Result<&'static ort::environment::Environment> {
    yappr_asr::ort_env()
}

/// Voice styles: float32 [N, 1, 256] per voice, as in voices/<name>.bin.
pub struct Style {
    pub rows: usize,
    pub data: Vec<f32>,
}

impl Style {
    pub fn load(path: &Path) -> Result<Style> {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        if bytes.len() % (4 * STYLE_DIM) != 0 || bytes.is_empty() {
            bail!("bad voice file {}", path.display());
        }
        let data: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        Ok(Style { rows: data.len() / STYLE_DIM, data })
    }

    /// One style vector per phoneme count, so n phonemes use row n - 1.
    pub fn row(&self, n_tokens: usize) -> &[f32] {
        let r = n_tokens.min(self.rows).max(1) - 1;
        &self.data[r * STYLE_DIM..(r + 1) * STYLE_DIM]
    }
}

/// Error raised when a run was terminated through its RunOptions.
#[derive(Debug)]
pub struct Terminated;
impl std::fmt::Display for Terminated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "synthesis cancelled")
    }
}
impl std::error::Error for Terminated {}

pub struct Model {
    session: Mutex<Session>,
}

impl Model {
    /// Same options as Python: CPU, `intra_op_num_threads = threads`, memory arena on (default),
    /// default graph optimisations.
    pub fn load(path: &Path, threads: usize) -> Result<Model> {
        let env = environment()?;
        let session = Session::builder(env)
            .map_err(|e| anyhow!("{e}"))?
            .with_intra_threads(threads)
            .map_err(|e| anyhow!("{e}"))?
            .commit_from_file(path)
            .map_err(|e| anyhow!("loading {}: {e}", path.display()))?;
        Ok(Model { session: Mutex::new(session) })
    }

    /// One forward pass: `[0, *tokens, 0]`, style row, speed -> waveform.
    pub fn infer(&self, tokens: &[i64], style: &[f32], speed: f32, opts: &RunOptions) -> Result<Vec<f32>> {
        let mut ids = Vec::with_capacity(tokens.len() + 2);
        ids.push(0i64);
        ids.extend_from_slice(tokens);
        ids.push(0);
        let n = ids.len();
        let t_ids = Tensor::from_array(([1usize, n], ids)).map_err(|e| anyhow!("{e}"))?;
        let t_style = Tensor::from_array(([1usize, STYLE_DIM], style.to_vec())).map_err(|e| anyhow!("{e}"))?;
        let t_speed = Tensor::from_array(([1usize], vec![speed])).map_err(|e| anyhow!("{e}"))?;
        let mut sess = self.session.lock();
        let out = sess
            .run_with_options(ort::inputs!["input_ids" => t_ids, "style" => t_style, "speed" => t_speed], opts)
            .map_err(|e| {
                let msg = e.to_string();
                if msg.to_ascii_lowercase().contains("terminat") {
                    anyhow::Error::new(Terminated)
                } else {
                    anyhow!("onnxruntime run: {msg}")
                }
            })?;
        let (_, audio) = out[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
        Ok(audio.to_vec())
    }
}

/// `Kokoro.create(phonemes, is_phonemes=True)` minus phonemization: batches, trim, pauses.
pub fn synth_phonemes(
    model: &Model,
    phonemes: &str,
    style: &Style,
    speed: f64,
    opts: &RunOptions,
    terminated: &dyn Fn() -> bool,
    sentence_pause: f64,
    clause_pause: f64,
) -> Result<Vec<f32>> {
    if !(0.5..=2.0).contains(&speed) {
        bail!("Speed should be between 0.5 and 2.0, got {speed}");
    }
    // Newlines are not in the vocabulary: join every whitespace run into one space
    let phonemes = crate::pyre::split_ws(phonemes).join(" ");
    let batches = split_phonemes(&phonemes, MAX_PHONEME_LENGTH);
    if batches.is_empty() {
        bail!("Nothing to synthesize, produced no phonemes");
    }
    let mut out: Vec<f32> = Vec::new();
    let last = batches.len() - 1;
    for (i, batch) in batches.iter().enumerate() {
        if terminated() {
            return Err(anyhow::Error::new(Terminated));
        }
        let tokens = tokenize(batch)?;
        if tokens.is_empty() {
            bail!("No phonemes of {batch:?} are in the model vocabulary");
        }
        let audio = model.infer(&tokens, style.row(tokens.len()), speed as f32, opts)?;
        let (a, b) = trim_bounds(&audio);
        out.extend_from_slice(&audio[a..b]);
        if i != last {
            let pause = pause_after(batch, sentence_pause, clause_pause);
            if pause > 0.0 {
                out.extend(std::iter::repeat(0f32).take((pause * SAMPLE_RATE as f64) as usize));
            }
        }
    }
    Ok(out)
}

pub type SharedModel = Arc<Model>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batches_balance_and_respect_limit() {
        let s = (0..120).map(|i| format!("wɝd{i}")).collect::<Vec<_>>().join(" ") + ". ænd mɔɹ, ænd mɔɹ";
        let b = split_phonemes(&s, 510);
        assert!(b.iter().all(|x| x.chars().count() <= 510));
        assert_eq!(b.join(" "), crate::pyre::split_ws(&s).join(" "));
        assert_eq!(split_phonemes("  ", 510), Vec::<String>::new());
    }

    #[test]
    fn pause_marks() {
        assert_eq!(pause_after("həloʊ. ", 0.25, 0.1), 0.25);
        assert_eq!(pause_after("həloʊ,", 0.25, 0.1), 0.1);
        assert_eq!(pause_after("həloʊ", 0.25, 0.1), 0.0);
    }

    #[test]
    fn trim_silent_and_loud() {
        assert_eq!(trim_bounds(&vec![0.0; 5000]), (0, 5000)); // librosa keeps an all-silent signal
        let mut y = vec![0.0f32; 24000];
        for (i, v) in y.iter_mut().enumerate().skip(8000).take(8000) {
            *v = (i as f32 * 0.05).sin() * 0.5;
        }
        let (a, b) = trim_bounds(&y);
        assert!(a <= 8000 && a >= 6000 && b >= 16000 && b <= 18000, "{a} {b}");
    }
}
