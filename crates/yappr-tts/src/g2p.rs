//! Text -> phonemes for Kokoro.
//!
//! - `Espeak`: what the Python app feeds the model today (kokoro-onnx 0.6.1 `Tokenizer.phonemize`:
//!   phonemizer + espeak-ng en-us, punctuation preserved, stress kept, vocab filter, strip).
//! - `Misaki`: Kokoro's own G2P (misaki, the phoneme set the model was trained on), see `misaki`.

use crate::espeak::Espeak;
use crate::kokoro::in_vocab;
use crate::pyre::strip;
use anyhow::Result;

/// kokoro-onnx `Tokenizer.phonemize(text, lang)`
pub fn espeak_phonemes(espeak: &Espeak, text: &str, lang: &str) -> Result<String> {
    let text = strip(text);
    let raw = crate::phonemizer::phonemize(espeak, text, lang)?;
    let filtered: String = raw.chars().filter(|&c| in_vocab(c)).collect();
    Ok(strip(&filtered).to_string())
}
