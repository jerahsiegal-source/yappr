//! Port of tests/test_tts_reader.py: the Reader with a fake voice and a fake output stream.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use yappr_tts::reader::{FillFn, FinishedFn};
use yappr_tts::{chunks_natural as chunks, OutputFactory, OutputStream, Reader, ReaderOptions, Synth, SynthError, AHEAD_S, SR};

/// Each chunk becomes 0.1 s of audio whose sample value encodes the chunk number.
struct FakeVoice {
    calls: Mutex<Vec<(String, f64)>>,
    delay: Mutex<Duration>,
}

impl FakeVoice {
    fn new(delay_ms: u64) -> Arc<Self> {
        Arc::new(FakeVoice { calls: Mutex::new(vec![]), delay: Mutex::new(Duration::from_millis(delay_ms)) })
    }
    fn n(&self) -> usize {
        self.calls.lock().len()
    }
}

impl Synth for FakeVoice {
    fn synth(&self, text: &str, _voice: &str, speed: f64) -> Result<Vec<f32>, SynthError> {
        std::thread::sleep(*self.delay.lock());
        let mut c = self.calls.lock();
        c.push((text.to_string(), speed));
        Ok(vec![c.len() as f32; (SR as f64 * 0.1) as usize])
    }
}

struct FakeStream {
    closed: Arc<AtomicBool>,
}
impl OutputStream for FakeStream {
    fn abort(&mut self) {}
    fn close(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

fn fake_output() -> OutputFactory {
    Arc::new(|_fill: FillFn, _fin: FinishedFn| Ok(Box::new(FakeStream { closed: Arc::new(AtomicBool::new(false)) }) as Box<dyn OutputStream>))
}

fn make(voice: Arc<dyn Synth>, speed: f64) -> (Arc<Reader>, Arc<Mutex<f64>>) {
    let st = Arc::new(Mutex::new(speed));
    let s2 = st.clone();
    let r = Reader::with_options(
        voice,
        Box::new(|| "af_heart".to_string()),
        Box::new(move || *s2.lock()),
        ReaderOptions { output: Some(fake_output()), ..Default::default() },
    );
    (r, st)
}

/// Pull `seconds` of audio through the reader; returns the samples and whether it is still going.
fn pump(r: &Reader, seconds: f64) -> (Vec<f32>, bool) {
    let block = 1200;
    let mut out = Vec::new();
    let mut more = true;
    for _ in 0..(seconds * SR as f64 / block as f64) as usize {
        let mut b = vec![0f32; block];
        more = r.fill(&mut b);
        out.extend(b);
        if !more {
            break;
        }
    }
    (out, more)
}

fn wait_for(cond: impl Fn() -> bool, timeout: f64) -> bool {
    let end = Instant::now() + Duration::from_secs_f64(timeout);
    while Instant::now() < end {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn text() -> String {
    ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"]
        .iter()
        .map(|w| format!("This is sentence number {w} of the test."))
        .collect::<Vec<_>>()
        .join(" ")
}

fn pieces() -> Vec<String> {
    chunks(&text()).into_iter().map(|c| c.text).collect()
}

/// Distinct positive sample values in order of first appearance (`dict.fromkeys(np.round(a[a > 0]))`).
fn order(audio: &[f32]) -> Vec<i64> {
    let mut v: Vec<i64> = Vec::new();
    for x in audio.iter().filter(|x| **x > 0.0) {
        let k = x.round() as i64;
        if !v.contains(&k) {
            v.push(k);
        }
    }
    v
}

#[test]
fn reads_every_chunk_in_order_then_finishes() {
    let v = FakeVoice::new(0);
    let (r, _) = make(v.clone(), 1.0);
    let n = pieces().len();
    assert!(r.speak(&text(), None));
    assert!(n >= 4);
    assert!(wait_for(|| v.n() == n && r.produced_all(), 3.0));
    let (audio, more) = pump(&r, 5.0);
    assert!(!more);
    assert_eq!(order(&audio), (1..=n as i64).collect::<Vec<_>>());
    assert_eq!(v.calls.lock().iter().map(|c| c.0.clone()).collect::<Vec<_>>(), pieces());
    assert!(r.stats().first_audio_s.is_some());
}

#[test]
fn pause_outputs_silence_and_resumes_where_it_was() {
    let v = FakeVoice::new(0);
    let (r, _) = make(v.clone(), 1.0);
    let n = pieces().len();
    r.speak(&text(), None);
    assert!(wait_for(|| v.n() == n, 3.0));
    let (a1, _) = pump(&r, 0.05);
    assert!(r.toggle_pause());
    let (silent, more) = pump(&r, 0.5);
    assert!(more && silent.iter().all(|x| *x == 0.0));
    assert!(!r.toggle_pause());
    let (a2, _) = pump(&r, 0.05);
    assert_eq!(*a1.last().unwrap(), 1.0);
    assert_eq!(a2[0], 1.0); // still in chunk 1
}

#[test]
fn speed_change_redoes_queued_chunks_at_new_speed() {
    let v = FakeVoice::new(0);
    let (r, st) = make(v.clone(), 1.0);
    let n = pieces().len();
    r.speak(&text(), None);
    assert!(wait_for(|| v.n() == n, 3.0));
    pump(&r, 0.05); // chunk 1 is playing
    *st.lock() = 1.5;
    r.set_speed(1.5);
    assert!(wait_for(|| v.n() == 2 * n - 1 && r.produced_all(), 3.0));
    let calls = v.calls.lock().clone();
    assert_eq!(calls[n..].iter().map(|c| c.1).collect::<Vec<_>>(), vec![1.5; n - 1]);
    assert_eq!(calls[n..].iter().map(|c| c.0.clone()).collect::<Vec<_>>(), pieces()[1..].to_vec());
    let (audio, more) = pump(&r, 10.0);
    assert!(!more);
    // chunk 1 finishes at the old speed, then the re-synthesized chunks play (the old ones are dropped)
    let mut want = vec![1i64];
    want.extend((n as i64 + 1)..(2 * n as i64));
    assert_eq!(order(&audio), want);
}

#[test]
fn silence_after_a_chunk_follows_the_speed() {
    let gap = |speed: f64| {
        let v = FakeVoice::new(0);
        let (r, _) = make(v.clone(), speed);
        r.speak(&text(), None);
        assert!(wait_for(|| v.n() == pieces().len() && r.produced_all(), 3.0));
        let (audio, _) = pump(&r, 10.0);
        let first_end = audio.iter().rposition(|x| *x == 1.0).unwrap();
        let second = audio.iter().position(|x| *x == 2.0).unwrap();
        (second - first_end - 1) as f64 / SR as f64
    };
    let pause = chunks(&text())[0].pause;
    assert!(pause > 0.0);
    for (speed, want) in [(1.0, pause), (2.0, pause / 2.0), (0.8, pause / 0.8)] {
        assert!((gap(speed) - want).abs() < 0.001, "speed {speed}: {} s, wanted {want} s", gap(speed));
    }
}

#[test]
fn a_new_read_replaces_the_old_one_and_empty_text_leaves_it_playing() {
    let v = FakeVoice::new(0);
    let (r, _) = make(v.clone(), 1.0);
    r.speak(&text(), None);
    assert!(wait_for(|| v.n() == pieces().len(), 3.0));
    assert!(!r.speak("  ", None));
    assert!(r.active());
    assert_eq!(order(&pump(&r, 0.05).0), [1]); // still the first text
    let before = v.n() as i64;
    assert!(r.speak("Something else.", None));
    assert!(wait_for(|| r.produced_all(), 3.0));
    assert_eq!(order(&pump(&r, 5.0).0), [before + 1]); // only the new text
}

#[test]
fn stop_silences_and_stops_producing() {
    let v = FakeVoice::new(50);
    let (r, _) = make(v.clone(), 1.0);
    r.speak(&text().repeat(5), None);
    assert!(wait_for(|| v.n() >= 1, 3.0));
    r.stop();
    let n = v.n();
    std::thread::sleep(Duration::from_millis(300));
    assert!(v.n() <= n + 1); // at most the chunk that was mid-synthesis
    let mut b = vec![0f32; 1200];
    assert!(!r.fill(&mut b));
    assert!(b.iter().all(|x| *x == 0.0));
    assert!(!r.active());
}

#[test]
fn synthesis_stays_ahead_but_bounded() {
    let v = FakeVoice::new(0);
    let (r, _) = make(v.clone(), 1.0);
    let long = (0..3000).map(|i| format!("Sentence number {i}.")).collect::<Vec<_>>().join(" ");
    r.speak(&long, None);
    std::thread::sleep(Duration::from_millis(500));
    assert!(v.n() < chunks(&long).len());
    let ahead = r.ahead_s();
    assert!(AHEAD_S <= ahead && ahead < AHEAD_S + 1.0, "{ahead}"); // synthesized ~20 s ahead, then waits
    r.stop();
}

/// Synthesis takes `delay` unless cancelled, like the real model with RunOptions terminate.
struct CancellableVoice {
    calls: Mutex<Vec<(String, f64)>>,
    delay: Mutex<Duration>,
    cancel: (std::sync::Mutex<bool>, std::sync::Condvar),
    lock: Mutex<()>,
}

impl Synth for CancellableVoice {
    fn synth(&self, text: &str, _voice: &str, speed: f64) -> Result<Vec<f32>, SynthError> {
        let _g = self.lock.lock();
        let (m, cv) = &self.cancel;
        let mut c = m.lock().unwrap();
        *c = false;
        let (c, _) = cv.wait_timeout_while(c, *self.delay.lock(), |c| !*c).unwrap();
        if *c {
            return Err(SynthError::Cancelled);
        }
        drop(c);
        let mut calls = self.calls.lock();
        calls.push((text.to_string(), speed));
        Ok(vec![calls.len() as f32; (SR as f64 * 0.1) as usize])
    }
    fn cancel(&self) {
        *self.cancel.0.lock().unwrap() = true;
        self.cancel.1.notify_all();
    }
}

#[test]
fn stop_cancels_inflight_synthesis_so_next_read_starts_fast() {
    let v = Arc::new(CancellableVoice {
        calls: Mutex::new(vec![]),
        delay: Mutex::new(Duration::from_secs(2)),
        cancel: (std::sync::Mutex::new(false), std::sync::Condvar::new()),
        lock: Mutex::new(()),
    });
    let (r, _) = make(v.clone(), 1.0);
    r.speak(&text(), None);
    std::thread::sleep(Duration::from_millis(100)); // first chunk is mid-synthesis (would take 2 s)
    let t = Instant::now();
    r.stop();
    *v.delay.lock() = Duration::from_millis(50);
    r.speak("A new short text to read now.", None);
    assert!(wait_for(|| !v.calls.lock().is_empty(), 1.0));
    assert!(t.elapsed().as_secs_f64() < 0.5);
    assert_eq!(v.calls.lock()[0].0, "A new short text to read now.");
}

#[test]
fn audio_device_failure_does_not_leave_reader_stuck() {
    let errors = Arc::new(Mutex::new(Vec::<String>::new()));
    let e2 = errors.clone();
    let broken: OutputFactory = Arc::new(|_f, _d| Err(anyhow::anyhow!("no default output device")));
    let r = Reader::with_options(
        FakeVoice::new(0),
        Box::new(|| "af_heart".into()),
        Box::new(|| 1.0),
        ReaderOptions {
            output: Some(broken),
            on_error: Some(Box::new(move |m| e2.lock().push(m.to_string()))),
            ..Default::default()
        },
    );
    assert!(!r.speak(&text(), None));
    assert!(!r.active());
    assert_eq!(errors.lock().as_slice(), ["Couldn't play sound — check your speakers"]);
}

/// A voice whose model can't load: the read stops and says so instead of sitting there silent.
struct BrokenVoice;
impl Synth for BrokenVoice {
    fn synth(&self, _t: &str, _v: &str, _s: f64) -> Result<Vec<f32>, SynthError> {
        Err(SynthError::Failed(anyhow::anyhow!("model file missing")))
    }
    fn loaded(&self) -> bool {
        false
    }
}

#[test]
fn voice_load_failure_reports_error_and_stops() {
    let errors = Arc::new(Mutex::new(Vec::<String>::new()));
    let e2 = errors.clone();
    let r = Reader::with_options(
        Arc::new(BrokenVoice),
        Box::new(|| "af_heart".into()),
        Box::new(|| 1.0),
        ReaderOptions {
            output: Some(fake_output()),
            on_error: Some(Box::new(move |m| e2.lock().push(m.to_string()))),
            ..Default::default()
        },
    );
    assert!(r.speak(&text(), None));
    assert!(wait_for(|| !r.active(), 2.0));
    assert_eq!(errors.lock().as_slice(), ["Couldn't load the voice — see the log"]);
}

#[test]
fn finished_stream_ends_the_read_and_calls_on_done() {
    // the output calls `finished` once fill() returns false, like PortAudio's finished_callback
    let done = Arc::new(AtomicU64::new(0));
    let d2 = done.clone();
    let out: OutputFactory = Arc::new(|fill: FillFn, fin: FinishedFn| {
        std::thread::spawn(move || {
            let mut b = vec![0f32; 2400];
            while fill(&mut b) {
                std::thread::sleep(Duration::from_millis(1));
            }
            fin();
        });
        Ok(Box::new(FakeStream { closed: Arc::new(AtomicBool::new(false)) }) as Box<dyn OutputStream>)
    });
    let r = Reader::with_options(
        FakeVoice::new(0),
        Box::new(|| "af_heart".into()),
        Box::new(|| 1.0),
        ReaderOptions { output: Some(out), on_done: Some(Box::new(move || {
            d2.fetch_add(1, Ordering::SeqCst);
        })), ..Default::default() },
    );
    assert!(r.speak(&text(), None));
    assert!(wait_for(|| !r.active(), 5.0));
    assert_eq!(done.load(Ordering::SeqCst), 1);
    assert_eq!(r.stats().underruns, 0);
}

#[test]
fn falls_back_to_second_output_when_first_fails() {
    let opened = Arc::new(Mutex::new(Vec::<u32>::new()));
    let (o1, o2) = (opened.clone(), opened.clone());
    let wasapi = move |_f: FillFn, _d: FinishedFn| -> anyhow::Result<Box<dyn OutputStream>> {
        o1.lock().push(11);
        Err(anyhow::anyhow!("WASAPI start failed"))
    };
    let other = move |_f: FillFn, _d: FinishedFn| -> anyhow::Result<Box<dyn OutputStream>> {
        o2.lock().push(0);
        Ok(Box::new(FakeStream { closed: Arc::new(AtomicBool::new(false)) }))
    };
    let out: OutputFactory = Arc::new(move |fill: FillFn, fin: FinishedFn| {
        let fin = Mutex::new(Some(fin));
        yappr_tts::output::open_first(&[&wasapi, &other], fill, move || {
            if let Some(f) = fin.lock().take() {
                f()
            }
        })
    });
    let r = Reader::with_options(
        FakeVoice::new(0),
        Box::new(|| "af_heart".into()),
        Box::new(|| 1.0),
        ReaderOptions { output: Some(out), ..Default::default() },
    );
    assert!(r.speak(&text(), None));
    assert_eq!(opened.lock().as_slice(), [11, 0]);
    assert!(r.active());
    r.stop();
}

#[test]
fn keepalive_runs_only_when_idle_and_not_busy() {
    struct Counting(AtomicU64);
    impl Synth for Counting {
        fn synth(&self, _t: &str, _v: &str, _s: f64) -> Result<Vec<f32>, SynthError> {
            Ok(vec![0.0; 10])
        }
        fn keepalive(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let v = Arc::new(Counting(AtomicU64::new(0)));
    let busy = Arc::new(AtomicBool::new(true));
    let b2 = busy.clone();
    let _r = Reader::with_options(
        v.clone(),
        Box::new(|| "af_heart".into()),
        Box::new(|| 1.0),
        ReaderOptions {
            output: Some(fake_output()),
            busy: Some(Box::new(move || b2.load(Ordering::SeqCst))),
            keepalive_every: Some(Duration::from_millis(50)),
            ..Default::default()
        },
    );
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(v.0.load(Ordering::SeqCst), 0); // busy (e.g. dictating): no keepalive
    busy.store(false, Ordering::SeqCst);
    assert!(wait_for(|| v.0.load(Ordering::SeqCst) > 0, 2.0));
}
