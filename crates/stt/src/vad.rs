use anyhow::Result;
use yappr_ort::ort::{self, value::TensorRef};

pub fn boundaries(transcriber: &crate::Transcriber, x: &[f32]) -> Result<Vec<(usize, usize)>> {
    let mut state = [0f32; 256];
    let mut start = None;
    let mut spans = Vec::new();
    // Keep recurrent state local so another call can use the session between blocks.
    for (block, samples) in x.chunks(64 * 512).enumerate() {
        transcriber.with_model(|model| {
            let vad = model.vad()?;
            for (offset, chunk) in samples.chunks(512).enumerate() {
                let i = block * 64 + offset;
                let mut frame = [0f32; 576];
                if i > 0 {
                    frame[..64].copy_from_slice(&x[i * 512 - 64..i * 512]);
                }
                frame[64..64 + chunk.len()].copy_from_slice(chunk);
                let out = vad.run(ort::inputs![
                    "input"=>TensorRef::from_array_view(([1,576],&frame[..]))?,
                    "state"=>TensorRef::from_array_view(([2,1,128],&state[..]))?,
                    "sr"=>TensorRef::from_array_view(([1],&[16000i64][..]))?
                ])?;
                state.copy_from_slice(out["stateN"].try_extract_tensor::<f32>()?.1);
                let p = out["output"].try_extract_tensor::<f32>()?.1[0];
                if start.is_none() && p >= 0.5 {
                    start = Some(i * 512)
                } else if p < 0.35 {
                    if let Some(s) = start.take() {
                        spans.push((s, i * 512))
                    }
                }
            }
            Ok(())
        })?;
    }
    if let Some(s) = start {
        spans.push((s, x.len().div_ceil(512) * 512))
    }
    Ok(merge(spans, x.len()))
}

// BaseVad._merge_segments includes the end of the waveform as a zero-length span.
fn merge(spans: Vec<(usize, usize)>, len: usize) -> Vec<(usize, usize)> {
    const PAD: usize = 480;
    const MAX: usize = 400000 - 2 * PAD;
    let mut result = Vec::new();
    let mut current: Option<(usize, usize)> = None;
    for (mut s, e) in spans
        .into_iter()
        .chain([(len, len), (usize::MAX, usize::MAX)])
    {
        if let Some((a, b)) = current {
            if s.saturating_sub(b) < 8000 + 2 * PAD && e - a < MAX {
                current = Some((a, e));
                continue;
            }
            if a < len && b - a > 4000 - 2 * PAD {
                result.push((a.saturating_sub(PAD), (b + PAD).min(len)))
            }
        }
        while e - s > MAX {
            result.push((s.saturating_sub(PAD), s + MAX + PAD));
            s += MAX;
        }
        current = Some((s, e));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merge_pads_and_clips() {
        assert_eq!(
            merge(vec![(100, 4100), (12000, 16000)], 17000),
            vec![(0, 17000)]
        );
        assert_eq!(merge(vec![(0, 3040)], 20000), vec![]);
        assert_eq!(
            merge(vec![(512, 5000), (13960, 18000)], 30000),
            vec![(32, 5480), (13480, 18480)]
        );
    }
    #[test]
    fn continuous_speech_splits_at_limit() {
        assert_eq!(
            merge(vec![(1024, 420000)], 430000),
            vec![(544, 400544), (399584, 420480)]
        );
    }
}
