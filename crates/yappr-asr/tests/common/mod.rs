#![allow(dead_code)]
//! Fixture helpers shared by the integration tests and the benchmark.

use std::path::{Path, PathBuf};

pub const SR: usize = 16_000;

pub fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data")
}

/// PCM16 WAV -> f32 exactly like the Python reference (`int16 / 32768.0`).
pub fn read_wav(name: &str) -> Vec<f32> {
    let mut r = hound::WavReader::open(data_dir().join(name)).expect("fixture wav");
    let spec = r.spec();
    assert_eq!((spec.sample_rate, spec.channels, spec.bits_per_sample), (16000, 1, 16));
    r.samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect()
}

/// The ~5-minute meeting chunk: (meeting, dictation, short) x3 + dictation, 1 s of zeros between
/// (same construction as tools/python_reference.py `long5`).
pub fn long5(short: &[f32], dictation: &[f32], meeting: &[f32]) -> Vec<f32> {
    let mut order: Vec<&[f32]> = Vec::new();
    for _ in 0..3 {
        order.extend([meeting, dictation, short]);
    }
    order.push(dictation);
    let mut out = Vec::new();
    for (i, x) in order.iter().enumerate() {
        if i > 0 {
            out.extend(std::iter::repeat_n(0.0f32, SR));
        }
        out.extend_from_slice(x);
    }
    out
}

pub fn fixture(name: &str) -> Vec<f32> {
    match name {
        "long5" => long5(&read_wav("short.wav"), &read_wav("dictation.wav"), &read_wav("meeting.wav")),
        n => read_wav(&format!("{n}.wav")),
    }
}

pub fn expected() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(data_dir().join("expected.json")).unwrap()).unwrap()
}

/// Model files from YAPPR_ASR_MODEL_DIR + YAPPR_VAD_MODEL, else the Hugging Face cache; None = skip.
pub fn model_files() -> Option<yappr_asr::AsrFiles> {
    if let Some(dir) = std::env::var_os("YAPPR_ASR_MODEL_DIR").map(PathBuf::from) {
        let vad = std::env::var_os("YAPPR_VAD_MODEL").map(PathBuf::from).unwrap_or_else(|| dir.join("silero_vad.onnx"));
        return Some(yappr_asr::AsrFiles {
            encoder: dir.join("encoder-model.int8.onnx"),
            decoder_joint: dir.join("decoder_joint-model.int8.onnx"),
            vocab: dir.join("vocab.txt"),
            vad,
        });
    }
    match yappr_asr::AsrFiles::from_hf_cache() {
        Ok(f) => Some(f),
        Err(e) => {
            eprintln!("SKIP: model files not available ({e})");
            None
        }
    }
}
