//! Parity with the Python app (yappr/stt.py over onnx-asr 0.12): exact transcript equality on fixed fixtures.
//! The oracle is tests/data/expected.json, written by tools/python_reference.py.

mod common;

use std::sync::{Arc, OnceLock};

use common::*;
use yappr_asr::{internals, Transcriber};

fn transcriber() -> Option<&'static Arc<Transcriber>> {
    static T: OnceLock<Option<Arc<Transcriber>>> = OnceLock::new();
    T.get_or_init(|| {
        let f = model_files()?;
        let t = Transcriber::new(Box::new(move || Ok(f.clone())), 4, 0.0);
        t.ensure_loaded().expect("load");
        Some(t)
    })
    .as_ref()
}

#[test]
fn features_match_numpy_preprocessor() {
    let wav = read_wav("short.wav");
    let bytes = std::fs::read(data_dir().join("short_features.f32")).unwrap();
    let py: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let (rs, frames, valid) = internals::Preprocessor::new().compute(&wav);
    assert_eq!(valid, wav.len() / 160);
    assert_eq!(rs.len(), py.len(), "128 x {frames}");
    let max = rs.iter().zip(&py).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    eprintln!("features: 128 x {frames}, max |rust - numpy| = {max:e}");
    assert!(max < 1e-3, "max diff {max}");
}

#[test]
fn trim_silence_matches_python() {
    let exp = expected();
    for name in ["short", "dictation", "meeting", "long5"] {
        let x = fixture(name);
        assert_eq!(x.len() as u64, exp[name]["samples"].as_u64().unwrap(), "{name} length");
        let (a, b) = internals::trim_silence_range(&x, 0.25);
        let want = &exp[name]["trim"];
        assert_eq!((a as u64, b as u64), (want[0].as_u64().unwrap(), want[1].as_u64().unwrap()), "{name}");
    }
}

#[test]
fn transcribe_matches_python() {
    let Some(t) = transcriber() else { return };
    let exp = expected();
    for name in ["short", "dictation"] {
        let x = fixture(name);
        let raw = t.recognize_raw(&x).unwrap();
        assert_eq!(raw, exp[name]["raw"].as_str().unwrap(), "{name}: raw recognize");
        let text = t.transcribe(&x).unwrap();
        eprintln!("{name}: {text}");
        assert_eq!(text, exp[name]["transcribe"].as_str().unwrap(), "{name}: transcribe");
    }
}

/// The whole 76 s meeting in ONE encoder pass (the app never does this: meetings go through the VAD path,
/// which is identical above). One token here is on a knife edge: Python itself says "Okay." or drops it
/// when its own NumPy features are perturbed by ~1 ulp (2 of 6 seeds keep it, see the crate report), and
/// NumPy's features come from OpenBLAS's CPU-specific sgemm kernel + NumPy's SIMD log, which can't be
/// reproduced bit-for-bit (|diff| <= 2e-6); ort rc.15 also bundles ONNX Runtime 1.31 vs the venv's 1.32
/// (fed NumPy's exact features, the Rust build differs elsewhere in this pass). So: identical, except
/// possibly that one spoken word. Dictation-length inputs and every VAD segment are asserted exactly.
#[test]
fn transcribe_long_single_pass_matches_python_up_to_borderline_word() {
    let Some(t) = transcriber() else { return };
    let exp = expected();
    let x = fixture("meeting");
    for (got, want) in [
        (t.recognize_raw(&x).unwrap(), exp["meeting"]["raw"].as_str().unwrap()),
        (t.transcribe(&x).unwrap(), exp["meeting"]["transcribe"].as_str().unwrap()),
    ] {
        if got != want {
            eprintln!("meeting single pass differs from Python only by the borderline \"Okay.\"");
            assert_eq!(got.replacen(" Okay.", "", 1), want);
        }
    }
}

#[test]
fn transcribe_short_or_silent_is_empty() {
    let Some(t) = transcriber() else { return };
    assert_eq!(t.transcribe(&vec![0.0; 16000]).unwrap(), "");
    assert_eq!(t.transcribe(&[]).unwrap(), "");
    assert!(t.transcribe_segments(&vec![0.1; 3999]).unwrap().is_empty());
}

fn check_segments(name: &str) {
    let Some(t) = transcriber() else { return };
    let exp = expected();
    let got = t.transcribe_segments(&fixture(name)).unwrap();
    let want = exp[name]["segments"].as_array().unwrap();
    for (i, w) in want.iter().enumerate() {
        let w = (w[0].as_f64().unwrap(), w[1].as_f64().unwrap(), w[2].as_str().unwrap().to_string());
        assert_eq!(got.get(i), Some(&w), "{name}: segment {i}");
    }
    assert_eq!(got.len(), want.len(), "{name}: segment count");
    eprintln!("{name}: {} segments identical", got.len());
}

#[test]
fn segments_match_python_meeting() {
    check_segments("meeting");
}

#[test]
fn segments_match_python_5min() {
    check_segments("long5");
}
