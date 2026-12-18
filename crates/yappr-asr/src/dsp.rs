//! Private port of the parts of `yappr/audio.py` the transcriber needs (`rms`, `trim_silence`).
//!
//! TODO(dedupe): yappr-core is getting a `dsp` module with the same functions; switch to it once it lands.

pub const SR: usize = 16_000;

/// `audio.rms`: root mean square (0 for an empty block).
#[allow(dead_code)]
pub fn rms(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len() as f64).sqrt()
}

/// `np.percentile(a, q)` with the default "linear" method (numpy's `_lerp`, in float64).
pub fn percentile(mut a: Vec<f32>, q: f64) -> f64 {
    if a.is_empty() {
        return f64::NAN;
    }
    let n = a.len();
    let virt = q / 100.0 * (n - 1) as f64;
    let lo = virt.floor() as usize;
    let lo = lo.min(n - 1);
    let hi = (lo + 1).min(n - 1);
    let t = virt - lo as f64;
    let (_, &mut lo_v, upper) = a.select_nth_unstable_by(lo, |x, y| x.total_cmp(y));
    let lo_v = lo_v as f64;
    let hi_v = if hi == lo { lo_v } else { upper.iter().copied().fold(f32::INFINITY, f32::min) as f64 };
    let diff = hi_v - lo_v;
    if t >= 0.5 {
        hi_v - diff * (1.0 - t)
    } else {
        lo_v + diff * t
    }
}

/// `audio.trim_silence`: the [start, end) sample range left after dropping leading/trailing silence
/// (speech models tend to invent words like "Yeah." in it). An empty range means "nothing to transcribe".
pub fn trim_silence_range(audio: &[f32], pad_s: f64) -> (usize, usize) {
    let hop = SR / 20;
    if audio.len() < hop {
        return (0, 0);
    }
    let n = audio.len() / hop;
    let lv: Vec<f32> = (0..n)
        .map(|i| {
            let f = &audio[i * hop..(i + 1) * hop];
            (f.iter().map(|&v| v * v).map(f64::from).sum::<f64>() / hop as f64).sqrt() as f32
        })
        .collect();
    let loud = percentile(audio.iter().step_by(4).map(|v| v.abs()).collect(), 95.0);
    if loud < 0.01 {
        return (0, 0); // nothing above a whisper
    }
    // numpy compares the float32 levels with the threshold cast to float32 (NEP 50 weak scalar)
    let thr = f64::max(0.004, 0.1 * loud) as f32;
    let first = lv.iter().position(|&l| l > thr);
    let last = lv.iter().rposition(|&l| l > thr);
    let (Some(first), Some(last)) = (first, last) else {
        return (0, 0);
    };
    let pad = (pad_s * SR as f64) as usize;
    (
        (first * hop).saturating_sub(pad),
        usize::min(audio.len(), (last + 1) * hop + pad),
    )
}

/// `audio.trim_silence(audio)` with the default 0.25 s padding.
pub fn trim_silence(audio: &[f32]) -> &[f32] {
    let (a, b) = trim_silence_range(audio, 0.25);
    &audio[a..b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_matches_numpy_linear() {
        // np.percentile([1,2,3,4,10], 95) == 8.8 ; [0,1] 50 -> 0.5
        assert!((percentile(vec![10.0, 1.0, 3.0, 2.0, 4.0], 95.0) - 8.8).abs() < 1e-9);
        assert!((percentile(vec![1.0, 0.0], 50.0) - 0.5).abs() < 1e-12);
        assert_eq!(percentile(vec![7.0], 95.0), 7.0);
    }

    #[test]
    fn trim_silence_edges() {
        assert_eq!(trim_silence(&[0.5; 100]).len(), 0); // shorter than one hop
        assert_eq!(trim_silence(&vec![0.0; 16000]).len(), 0); // silence
        let mut a = vec![0.0f32; 48000];
        for (i, v) in a[16000..24000].iter_mut().enumerate() {
            *v = 0.3 * ((i as f32) * 0.05).sin();
        }
        let (s, e) = trim_silence_range(&a, 0.25);
        assert_eq!((s, e), (16000 - 4000, 24000 + 4000));
        assert!(rms(&a[16000..24000]) > 0.1);
    }
}
