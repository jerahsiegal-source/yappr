//! Silero VAD segmentation: port of onnx-asr 0.12 `SileroVad` (`_encode`, `_find_segments`) and
//! `BaseVad._merge_segments`, as a lazy stream so speech segments can be recognised one at a time.

use std::collections::VecDeque;
use std::path::Path;

use anyhow::{anyhow, Result};
use ort::session::Session;
use ort::value::TensorRef;

use crate::onnx::cpu_session;

const SR: i64 = 16_000;
const HOP: usize = 512;
const CONTEXT: usize = 64;
const THRESHOLD: f32 = 0.5;
const NEG_THRESHOLD: f32 = (0.5f64 - 0.15f64) as f32; // threshold - 0.15, compared in float32
const INF: i64 = 1_000_000_000_000_000; // 10**15

/// `with_vad(..., max_speech_duration_s=25, min_silence_duration_ms=500)` + onnx-asr defaults
/// (min_speech_duration_ms=250, speech_pad_ms=30) at 16 kHz, in samples.
#[derive(Clone, Copy, Debug)]
pub struct MergeParams {
    pub speech_pad: i64,
    pub min_speech: i64,
    pub max_speech: i64,
    pub min_silence: i64,
}

impl MergeParams {
    pub fn new(min_speech_ms: f64, max_speech_s: f64, min_silence_ms: f64, speech_pad_ms: f64) -> Self {
        let sr = SR as f64;
        let speech_pad = (speech_pad_ms * sr / 1000.0).floor() as i64;
        Self {
            speech_pad,
            min_speech: (min_speech_ms * sr / 1000.0).floor() as i64 - 2 * speech_pad,
            max_speech: (max_speech_s * sr) as i64 - 2 * speech_pad,
            min_silence: (min_silence_ms * sr / 1000.0).floor() as i64 + 2 * speech_pad,
        }
    }

    pub fn yappr() -> Self {
        Self::new(250.0, 25.0, 500.0, 30.0)
    }
}

/// `_merge_segments` as a push state machine (the Python generator, one input at a time).
pub struct Merger {
    p: MergeParams,
    wl: i64,
    cur: (i64, i64),
}

impl Merger {
    pub fn new(p: MergeParams, waveform_len: usize) -> Self {
        Self { p, wl: waveform_len as i64, cur: (-INF, -INF) }
    }

    pub fn push(&mut self, start: i64, end: i64, out: &mut VecDeque<(i64, i64)>) {
        let p = self.p;
        let (cs, ce) = self.cur;
        if start - ce < p.min_silence && end - cs < p.max_speech {
            self.cur.1 = end;
            return;
        }
        if cs < self.wl && ce > cs && ce - cs > p.min_speech {
            out.push_back(((cs - p.speech_pad).max(0), (ce + p.speech_pad).min(self.wl)));
        }
        let mut start = start;
        while end - start > p.max_speech {
            out.push_back(((start - p.speech_pad).max(0), start + p.max_speech + p.speech_pad));
            start += p.max_speech;
        }
        self.cur = (start, end);
    }

    /// The sentinels Python chains after the segments: (len, len), (INF, INF).
    pub fn finish(&mut self, out: &mut VecDeque<(i64, i64)>) {
        let wl = self.wl;
        self.push(wl, wl, out);
        self.push(INF, INF, out);
    }
}

pub struct Silero {
    session: Session,
}

impl Silero {
    pub fn load(path: &Path) -> Result<Self> {
        Ok(Self { session: cpu_session(path, 1)? })
    }
}

/// Lazily segments one waveform: `next_segment` runs the VAD only as far as needed for the next merged segment.
pub struct SegmentStream<'a> {
    audio: &'a [f32],
    n_frames: usize,
    frame: usize,
    state: Vec<f32>, // [2, 1, 128]
    speaking: bool,
    start: i64,
    merger: Merger,
    ready: VecDeque<(i64, i64)>,
    finished: bool,
    buf: Vec<f32>,
}

impl<'a> SegmentStream<'a> {
    pub fn new(audio: &'a [f32], params: MergeParams) -> Self {
        Self {
            audio,
            n_frames: audio.len().div_ceil(HOP),
            frame: 0,
            state: vec![0.0; 2 * 128],
            speaking: false,
            start: 0,
            merger: Merger::new(params, audio.len()),
            ready: VecDeque::new(),
            finished: false,
            buf: vec![0.0; CONTEXT + HOP],
        }
    }

    /// Speech probability of the next 512-sample chunk (64 samples of left context, zero padded at the edges).
    fn prob(&mut self, vad: &mut Silero, k: usize) -> Result<f32> {
        let lo = (k * HOP) as isize - CONTEXT as isize;
        for (j, b) in self.buf.iter_mut().enumerate() {
            let i = lo + j as isize;
            *b = if i >= 0 && (i as usize) < self.audio.len() { self.audio[i as usize] } else { 0.0 };
        }
        let sr = [SR];
        let out = vad
            .session
            .run(ort::inputs![
                "input" => TensorRef::from_array_view(([1usize, CONTEXT + HOP], &self.buf[..]))?,
                "state" => TensorRef::from_array_view(([2usize, 1, 128], &self.state[..]))?,
                "sr" => TensorRef::from_array_view(([1usize], &sr[..]))?,
            ])
            .map_err(|e| anyhow!("vad: {e}"))?;
        let p = out["output"].try_extract_tensor::<f32>()?.1[0];
        self.state.copy_from_slice(out["stateN"].try_extract_tensor::<f32>()?.1);
        Ok(p)
    }

    /// Next merged speech segment as `[start, end)` sample indices (`end` may exceed the length when a long
    /// run is split, exactly like onnx-asr), or None at the end.
    pub fn next_segment(&mut self, vad: &mut Silero) -> Result<Option<(i64, i64)>> {
        loop {
            if let Some(s) = self.ready.pop_front() {
                return Ok(Some(s));
            }
            if self.finished {
                return Ok(None);
            }
            // _find_segments over the probabilities followed by a final 0
            let i = self.frame;
            let p = if i < self.n_frames { self.prob(vad, i)? } else { 0.0 };
            self.frame += 1;
            if !self.speaking && p >= THRESHOLD {
                self.speaking = true;
                self.start = (i * HOP) as i64;
            } else if self.speaking && p < NEG_THRESHOLD {
                self.speaking = false;
                self.merger.push(self.start, (i * HOP) as i64, &mut self.ready);
            }
            if i == self.n_frames {
                self.merger.finish(&mut self.ready);
                self.finished = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merge(segs: &[(i64, i64)], wl: usize) -> Vec<(i64, i64)> {
        let mut m = Merger::new(MergeParams::yappr(), wl);
        let mut out = VecDeque::new();
        for &(s, e) in segs {
            m.push(s, e, &mut out);
        }
        m.finish(&mut out);
        out.into_iter().collect()
    }

    #[test]
    fn params_match_python() {
        let p = MergeParams::yappr();
        assert_eq!((p.speech_pad, p.min_speech, p.max_speech, p.min_silence), (480, 3040, 399040, 8960));
    }

    #[test]
    fn merging_like_onnx_asr() {
        // close segments merge, a short blip is dropped, padding is clamped to the waveform
        assert_eq!(merge(&[(1024, 20000), (24000, 40000), (100000, 101000)], 120000), vec![(544, 40480)]);
        // a 60 s run is split at max_speech
        let out = merge(&[(0, 960000)], 960000);
        assert_eq!(out[0], (0, 399040 + 480));
        assert_eq!(out[1], (399040 - 480, 2 * 399040 + 480));
        assert_eq!(out[2], (2 * 399040 - 480, 960000));
    }
}
