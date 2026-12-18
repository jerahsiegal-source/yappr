pub const SR: usize = 16000;
const HOP: usize = SR / 20;

pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn loudness(x: &[f32]) -> f32 {
    let mut a: Vec<_> = x.iter().step_by(4).map(|v| v.abs()).collect();
    let rank = (a.len() - 1) * 95;
    let (_, lo, tail) = a.select_nth_unstable_by(rank / 100, f32::total_cmp);
    let hi = tail.iter().min_by(|a, b| a.total_cmp(b)).unwrap_or(lo);
    *lo + (*hi - *lo) * (rank % 100) as f32 / 100.
}

pub fn trim_silence(x: &[f32]) -> &[f32] {
    if x.len() < HOP {
        return &[];
    }
    let loud = loudness(x);
    if loud < 0.01 {
        return &[];
    }
    let mut voiced = x
        .as_chunks::<HOP>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, w)| rms(*w) > (0.1 * loud).max(0.004));
    let Some((first, _)) = voiced.next() else {
        return &[];
    };
    let last = voiced.next_back().map_or(first, |(i, _)| i);
    &x[(first * HOP).saturating_sub(SR / 4)..x.len().min((last + 1) * HOP + SR / 4)]
}

pub fn find_cut(x: &[f32], min_len: usize) -> Option<usize> {
    find_cut_with(x, min_len, 2.5, 0.6, None)
}

pub fn find_cut_with(
    x: &[f32],
    min_len: usize,
    search_s: f64,
    min_pause_s: f64,
    silence: Option<f32>,
) -> Option<usize> {
    if x.len() < min_len.saturating_add(HOP) {
        return None;
    }
    let pause = min_pause_s * SR as f64;
    let start = min_len
        .saturating_sub(pause as usize / 2)
        .max(x.len().saturating_sub((search_s * SR as f64) as usize));
    let threshold = silence.unwrap_or_else(|| (0.12 * loudness(x)).max(0.004));
    let (mut run, mut best, mut cut) = (0, 0, None);
    for (i, w) in x[start..].as_chunks::<HOP>().0.iter().enumerate() {
        if rms(w) <= threshold {
            run += HOP;
            if run > best && run as f64 >= pause {
                best = run;
                cut = Some(start + (i + 1) * HOP - run / 2);
            }
        } else {
            run = 0
        }
    }
    cut.filter(|&i| i >= min_len / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(parts: &[f64]) -> Vec<f32> {
        parts
            .iter()
            .flat_map(|&s| {
                (0..(s.abs() * SR as f64) as usize).map(move |i| {
                    if s < 0. {
                        0.
                    } else {
                        (0.3 * (std::f64::consts::TAU * 220. * i as f64 / SR as f64).sin()) as f32
                    }
                })
            })
            .collect()
    }
    #[test]
    fn middle() {
        assert!((176001..188800).contains(&find_cut(&track(&[11., -0.8, 1.]), 10 * SR).unwrap()))
    }
    #[test]
    fn short_gap() {
        assert_eq!(find_cut(&track(&[11., -0.2, 1.]), 10 * SR), None)
    }
    #[test]
    fn too_early() {
        assert_eq!(find_cut(&track(&[3., -1., 1.]), 10 * SR), None)
    }
    #[test]
    fn longest() {
        assert!((184001..200000)
            .contains(&find_cut(&track(&[10.5, -0.5, 0.5, -1., 0.3]), 10 * SR).unwrap()))
    }
    #[test]
    fn trim() {
        assert!((SR..=25600).contains(&trim_silence(&track(&[-2., 1., -3.])).len()))
    }
    #[test]
    fn quiet() {
        assert!(trim_silence(&[0.001; 2 * SR]).is_empty());
        assert_eq!(rms(&[]), 0.);
    }
}
