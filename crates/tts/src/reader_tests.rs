use super::*;
use anyhow::{ensure, Result};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Condvar, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<(String, f32)>>,
    seq: Mutex<u64>,
    wake: Condvar,
    delay: AtomicU64,
    serial: Mutex<()>,
    entered: AtomicU64,
    fail_second: bool,
}
impl Synthesis for Fake {
    fn sequence(&self) -> u64 {
        *self.seq.lock().unwrap()
    }
    fn cancel(&self) {
        *self.seq.lock().unwrap() += 1;
        self.wake.notify_all()
    }
    fn synth_at(&self, text: &str, _: &str, speed: f32, seq: u64) -> Result<Vec<f32>> {
        let _lock = self.serial.lock().unwrap();
        let delay = Duration::from_millis(self.delay.load(Ordering::Relaxed));
        self.entered.fetch_add(1, Ordering::Relaxed);
        if !delay.is_zero() {
            let (g, _) = self
                .wake
                .wait_timeout_while(self.seq.lock().unwrap(), delay, |n| *n == seq)
                .unwrap();
            ensure!(*g == seq, "cancelled");
        }
        let mut calls = self.calls.lock().unwrap();
        calls.push((text.into(), speed));
        ensure!(!self.fail_second || calls.len() != 2, "bad chunk");
        Ok(vec![calls.len() as f32; 2400])
    }
}
fn make() -> (Arc<Fake>, Reader, String) {
    let voice = Arc::new(Fake::default());
    let r = Reader::manual(voice.clone());
    let text = "one two three four five six seven eight nine ten"
        .split_whitespace()
        .map(|w| format!("This is sentence number {w} of the test."))
        .collect::<Vec<_>>()
        .join(" ");
    (voice, r, text)
}
fn wait(f: impl Fn() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(5))
    }
}
fn pump(r: &Reader, n: usize) -> (Vec<usize>, bool) {
    let mut v = vec![];
    let mut more = true;
    for _ in 0..n {
        let mut buf = [0.; 1200];
        more = r.fill(&mut buf);
        v.extend(buf.into_iter().filter(|&x| x > 0.).map(|x| x as usize));
        if !more {
            break;
        }
    }
    v.dedup();
    (v, more)
}
#[test]
fn fixes1_skip_chunk() {
    let (_, _, t) = make();
    let v = Arc::new(Fake {
        fail_second: true,
        ..Default::default()
    });
    let r = Reader::manual(v.clone());
    let n = chunks(&t).len();
    assert!(r.speak(&t, DEFAULT_VOICE, 1.));
    wait(|| r.error().is_some() || v.calls.lock().unwrap().len() == n);
    assert_eq!(
        pump(&r, 100),
        ((1..=n).filter(|i| *i != 2).collect(), false)
    );
    assert!(r.error().is_none());
}
#[test]
fn ordered() {
    let (v, r, t) = make();
    let cs = chunks(&t);
    let n = cs.len();
    assert!(n >= 4 && r.speak(&t, DEFAULT_VOICE, 1.));
    wait(|| v.calls.lock().unwrap().len() == n);
    assert_eq!(pump(&r, 100), ((1..=n).collect(), false));
    assert_eq!(
        v.calls
            .lock()
            .unwrap()
            .iter()
            .map(|x| x.0.clone())
            .collect::<Vec<_>>(),
        cs.into_iter().map(|c| c.text).collect::<Vec<_>>()
    );
    assert!(r.stats().first_audio_s.is_some())
}
#[test]
fn pause() {
    let (v, r, t) = make();
    r.speak(&t, DEFAULT_VOICE, 1.);
    wait(|| v.calls.lock().unwrap().len() == r.stats().chunks);
    assert_eq!(pump(&r, 1).0, [1]);
    assert!(r.toggle_pause());
    assert_eq!(pump(&r, 10), (vec![], true));
    assert!(!r.toggle_pause());
    assert_eq!(pump(&r, 1).0, [1]);
}
#[test]
fn speed() {
    let (v, r, t) = make();
    let cs = chunks(&t);
    let n = cs.len();
    r.speak(&t, DEFAULT_VOICE, 1.);
    wait(|| v.calls.lock().unwrap().len() == n);
    pump(&r, 1);
    r.set_speed(1.5);
    wait(|| v.calls.lock().unwrap().len() == 2 * n - 1);
    assert_eq!(
        v.calls.lock().unwrap()[n..],
        cs[1..]
            .iter()
            .map(|x| (x.text.clone(), 1.5))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        pump(&r, 200),
        (std::iter::once(1).chain(n + 1..2 * n).collect(), false)
    )
}
#[test]
fn stop() {
    let (v, r, t) = make();
    v.delay.store(50, Ordering::Relaxed);
    r.speak(&t.repeat(5), DEFAULT_VOICE, 1.);
    wait(|| !v.calls.lock().unwrap().is_empty());
    r.interrupt_for_dictation();
    let n = v.calls.lock().unwrap().len();
    thread::sleep(Duration::from_millis(300));
    assert!(v.calls.lock().unwrap().len() <= n + 1);
    let mut b = [1.; 1200];
    assert!(!r.fill(&mut b) && b == [0.; 1200] && !r.active());
}
#[test]
fn bounds() {
    assert_eq!(clamp_speed(5.), 2.);
    assert_eq!(clamp_speed(0.1), 0.8)
}
#[test]
fn bounded_queue() {
    let (v, r, _) = make();
    let text = (0..3000)
        .map(|i| format!("Sentence number {i}. "))
        .collect::<String>();
    r.speak(&text, DEFAULT_VOICE, 1.);
    wait(|| r.buffered() >= AHEAD_S * SR);
    assert!(r.buffered() < (AHEAD_S + 1) * SR);
    assert!(v.calls.lock().unwrap().len() < chunks(&text).len());
    r.stop()
}
#[test]
fn interrupt() {
    let (v, r, t) = make();
    v.delay.store(2000, Ordering::Relaxed);
    r.speak(&t, DEFAULT_VOICE, 1.);
    wait(|| v.entered.load(Ordering::Relaxed) > 0);
    let start = Instant::now();
    r.stop();
    v.delay.store(50, Ordering::Relaxed);
    let next = "A new short text to read now.";
    r.speak(next, DEFAULT_VOICE, 1.);
    wait(|| !v.calls.lock().unwrap().is_empty());
    assert!(start.elapsed() < Duration::from_millis(500));
    assert_eq!(v.calls.lock().unwrap()[0].0, next)
}
#[test]
fn late_cancel_retries_current_chunk() {
    let (v, r, _) = make();
    let text = "A new short text to read now.";
    v.delay.store(2000, Ordering::Relaxed);
    assert!(r.speak(text, DEFAULT_VOICE, 1.));
    wait(|| v.entered.load(Ordering::Relaxed) == 1);
    v.delay.store(0, Ordering::Relaxed);
    v.cancel();
    wait(|| !v.calls.lock().unwrap().is_empty() || !r.active());
    assert_eq!(*v.calls.lock().unwrap(), [(text.to_owned(), 1.)]);
    assert_eq!(pump(&r, 100).0, [1]);
}
#[test]
fn broken_device() {
    let (v, _, t) = make();
    let (tx, rx) = std::sync::mpsc::channel();
    let r = Reader::new(
        v,
        "missing".into(),
        move |e| tx.send(e.is_err()).unwrap(),
        || false,
    );
    assert!(!r.speak(&t, DEFAULT_VOICE, 1.));
    assert!(!r.active() && rx.recv().unwrap());
}
#[test]
fn missing_model() {
    let r = Reader::manual(Arc::new(Voice::new("missing", "missing")));
    r.speak("Hello.", DEFAULT_VOICE, 1.);
    wait(|| !r.active());
    assert!(r.error().unwrap().contains("Kokoro"))
}
#[test]
fn fallback() {
    let mut opened = vec![];
    let result = output::fallback(|kind| {
        opened.push(kind);
        ensure!(kind == 2, "WASAPI start failed");
        Ok(())
    });
    assert!(result.is_ok());
    assert_eq!(opened, [13, 2]);
}
#[test]
fn early_cancel() {
    let v = Voice::new("missing", "missing");
    let seq = v.sequence();
    v.cancel();
    assert_eq!(
        v.synth_at("Hello.", DEFAULT_VOICE, 1., seq)
            .unwrap_err()
            .to_string(),
        "Cancelled"
    )
}
#[test]
fn normalization() {
    assert_eq!(
        normalize("$42.50 on 11/23/2026 at 9:05 AM"),
        "42 dollars and 50 cents on November 23rd, 2026 at 9 oh 5 A M"
    );
    assert_eq!(
        normalize("Dr. Ali sent sam@example.com a 1 MB PDF"),
        "Doctor Ali sent sam at example dot com a 1 megabyte P D F"
    );
}
