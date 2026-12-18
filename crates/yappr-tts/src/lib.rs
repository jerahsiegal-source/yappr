//! yappr-tts: local read-aloud (see docs/rust-architecture.md, section "yappr-tts").
//!
//! - [`speech_text`]: port of `yappr/speech_text.py` (cleanup for listening + chunking).
//! - [`Voice`]: Kokoro 82M v1.0 (ONNX via `ort`) + G2P, one synthesis at a time, cancellable.
//! - [`Reader`]: port of `tts.Reader` (producer thread, 20 s ahead, pause/resume, speed changes),
//!   playing through WASAPI shared mode on the current default render device.

pub mod espeak;
pub mod g2p;
pub mod kokoro;
pub mod misaki;
pub mod output;
pub mod phonemizer;
pub mod procmem;
pub mod pyre;
pub mod reader;
pub mod speech_text;
pub mod voice;

pub use reader::{OutputFactory, OutputStream, ReadStats, Reader, ReaderOptions};
pub use speech_text::{chunks, chunks_natural, clean_for_speech, spoken_len, Chunk};
pub use voice::{G2pMode, Synth, SynthError, Voice, VoiceFiles};

/// Output sample rate of the Kokoro model.
pub const SR: u32 = 24_000;
pub const MODEL_REPO: &str = "onnx-community/Kokoro-82M-v1.0-ONNX";
/// 92 MB; same clarity as fp32 in tests, ~1/3 the memory.
pub const MODEL_FILE: &str = "onnx/model_quantized.onnx";

/// The same 8 voices and labels as the Python app.
pub const VOICES: &[(&str, &str)] = &[
    ("af_heart", "Heart (US, female)"),
    ("af_bella", "Bella (US, female)"),
    ("af_nicole", "Nicole (US, female, soft)"),
    ("am_michael", "Michael (US, male)"),
    ("am_fenrir", "Fenrir (US, male)"),
    ("am_puck", "Puck (US, male)"),
    ("bf_emma", "Emma (UK, female)"),
    ("bm_george", "George (UK, male)"),
];
pub const DEFAULT_VOICE: &str = "af_heart";
pub const SPEED_MIN: f64 = 0.8;
pub const SPEED_MAX: f64 = 2.0; // Kokoro accepts 0.5-2.0
/// How much audio to synthesize ahead of playback.
pub const AHEAD_S: f64 = 20.0;
/// Tiny synthesis every 10 min while idle, so the model stays warm in memory.
pub const KEEPALIVE_S: f64 = 600.0;

/// `round(min(SPEED_MAX, max(SPEED_MIN, v)), 2)`
pub fn clamp_speed(v: f64) -> f64 {
    let v = if v.is_nan() { SPEED_MIN } else { v.clamp(SPEED_MIN, SPEED_MAX) };
    py_round2(v)
}

/// Python's `round(x, 2)` (correctly rounded, half-to-even on the exact decimal value).
pub fn py_round2(x: f64) -> f64 {
    py_round(x, 2)
}

pub fn py_round(x: f64, nd: i32) -> f64 {
    // Python rounds the exact binary value; formatting with enough digits then parsing is exact enough
    // for the magnitudes used here (speeds, seconds).
    let s = format!("{:.*}", nd as usize, x); // Rust's formatting rounds half-to-even on the exact value
    s.parse().unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_is_clamped() {
        assert_eq!(clamp_speed(5.0), SPEED_MAX);
        assert_eq!(clamp_speed(0.1), SPEED_MIN);
        assert!(SPEED_MIN <= 1.0 && SPEED_MAX >= 2.0);
        assert_eq!(clamp_speed(1.234), 1.23);
        assert_eq!(VOICES.len(), 8);
    }
}
