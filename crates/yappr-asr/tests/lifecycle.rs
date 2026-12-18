//! Transcriber lifecycle (port of stt.Transcriber: load on demand, pin/unpin, idle unload, reload).

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use common::*;
use yappr_asr::Transcriber;

#[test]
fn load_pin_idle_unload_reload() {
    let Some(files) = model_files() else { return };
    let loads = Arc::new(AtomicUsize::new(0));
    let l2 = loads.clone();
    let t = Transcriber::new(
        Box::new(move || {
            l2.fetch_add(1, Ordering::SeqCst);
            Ok(files.clone())
        }),
        4,
        0.3,
    );
    assert!(!t.loaded());
    t.preload_async();
    for _ in 0..600 {
        if t.loaded() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(t.loaded(), "preload");

    // pinned (meeting running): never unloads
    t.pin();
    std::thread::sleep(Duration::from_millis(400));
    t.idle_check();
    assert!(t.loaded());
    t.unpin(); // also counts as use
    t.idle_check();
    assert!(t.loaded());
    std::thread::sleep(Duration::from_millis(400));
    t.idle_check();
    assert!(!t.loaded(), "idle unload");

    // used again: reloads on demand, and the result is unchanged
    let short = read_wav("short.wav");
    let want = expected()["short"]["transcribe"].as_str().unwrap().to_string();
    assert_eq!(t.transcribe(&short).unwrap(), want);
    assert!(t.loaded());

    // 0 = never unload
    t.set_idle_unload_s(0.0);
    std::thread::sleep(Duration::from_millis(400));
    t.idle_check();
    assert!(t.loaded());

    // concurrent dictation + meeting segments share the run lock
    let t2 = t.clone();
    let meeting = read_wav("meeting.wav");
    let h = std::thread::spawn(move || t2.transcribe_segments(&meeting).unwrap().len());
    for _ in 0..3 {
        assert_eq!(t.transcribe(&short).unwrap(), want);
    }
    assert_eq!(h.join().unwrap(), expected()["meeting"]["segments"].as_array().unwrap().len());

    t.unload();
    assert!(!t.loaded());
    assert!(loads.load(Ordering::SeqCst) >= 2);
}

#[test]
fn missing_files_is_an_error_not_a_panic() {
    let t = Transcriber::new(Box::new(|| anyhow::bail!("not downloaded")), 1, 0.0);
    assert!(t.ensure_loaded().is_err());
    assert!(!t.loaded());
    // silence never needs the model
    assert_eq!(t.transcribe(&vec![0.0; 16000]).unwrap(), "");
}
