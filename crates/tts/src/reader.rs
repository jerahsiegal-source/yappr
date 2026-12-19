use crate::{chunks, clamp_speed, wasapi::Wake, Chunk, Voice, SR};
use anyhow::Result;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{mpsc, Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

const WARM_POLL: Duration = Duration::from_secs(60);
fn should_warm(reading: bool, busy: &impl Fn() -> bool) -> bool {
    !reading && !busy()
}
#[test]
fn warm_poll() {
    assert_eq!(WARM_POLL, Duration::from_secs(60));
    assert!(should_warm(false, &|| false));
    assert!(!should_warm(false, &|| true));
    assert!(!should_warm(true, &|| false));
}
pub const AHEAD_S: usize = 20;
pub trait Synthesis: Send + Sync + 'static {
    fn loaded(&self) -> bool {
        true
    }
    fn sequence(&self) -> u64;
    fn cancel(&self);
    fn synth_at(&self, text: &str, id: &str, speed: f32, seq: u64) -> Result<Vec<f32>>;
    fn keepalive(&self) -> Result<()> {
        Ok(())
    }
}
impl Synthesis for Voice {
    fn loaded(&self) -> bool {
        self.loaded()
    }
    fn sequence(&self) -> u64 {
        self.sequence()
    }
    fn cancel(&self) {
        self.cancel()
    }
    fn synth_at(&self, text: &str, id: &str, speed: f32, seq: u64) -> Result<Vec<f32>> {
        self.synth_at(text, id, speed, seq)
    }
    fn keepalive(&self) -> Result<()> {
        self.keepalive()
    }
}
#[derive(Clone, Default, Debug)]
pub struct Stats {
    pub chars: usize,
    pub first_audio_s: Option<f64>,
    pub first_synth_s: Option<f64>,
    pub underruns: usize,
    pub underrun_s: f64,
    pub chunks: usize,
    pub device_underflows: usize,
    pub backend: Option<&'static str>,
}
#[derive(Default)]
struct State {
    gen: u64,
    epoch: u64,
    active: bool,
    paused: bool,
    speed: f32,
    started: Option<Instant>,
    queue: VecDeque<Vec<f32>>,
    current: Vec<f32>,
    pos: usize,
    played: usize,
    next: usize,
    ahead: usize,
    starved: bool,
    stats: Stats,
    error: Option<String>,
    wake: Option<Arc<Wake>>,
}
impl State {
    fn wake(&self) {
        if let Some(w) = &self.wake {
            w.signal()
        }
    }
}
type Report = dyn Fn(&str, f32, Stats) + Send + Sync;
struct Shared {
    state: Mutex<State>,
    cv: Condvar,
    voice: Arc<dyn Synthesis>,
    report: Mutex<Option<Box<Report>>>,
    event: Arc<dyn Fn(Result<()>) + Send + Sync>,
}
pub struct Reader {
    inner: Arc<Shared>,
    output: Option<PathBuf>,
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.stop()
    }
}
impl Reader {
    /// Reopens the current default device on each read. Supply the absolute
    /// path to the native PortAudio DLL. The event runs on a worker thread.
    pub fn new(
        voice: Arc<dyn Synthesis>,
        output: PathBuf,
        event: impl Fn(Result<()>) + Send + Sync + 'static,
        busy: impl Fn() -> bool + Send + 'static,
    ) -> Self {
        let mut reader = Self::manual(voice);
        reader.output = Some(output);
        Arc::get_mut(&mut reader.inner).unwrap().event = Arc::new(event);
        let weak = Arc::downgrade(&reader.inner);
        thread::spawn(move || loop {
            thread::sleep(WARM_POLL);
            let Some(inner) = weak.upgrade() else { break };
            if should_warm(inner.state.lock().unwrap().active, &busy) {
                let _ = inner.voice.keepalive();
            }
        });
        reader
    }
    /// Pull mode for offline checks. Call fill at 24 kHz.
    pub fn manual(voice: Arc<dyn Synthesis>) -> Self {
        Self {
            inner: Arc::new(Shared {
                voice,
                state: Mutex::default(),
                cv: Condvar::new(),
                report: Mutex::default(),
                event: Arc::new(|_| {}),
            }),
            output: None,
        }
    }
    pub fn on_stats(&self, report: impl Fn(&str, f32, Stats) + Send + Sync + 'static) {
        *self.inner.report.lock().unwrap() = Some(Box::new(report))
    }
    pub fn active(&self) -> bool {
        self.inner.state.lock().unwrap().active
    }
    pub fn paused(&self) -> bool {
        self.inner.state.lock().unwrap().paused
    }
    pub fn stats(&self) -> Stats {
        self.inner.state.lock().unwrap().stats.clone()
    }
    pub fn error(&self) -> Option<String> {
        self.inner.state.lock().unwrap().error.clone()
    }
    pub fn toggle_pause(&self) -> bool {
        let mut s = self.inner.state.lock().unwrap();
        s.paused = s.active && !s.paused;
        s.wake();
        s.paused
    }
    pub fn stop(&self) {
        let mut s = self.inner.state.lock().unwrap();
        let stopped = s.active.then(|| (s.speed, s.stats.clone()));
        s.gen += 1;
        s.active = false;
        s.paused = false;
        s.wake();
        s.queue.clear();
        s.current = vec![];
        s.ahead = 0;
        self.inner.voice.cancel();
        self.inner.cv.notify_all();
        drop(s);
        if let (Some(f), Some((speed, stats))) = (&*self.inner.report.lock().unwrap(), stopped) {
            f("stopped", speed, stats)
        }
    }
    pub fn interrupt_for_dictation(&self) {
        self.stop()
    }
    pub fn set_speed(&self, speed: f32) {
        let mut s = self.inner.state.lock().unwrap();
        let speed = clamp_speed(speed);
        if speed == s.speed {
            return;
        }
        s.speed = speed;
        if s.active {
            s.epoch += 1;
            s.queue.clear();
            s.ahead = s.current.len() - s.pos;
            s.next = s.played;
            self.inner.voice.cancel();
            self.inner.cv.notify_all()
        }
    }
    pub fn speak(&self, text: &str, id: &str, speed: f32) -> bool {
        self.speak_at(text, id, speed, Instant::now())
    }
    pub fn speak_at(&self, text: &str, id: &str, speed: f32, t: Instant) -> bool {
        let pieces = chunks(text);
        if pieces.is_empty() {
            return false;
        }
        let inner = self.inner.clone();
        let output = match self
            .output
            .clone()
            .map(|p| Wake::new().map(|w| (p, Arc::new(w))))
        {
            Some(Err(_)) => return false,
            Some(Ok(o)) => Some(o),
            None => None,
        };
        let gen = {
            let mut s = inner.state.lock().unwrap();
            s.wake();
            inner.voice.cancel();
            *s = State {
                gen: s.gen + 1,
                active: true,
                speed: clamp_speed(speed),
                started: Some(t),
                stats: Stats {
                    chars: text.chars().count(),
                    chunks: pieces.len(),
                    ..Stats::default()
                },
                wake: output.as_ref().map(|o| o.1.clone()),
                ..State::default()
            };
            inner.cv.notify_all();
            s.gen
        };
        let id = id.to_owned();
        let worker = inner.clone();
        thread::spawn(move || worker.produce(gen, pieces, id));
        if let Some((path, wake)) = output {
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let result = crate::output::play(
                    &path,
                    |backend| {
                        let mut state = inner.state.lock().unwrap();
                        if state.gen == gen && state.active {
                            state.stats.backend = Some(backend);
                            let _ = tx.send(true);
                        }
                    },
                    |buf, underflow| inner.fill(gen, buf, underflow),
                    || inner.live(gen),
                    || inner.state.lock().unwrap().paused,
                    &wake,
                );
                inner.finish(gen, result);
            });
            return rx
                .recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|_| {
                    self.inner
                        .finish(gen, Err(anyhow::anyhow!("Cannot open speakers")));
                    false
                });
        }
        true
    }
    pub fn fill(&self, out: &mut [f32]) -> bool {
        let gen = self.inner.state.lock().unwrap().gen;
        let more = self.inner.fill(gen, out, false);
        if !more {
            self.inner.finish(gen, Ok(()))
        }
        more
    }
}
impl Shared {
    fn live(&self, gen: u64) -> bool {
        let s = self.state.lock().unwrap();
        s.gen == gen && s.active
    }
    fn finish(&self, gen: u64, result: Result<()>) {
        let mut s = self.state.lock().unwrap();
        if s.gen != gen || !s.active {
            return;
        }
        s.active = false;
        s.paused = false;
        s.wake();
        s.current = vec![];
        s.queue.clear();
        s.ahead = 0;
        s.error = result.as_ref().err().map(|e| format!("{e:#}"));
        self.voice.cancel();
        self.cv.notify_all();
        let snapshot = (s.speed, s.stats.clone());
        drop(s);
        if let Some(f) = &*self.report.lock().unwrap() {
            f("finished", snapshot.0, snapshot.1)
        }
        (self.event)(result)
    }
    fn produce(&self, gen: u64, pieces: Vec<Chunk>, id: String) {
        loop {
            let mut s = self.state.lock().unwrap();
            while s.gen == gen && s.active && (s.next == pieces.len() || s.ahead >= SR * AHEAD_S) {
                s = self.cv.wait(s).unwrap()
            }
            if s.gen != gen || !s.active {
                return;
            }
            let (epoch, speed, seq) = (s.epoch, s.speed, self.voice.sequence());
            let c = &pieces[s.next];
            drop(s);
            let t = Instant::now();
            let result = self.voice.synth_at(&c.text, &id, speed, seq);
            let mut s = self.state.lock().unwrap();
            if s.gen != gen || !s.active {
                return;
            }
            if epoch != s.epoch || (result.is_err() && self.voice.sequence() != seq) {
                continue;
            }
            let mut audio = match result {
                Ok(a) => a,
                Err(_) if self.voice.loaded() => {
                    // Keep one queue entry per source chunk for speed changes.
                    s.next += 1;
                    s.queue.push_back(Vec::new());
                    let snapshot = (s.speed, s.stats.clone());
                    drop(s);
                    if let Some(report) = &*self.report.lock().unwrap() {
                        report("skipped failed chunk", snapshot.0, snapshot.1)
                    }
                    continue;
                }
                Err(e) => {
                    drop(s);
                    self.finish(gen, Err(e.context("Voice synthesis failed")));
                    return;
                }
            };
            audio.resize(audio.len() + (SR as f32 * c.pause / speed) as usize, 0.);
            s.stats
                .first_synth_s
                .get_or_insert(t.elapsed().as_secs_f64());
            s.ahead += audio.len();
            s.queue.push_back(audio);
            s.next += 1;
        }
    }
    fn fill(&self, gen: u64, out: &mut [f32], underflow: bool) -> bool {
        out.fill(0.);
        let mut s = self.state.lock().unwrap();
        if s.gen != gen || !s.active {
            return false;
        }
        if s.paused {
            return true;
        }
        s.stats.device_underflows += usize::from(underflow);
        let mut w = 0;
        while w < out.len() {
            if s.pos == s.current.len() {
                let Some(audio) = s.queue.pop_front() else {
                    break;
                };
                s.current = audio;
                s.pos = 0;
                s.played += 1
            }
            let n = (out.len() - w).min(s.current.len() - s.pos);
            out[w..w + n].copy_from_slice(&s.current[s.pos..s.pos + n]);
            s.pos += n;
            s.ahead -= n;
            w += n;
        }
        if w > 0 && s.stats.first_audio_s.is_none() {
            s.stats.first_audio_s = Some(s.started.unwrap().elapsed().as_secs_f64())
        }
        if s.next < s.stats.chunks && s.ahead < SR * AHEAD_S && s.ahead + w >= SR * AHEAD_S {
            self.cv.notify_one()
        }
        if w < out.len() && s.next == s.stats.chunks {
            return false;
        }
        if w < out.len() && s.stats.first_audio_s.is_some() {
            if !s.starved {
                s.stats.underruns += 1
            }
            s.starved = true;
            s.stats.underrun_s += (out.len() - w) as f64 / SR as f64
        } else {
            s.starved = false
        }
        true
    }
}
#[cfg(test)]
impl Reader {
    pub(crate) fn buffered(&self) -> usize {
        self.inner.state.lock().unwrap().ahead
    }
}
