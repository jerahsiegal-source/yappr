//! Audio maths (port of yappr/audio.py's `SR`, `rms`, `find_cut`, `trim_silence` and meeting.py's
//! `Resampler`).
//!
//! Audio is 16 kHz mono f32, as in the Python app. The maths mirrors NumPy step by step
//! (`np.percentile`'s linear interpolation, `np.convolve(..., "valid")` incl. its argument swap,
//! `np.interp`, Python's float floor division) so cuts, trims and resampled output match the
//! Python app; float sums are done in f64, so values agree with NumPy's float32 results to ~1e-6.

/// Sample rate used everywhere (dictation, meetings, speech recognition).
pub const SR: usize = 16_000;
/// Microphone block: 100 ms.
pub const BLOCK: usize = 1_600;

/// Root-mean-square level; 0 for an empty slice.
pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    let s: f64 = x.iter().map(|&v| (v as f64) * (v as f64)).sum();
    ((s / x.len() as f64) as f32).sqrt()
}

/// `np.percentile(np.abs(audio[::4]), q)` with NumPy's default linear method.
fn percentile_abs_every4(audio: &[f32], q: f64) -> f64 {
    let mut v: Vec<f32> = audio.iter().step_by(4).map(|x| x.abs()).collect();
    if v.is_empty() {
        return f64::NAN;
    }
    let n = v.len();
    let idx = q / 100.0 * (n - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = (lo + 1).min(n - 1);
    let g = idx - lo as f64;
    let cmp = |a: &f32, b: &f32| a.total_cmp(b);
    let (_, a, rest) = v.select_nth_unstable_by(lo, cmp);
    let a = *a as f64;
    let b = if hi == lo { a } else { rest.iter().copied().min_by(cmp).map(|x| x as f64).unwrap_or(a) };
    let d = b - a;
    if g >= 0.5 {
        b - d * (1.0 - g)
    } else {
        a + d * g
    }
}

/// Python's `a[i:j]` for possibly negative `i`/`j` (step 1).
fn py_slice(a: &[f32], i: i64, j: i64) -> &[f32] {
    let n = a.len() as i64;
    let norm = |k: i64| if k < 0 { (k + n).max(0) } else { k.min(n) };
    let (s, e) = (norm(i), norm(j));
    if s >= e {
        &a[0..0]
    } else {
        &a[s as usize..e as usize]
    }
}

/// `find_cut` with Python's defaults (search 2.5 s, pause ≥ 0.6 s, adaptive silence level).
pub fn find_cut(audio: &[f32], min_len: usize) -> Option<usize> {
    find_cut_with(audio, min_len, 2.5, 0.6, None)
}

/// A sample index in the middle of a real pause near the end of `audio`, or None.
///
/// Only cuts after `min_len` samples. Looks for runs of quiet 50 ms windows lasting at least
/// `min_pause_s` in the last `search_s` seconds, picks the longest, and cuts in its middle, so
/// segments end where the speaker actually paused (usually a sentence break).
pub fn find_cut_with(audio: &[f32], min_len: usize, search_s: f64, min_pause_s: f64, silence: Option<f64>) -> Option<usize> {
    let n = audio.len() as i64;
    let hop = (SR / 20) as i64;
    let min_len = min_len as i64;
    if n < min_len + hop {
        return None;
    }
    let start = (min_len - ((min_pause_s * SR as f64) as i64).div_euclid(2)).max(n - (search_s * SR as f64) as i64);
    let mut levels: Vec<(f64, i64)> = Vec::new();
    let mut i = start;
    while i < n - hop + 1 {
        levels.push((rms(py_slice(audio, i, i + hop)) as f64, i));
        i += hop;
    }
    if levels.is_empty() {
        return None;
    }
    let threshold = match silence {
        Some(s) => s,
        None => 0.004f64.max(0.12 * percentile_abs_every4(audio, 95.0)),
    };
    let mut best: Option<Vec<i64>> = None;
    let mut run: Vec<i64> = Vec::new();
    levels.push((1e9, n));
    for (lv, i) in levels {
        if lv <= threshold {
            run.push(i);
            continue;
        }
        if !run.is_empty()
            && ((run.len() as i64 * hop) as f64 >= min_pause_s * SR as f64)
            && best.as_ref().is_none_or(|b| run.len() > b.len())
        {
            best = Some(std::mem::take(&mut run));
        }
        run.clear();
    }
    let best = best?;
    let cut = (best[0] + best[best.len() - 1] + hop).div_euclid(2);
    if cut >= min_len.div_euclid(2) {
        Some(cut as usize)
    } else {
        None
    }
}

/// `trim_silence` with Python's default padding (0.25 s).
pub fn trim_silence(audio: &[f32]) -> &[f32] {
    trim_silence_pad(audio, 0.25)
}

/// Drop leading/trailing silence (speech models tend to invent words like "Yeah." in it).
/// Returns a sub-slice of `audio` (empty when there is nothing above a whisper).
pub fn trim_silence_pad(audio: &[f32], pad_s: f64) -> &[f32] {
    let range = trim_silence_range(audio, pad_s);
    &audio[range]
}

/// The kept range of `trim_silence_pad` (empty range `0..0` when nothing is kept).
pub fn trim_silence_range(audio: &[f32], pad_s: f64) -> std::ops::Range<usize> {
    let hop = SR / 20;
    if audio.len() < hop {
        return 0..0;
    }
    let n = audio.len() / hop;
    let loud = percentile_abs_every4(audio, 95.0);
    if loud < 0.01 {
        return 0..0; // nothing above a whisper
    }
    let thr = 0.004f64.max(0.1 * loud);
    let voiced: Vec<usize> = (0..n).filter(|&k| rms(&audio[k * hop..(k + 1) * hop]) as f64 > thr).collect();
    let (Some(&first), Some(&last)) = (voiced.first(), voiced.last()) else { return 0..0 };
    let pad = (pad_s * SR as f64) as usize;
    let s = (first * hop).saturating_sub(pad);
    let e = audio.len().min((last + 1) * hop + pad);
    if s >= e {
        0..0
    } else {
        s..e
    }
}

/// NumPy's pairwise summation (float64, n < 128 path), used for the filter normalisation.
fn np_pairwise_sum(a: &[f64]) -> f64 {
    let n = a.len();
    if n < 8 {
        return a.iter().fold(0.0, |s, &v| s + v);
    }
    if n <= 128 {
        let mut r = [0.0f64; 8];
        r.copy_from_slice(&a[..8]);
        let mut i = 8;
        while i < n - (n % 8) {
            for k in 0..8 {
                r[k] += a[i + k];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        while i < n {
            res += a[i];
            i += 1;
        }
        return res;
    }
    let mut n2 = n / 2;
    n2 -= n2 % 8;
    np_pairwise_sum(&a[..n2]) + np_pairwise_sum(&a[n2..])
}

/// Python's float floor division `a // b`.
fn py_floordiv(a: f64, b: f64) -> f64 {
    let m = a % b;
    let mut div = (a - m) / b;
    if m != 0.0 && ((b < 0.0) != (m < 0.0)) {
        div -= 1.0;
    }
    if div == 0.0 {
        return 0.0f64.copysign(a / b);
    }
    let mut f = div.floor();
    if div - f > 0.5 {
        f += 1.0;
    }
    f
}

/// Streaming low-pass + resample to 16 kHz mono (a 63-tap Hamming-windowed sinc, then linear
/// interpolation). Feed blocks of any size; output continues seamlessly across blocks.
pub struct Resampler {
    pub ratio: f64,
    pub passthrough: bool,
    h: Vec<f32>,
    hist: Vec<f32>,
    buf: Vec<f32>,
    t: f64,
}

impl Resampler {
    /// From `rate` Hz to `SR` with 63 taps (Python's defaults).
    pub fn new(rate: u32) -> Resampler {
        Resampler::with(rate, SR as u32, 63)
    }

    pub fn with(rate: u32, out: u32, taps: usize) -> Resampler {
        let fc = 0.45 * out as f64 / rate as f64;
        let m = taps as f64;
        let h: Vec<f64> = (0..taps)
            .map(|k| {
                let n = k as f64 - (m - 1.0) / 2.0;
                // np.sinc
                let x = 2.0 * fc * n;
                let y = std::f64::consts::PI * if x == 0.0 { 1.0e-20 } else { x };
                let sinc = y.sin() / y;
                // np.hamming (NumPy 2: n = arange(1-M, M, 2))
                let w = if taps == 1 {
                    1.0
                } else {
                    let nn = (1.0 - m) + 2.0 * k as f64;
                    0.54 + 0.46 * (std::f64::consts::PI * nn / (m - 1.0)).cos()
                };
                sinc * w
            })
            .collect();
        let sum = np_pairwise_sum(&h);
        Resampler {
            ratio: rate as f64 / out as f64,
            passthrough: rate == out,
            h: h.iter().map(|v| (v / sum) as f32).collect(),
            hist: vec![0.0; taps.saturating_sub(1)],
            buf: Vec::new(),
            t: 0.0,
        }
    }

    /// The normalised filter taps.
    pub fn kernel(&self) -> &[f32] {
        &self.h
    }

    pub fn process(&mut self, x: &[f32]) -> Vec<f32> {
        if self.passthrough {
            return x.to_vec();
        }
        let mut xx = Vec::with_capacity(self.hist.len() + x.len());
        xx.extend_from_slice(&self.hist);
        xx.extend_from_slice(x);
        // np.convolve(xx, h, "valid"): full-convolution indices min(L)-1 ..= max(L)-1
        let (lx, lh) = (xx.len(), self.h.len());
        if lx > 0 && lh > 0 {
            let (lo, hi) = (lx.min(lh) - 1, lx.max(lh) - 1);
            for m in lo..=hi {
                let i0 = m.saturating_sub(lh - 1);
                let i1 = m.min(lx - 1);
                let mut s = 0.0f64;
                for i in i0..=i1 {
                    s += xx[i] as f64 * self.h[m - i] as f64;
                }
                self.buf.push(s as f32);
            }
        }
        let keep = lh.saturating_sub(1);
        self.hist = if keep == 0 { Vec::new() } else { xx[lx.saturating_sub(keep)..].to_vec() };
        if self.buf.is_empty() {
            return Vec::new();
        }
        let last = (self.buf.len() - 1) as f64;
        if last < self.t {
            return Vec::new();
        }
        let n_out = py_floordiv(last - self.t, self.ratio) as usize + 1;
        let lastu = self.buf.len() - 1;
        let mut out = Vec::with_capacity(n_out);
        let mut pos_last = self.t;
        for k in 0..n_out {
            let p = self.t + k as f64 * self.ratio;
            pos_last = p;
            // np.interp over xp = 0..len(buf)
            let v = if p <= 0.0 {
                self.buf[0] as f64
            } else if p >= last {
                self.buf[lastu] as f64
            } else {
                let j = p.floor() as usize;
                let (a, b) = (self.buf[j] as f64, self.buf[j + 1] as f64);
                (b - a) * (p - j as f64) + a
            };
            out.push(v as f32);
        }
        let nt = pos_last + self.ratio;
        let drop = nt.trunc() as usize;
        self.buf.drain(..drop.min(self.buf.len()));
        self.t = nt - drop as f64;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn tone(sec: f64, amp: f64) -> Vec<f32> {
        let n = (sec * SR as f64) as usize;
        (0..n).map(|k| (amp * (2.0 * std::f64::consts::PI * 220.0 * (k as f64 / SR as f64)).sin()) as f32).collect()
    }
    fn silence(sec: f64) -> Vec<f32> {
        vec![0.0; (sec * SR as f64) as usize]
    }
    fn cat(parts: &[Vec<f32>]) -> Vec<f32> {
        parts.concat()
    }
    const S: f64 = SR as f64;

    // ---- tests/test_audio.py
    #[test]
    fn cuts_in_middle_of_real_pause() {
        let a = cat(&[tone(11.0, 0.3), silence(0.8), tone(1.0, 0.3)]);
        let cut = find_cut(&a, 10 * SR).expect("cut") as f64;
        assert!(11.0 * S < cut && cut < 11.8 * S);
    }

    #[test]
    fn short_gap_is_not_a_pause() {
        let a = cat(&[tone(11.0, 0.3), silence(0.2), tone(1.0, 0.3)]);
        assert_eq!(find_cut(&a, 10 * SR), None);
    }

    #[test]
    fn no_cut_before_min_len() {
        let a = cat(&[tone(3.0, 0.3), silence(1.0), tone(1.0, 0.3)]);
        assert_eq!(find_cut(&a, 10 * SR), None);
    }

    #[test]
    fn prefers_longest_pause() {
        let a = cat(&[tone(10.5, 0.3), silence(0.5), tone(0.5, 0.3), silence(1.0), tone(0.3, 0.3)]);
        let cut = find_cut(&a, 10 * SR).expect("cut") as f64;
        assert!(11.5 * S < cut && cut < 12.5 * S);
    }

    #[test]
    fn trim_silence_keeps_speech_drops_edges() {
        let a = cat(&[silence(2.0), tone(1.0, 0.3), silence(3.0)]);
        let t = trim_silence(&a).len() as f64;
        assert!((1.0 * S..=1.6 * S).contains(&t));
    }

    #[test]
    fn trim_silence_all_quiet_returns_empty() {
        let a: Vec<f32> = silence(2.0).iter().map(|v| v + 0.001).collect();
        assert!(trim_silence(&a).is_empty());
    }

    // ---- tests/test_meeting.py (Resampler)
    /// Recursive mixed-radix DFT magnitudes (enough for the test's 16000-point spectrum).
    fn dft(x: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let n = x.len();
        if n == 1 {
            return x.to_vec();
        }
        let p = (2..=n).find(|p| n / p * p == n).unwrap();
        let m = n / p;
        let subs: Vec<Vec<(f64, f64)>> = (0..p).map(|r| dft(&x.iter().skip(r).step_by(p).copied().collect::<Vec<_>>())).collect();
        (0..n)
            .map(|k| {
                let (mut re, mut im) = (0.0, 0.0);
                for (r, sub) in subs.iter().enumerate() {
                    let (a, b) = sub[k % m];
                    let ang = -2.0 * std::f64::consts::PI * (r * k) as f64 / n as f64;
                    let (c, s) = (ang.cos(), ang.sin());
                    re += a * c - b * s;
                    im += a * s + b * c;
                }
                (re, im)
            })
            .collect()
    }

    #[test]
    fn resampler_48k_to_16k_length_and_tone() {
        let mut rs = Resampler::new(48000);
        let x: Vec<f32> = (0..96000).map(|k| (2.0 * std::f64::consts::PI * 440.0 * (k as f64 / 48000.0)).sin() as f32).collect();
        let out: Vec<f32> = x.chunks(4800).flat_map(|c| rs.process(c)).collect();
        assert!((out.len() as i64 - 32000).abs() <= 2);
        let seg: Vec<(f64, f64)> = out[1000..17000].iter().map(|&v| (v as f64, 0.0)).collect();
        let spec = dft(&seg);
        let half = &spec[..=8000]; // rfft bins
        let arg = (0..half.len()).max_by(|&a, &b| {
            let ma = half[a].0.hypot(half[a].1);
            let mb = half[b].0.hypot(half[b].1);
            ma.total_cmp(&mb)
        });
        let f = arg.unwrap() as f64 * S / 16000.0;
        assert!((f - 440.0).abs() < 3.0);
    }

    #[test]
    fn resampler_44k1() {
        let mut rs = Resampler::new(44100);
        let n: usize = (0..30).map(|_| rs.process(&[0.0; 4410]).len()).sum();
        assert!((n as i64 - 48000).abs() <= 2);
    }

    #[test]
    fn passthrough_at_16k() {
        let mut rs = Resampler::new(16000);
        assert!(rs.passthrough);
        assert_eq!(rs.process(&[0.5, -0.25]), vec![0.5, -0.25]);
    }

    // ---- parity with the Python app on fixtures generated by its own code
    /// The same deterministic signal generator as the fixture script (tone / LCG noise / silence).
    fn make(spec: &Value, sr: f64) -> Vec<f32> {
        let mut state: u64 = spec.get("seed").and_then(Value::as_u64).unwrap_or(1);
        let mut out = Vec::new();
        for seg in spec["segs"].as_array().unwrap() {
            let kind = seg[0].as_str().unwrap();
            let (sec, amp, freq) = (seg[1].as_f64().unwrap(), seg[2].as_f64().unwrap(), seg[3].as_f64().unwrap());
            let n = (sec * sr) as usize;
            for k in 0..n {
                let v = match kind {
                    "tone" => amp * (2.0 * std::f64::consts::PI * freq * (k as f64 / sr)).sin(),
                    "noise" => {
                        state = (state * 1103515245 + 12345) % 2147483648;
                        amp * (state as f64 / 2147483648.0 * 2.0 - 1.0)
                    }
                    _ => 0.0,
                };
                out.push(v as f32);
            }
        }
        out
    }

    fn fixtures() -> Value {
        serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/dsp/cases.json"))).unwrap()
    }

    #[test]
    fn find_cut_matches_python() {
        for c in fixtures()["find_cut"].as_array().unwrap() {
            let a = make(c, S);
            let f = |k: &str, d: f64| c.get(k).and_then(Value::as_f64).unwrap_or(d);
            let got = find_cut_with(&a, c["min_len"].as_u64().unwrap() as usize, f("search_s", 2.5), f("min_pause_s", 0.6), c.get("silence").and_then(Value::as_f64));
            assert_eq!(got.map(|v| v as u64), c["cut"].as_u64(), "case {c:?}");
        }
    }

    #[test]
    fn trim_silence_matches_python() {
        for c in fixtures()["trim"].as_array().unwrap() {
            let a = make(c, S);
            let r = trim_silence_range(&a, c.get("pad_s").and_then(Value::as_f64).unwrap_or(0.25));
            let want = c["range"].as_array().unwrap();
            assert_eq!([r.start as u64, r.end as u64], [want[0].as_u64().unwrap(), want[1].as_u64().unwrap()]);
        }
    }

    #[test]
    fn resampler_matches_python() {
        for c in fixtures()["resample"].as_array().unwrap() {
            let rate = c["rate"].as_u64().unwrap() as u32;
            let a = make(c, rate as f64);
            let mut rs = Resampler::new(rate);
            for (got, want) in rs.kernel().iter().zip(c["h"].as_array().unwrap()) {
                assert!((*got as f64 - want.as_f64().unwrap()).abs() <= 1e-7, "kernel {rate}");
            }
            let mut i = 0;
            for (chunk, want) in c["chunks"].as_array().unwrap().iter().zip(c["out"].as_array().unwrap()) {
                let n = chunk.as_u64().unwrap() as usize;
                let got = rs.process(&a[i..i + n]);
                i += n;
                let want = want.as_array().unwrap();
                assert_eq!(got.len(), want.len(), "rate {rate} chunk {n}");
                for (g, w) in got.iter().zip(want) {
                    let w = w.as_f64().unwrap();
                    assert!((*g as f64 - w).abs() <= 1e-5 * w.abs().max(1e-2), "rate {rate}: {g} vs {w}");
                }
            }
        }
    }
}
