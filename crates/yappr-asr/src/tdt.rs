//! Parakeet TDT (NeMo Conformer TDT) inference: port of onnx-asr 0.12 `NemoConformerTdt` + `_AsrWithDecoding`.

use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use ort::session::Session;
use ort::value::TensorRef;
use parking_lot::Mutex;

use crate::features::{Preprocessor, N_MELS};
use crate::onnx::cpu_session;

const MAX_TOKENS_PER_STEP: usize = 10;

pub struct Tdt {
    encoder: Mutex<Session>,
    decoder: Mutex<Session>,
    vocab: Vec<String>, // id -> token with '▁' already turned into ' '
    blank: usize,
    state1: [usize; 3],
    state2: [usize; 3],
    pre: Preprocessor,
}

fn state_shape(s: &Session, name: &str) -> Result<[usize; 3]> {
    let inp = s.inputs().iter().find(|i| i.name() == name).ok_or_else(|| anyhow!("decoder has no input {name}"))?;
    let shape = inp.dtype().tensor_shape().ok_or_else(|| anyhow!("{name} is not a tensor"))?;
    if shape.len() != 3 || shape[0] <= 0 || shape[2] <= 0 {
        bail!("unexpected {name} shape {shape:?}");
    }
    Ok([shape[0] as usize, 1, shape[2] as usize])
}

/// Parse onnx-asr's `vocab.txt` ("token id" per line).
pub fn load_vocab(path: &Path) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut pairs = Vec::new();
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        let line = line.strip_suffix('\r').unwrap_or(line);
        let (tok, id) = line.split_once(' ').ok_or_else(|| anyhow!("bad vocab line {line:?}"))?;
        pairs.push((id.trim().parse::<usize>()?, tok.replace('\u{2581}', " ")));
    }
    let n = pairs.iter().map(|p| p.0 + 1).max().unwrap_or(0);
    if n != pairs.len() {
        bail!("vocab ids are not contiguous");
    }
    let mut vocab = vec![String::new(); n];
    for (id, tok) in pairs {
        vocab[id] = tok;
    }
    Ok(vocab)
}

/// `_AsrWithDecoding.DECODE_SPACE_PATTERN` (`\A\s|\s\B|(\s)\b`, replaced by " " only for group 1):
/// a whitespace char is kept (as a space) only when it is not at the start and the next char is a word char.
pub fn decode_spaces(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if c.is_whitespace() {
            let next_word = chars.get(i + 1).is_some_and(|&n| n.is_alphanumeric() || n == '_');
            if i > 0 && next_word {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn argmax(x: &[f32]) -> usize {
    let mut best = 0;
    for (i, &v) in x.iter().enumerate() {
        if v > x[best] {
            best = i;
        }
    }
    best
}

impl Tdt {
    pub fn load(encoder: &Path, decoder_joint: &Path, vocab: &Path, threads: usize) -> Result<Self> {
        let vocab = load_vocab(vocab)?;
        let blank = vocab.iter().position(|t| t == "<blk>").ok_or_else(|| anyhow!("vocab has no <blk>"))?;
        let enc = cpu_session(encoder, threads)?;
        let dec = cpu_session(decoder_joint, threads)?;
        let state1 = state_shape(&dec, "input_states_1")?;
        let state2 = state_shape(&dec, "input_states_2")?;
        Ok(Self {
            encoder: Mutex::new(enc),
            decoder: Mutex::new(dec),
            vocab,
            blank,
            state1,
            state2,
            pre: Preprocessor::new(),
        })
    }

    /// `model.recognize(waveform)` for one 16 kHz waveform (batch of 1).
    pub fn recognize(&self, wav: &[f32]) -> Result<String> {
        let (feats, frames, valid) = self.pre.compute(wav);
        self.recognize_features(&feats, frames, valid)
    }

    /// Encoder + decoding on precomputed [128, frames] features (diagnostics: inject NumPy's features).
    pub fn recognize_features(&self, feats: &[f32], frames: usize, valid: usize) -> Result<String> {
        // encoder: audio_signal [1, 128, T], length [1] -> outputs [1, D, T'], encoded_lengths [1]
        let (enc, dim, enc_len) = {
            let mut s = self.encoder.lock();
            let length = [valid as i64];
            let out = s
                .run(ort::inputs![
                    "audio_signal" => TensorRef::from_array_view(([1usize, N_MELS, frames], &feats[..]))?,
                    "length" => TensorRef::from_array_view(([1usize], &length[..]))?,
                ])
                .map_err(|e| anyhow!("encoder: {e}"))?;
            let (shape, data) = out["outputs"].try_extract_tensor::<f32>()?;
            let (dim, t_out) = (shape[1] as usize, shape[2] as usize);
            let (_, lens) = out["encoded_lengths"].try_extract_tensor::<i64>()?;
            let enc_len = (lens[0].max(0) as usize).min(t_out);
            // transpose [D, T'] -> [T', D] so each frame is contiguous
            let mut enc = vec![0.0f32; enc_len * dim];
            for d in 0..dim {
                let row = &data[d * t_out..d * t_out + enc_len];
                for (t, &v) in row.iter().enumerate() {
                    enc[t * dim + d] = v;
                }
            }
            (enc, dim, enc_len)
        };
        let tokens = self.decode(&enc, dim, enc_len)?;
        let text: String = tokens.iter().map(|&i| self.vocab[i].as_str()).collect();
        Ok(decode_spaces(&text))
    }

    /// TDT greedy decoding (`_AsrWithTransducerDecoding._decoding` + `NemoConformerTdt._decode`).
    fn decode(&self, enc: &[f32], dim: usize, enc_len: usize) -> Result<Vec<usize>> {
        let vocab_size = self.vocab.len();
        let mut s = self.decoder.lock();
        let mut st1 = vec![0.0f32; self.state1.iter().product()];
        let mut st2 = vec![0.0f32; self.state2.iter().product()];
        let target_length = [1i32];
        let mut tokens: Vec<usize> = Vec::new();
        let (mut t, mut emitted) = (0usize, 0usize);
        while t < enc_len {
            let target = [*tokens.last().unwrap_or(&self.blank) as i32];
            let out = s
                .run(ort::inputs![
                    "encoder_outputs" => TensorRef::from_array_view(([1usize, dim, 1], &enc[t * dim..(t + 1) * dim]))?,
                    "targets" => TensorRef::from_array_view(([1usize, 1], &target[..]))?,
                    "target_length" => TensorRef::from_array_view(([1usize], &target_length[..]))?,
                    "input_states_1" => TensorRef::from_array_view((self.state1, &st1[..]))?,
                    "input_states_2" => TensorRef::from_array_view((self.state2, &st2[..]))?,
                ])
                .map_err(|e| anyhow!("decoder: {e}"))?;
            let (_, logits) = out["outputs"].try_extract_tensor::<f32>()?;
            if logits.len() <= vocab_size {
                bail!("decoder output has no duration logits");
            }
            let token = argmax(&logits[..vocab_size]);
            let step = argmax(&logits[vocab_size..]);
            if token != self.blank {
                st1.copy_from_slice(out["output_states_1"].try_extract_tensor::<f32>()?.1);
                st2.copy_from_slice(out["output_states_2"].try_extract_tensor::<f32>()?.1);
                tokens.push(token);
                emitted += 1;
            }
            if step > 0 {
                t += step;
                emitted = 0;
            } else if token == self.blank || emitted == MAX_TOKENS_PER_STEP {
                t += 1;
                emitted = 0;
            }
        }
        Ok(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::decode_spaces;

    #[test]
    fn space_pattern_matches_onnx_asr() {
        // re.sub(r"\A\s|\s\B|(\s)\b", lambda m: " " if m.group(1) else "", s)
        assert_eq!(decode_spaces(" Hello world ."), "Hello world.");
        assert_eq!(decode_spaces(" a  b"), "a b");
        assert_eq!(decode_spaces(" it 's $5 ,ok"), "it's$5,ok");
        assert_eq!(decode_spaces("  x"), " x");
        assert_eq!(decode_spaces(""), "");
    }
}
