//! The real Kokoro voice (needs the model files; skipped when they are missing).

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use yappr_tts::voice::default_files;
use yappr_tts::{G2pMode, SynthError, Voice, VOICES};

fn have_model() -> bool {
    default_files().map(|f| f.model.is_file() && f.espeak_dll.is_file()).unwrap_or(false)
}

#[test]
fn cancel_just_before_synthesis_starts_still_cancels() {
    if !have_model() {
        eprintln!("SKIP: no model");
        return;
    }
    // a cancel that lands after synth() was entered, before the model run starts, wins
    let slot: Arc<parking_lot::Mutex<Weak<Voice>>> = Arc::new(parking_lot::Mutex::new(Weak::new()));
    let s2 = slot.clone();
    let v = Voice::new(
        Box::new(move || {
            if let Some(v) = s2.lock().upgrade() {
                v.cancel();
            }
            default_files()
        }),
        6,
    );
    *slot.lock() = Arc::downgrade(&v);
    match v.synth("Hello.", "af_heart", 1.0) {
        Err(SynthError::Cancelled) => {}
        other => panic!("expected Cancelled, got {:?}", other.map(|a| a.len())),
    }
    // and the next call is unaffected
    assert!(v.synth("Hello.", "af_heart", 1.0).unwrap().len() > 1000);
}

#[test]
fn cancel_stops_a_running_synthesis_quickly() {
    if !have_model() {
        return;
    }
    let v = Voice::new(Box::new(default_files), 6);
    v.set_g2p(G2pMode::Espeak);
    v.ensure_loaded().unwrap();
    let long = "This is a long sentence that keeps going so that the model has plenty of work to do. ".repeat(12);
    let v2 = v.clone();
    let h = std::thread::spawn(move || {
        let t = Instant::now();
        let r = v2.synth(&long, "af_heart", 1.0);
        (r.map(|a| a.len()), t.elapsed())
    });
    std::thread::sleep(Duration::from_millis(150));
    let tc = Instant::now();
    v.cancel();
    let (r, _) = h.join().unwrap();
    let stop_latency = tc.elapsed();
    assert!(matches!(r, Err(SynthError::Cancelled)), "{r:?}");
    assert!(stop_latency < Duration::from_millis(400), "{stop_latency:?}");
}

#[test]
fn every_voice_speaks_and_unknown_voice_falls_back() {
    if !have_model() {
        return;
    }
    let v = Voice::new(Box::new(default_files), 6);
    for (name, _) in VOICES {
        for g in [G2pMode::Espeak, G2pMode::Misaki] {
            v.set_g2p(g);
            let a = v.synth("Hello there, how are you?", name, 1.0).unwrap();
            let secs = a.len() as f64 / 24000.0;
            assert!((0.6..4.0).contains(&secs), "{name} {g:?} {secs}");
            assert!(a.iter().all(|x| x.is_finite()));
        }
    }
    assert!(v.synth("Hello.", "zz_nobody", 1.0).unwrap().len() > 1000);
    // faster speech is shorter
    v.set_g2p(G2pMode::Espeak);
    let slow = v.synth("Speed changes the length of the audio.", "af_heart", 0.8).unwrap().len();
    let fast = v.synth("Speed changes the length of the audio.", "af_heart", 2.0).unwrap().len();
    assert!(fast * 2 < slow + slow / 5, "{fast} {slow}");
}

#[test]
fn voice_loads_after_speech_recognition_started_onnx_runtime() {
    if !have_model() {
        eprintln!("SKIP: no model");
        return;
    }
    // In the app, dictation creates the process's one ONNX Runtime environment first; the voice must reuse it
    // (ort refuses a second one: "only one environment is allowed per process").
    yappr_asr::ort_env().expect("speech recognition's environment");
    let v = Voice::new(Box::new(default_files), 2);
    assert!(v.synth("Hello.", "af_heart", 1.0).unwrap().len() > 1000);
}
