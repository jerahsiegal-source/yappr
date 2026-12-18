//! Plays text aloud: port of `tts.Reader`.
//!
//! Text is split into short chunks (`speech_text::chunks`). A producer thread synthesizes them ahead
//! of playback (up to AHEAD_S seconds); the output stream plays them back to back. The first chunk is
//! short so the first words start well under a second after the hotkey.
//!
//! Speed changes apply from the next chunk: queued audio is dropped and re-synthesized at the new
//! speed. Pause keeps the stream open and plays silence. All public methods are safe from any thread.

use crate::speech_text::{chunks_natural, Chunk};
use crate::voice::{Synth, SynthError, Voice};
use crate::{clamp_speed, py_round, AHEAD_S, SR};
use anyhow::Result;
use parking_lot::{Condvar, Mutex};
use std::collections::VecDeque;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// Fills a buffer with the next samples; false once everything has played.
pub type FillFn = Arc<dyn Fn(&mut [f32]) -> bool + Send + Sync>;
/// Called (once) when the stream has played everything.
pub type FinishedFn = Box<dyn FnOnce() + Send>;

/// A playing output stream (test hook: the Python `output=` parameter).
pub trait OutputStream: Send {
    fn abort(&mut self);
    fn close(&mut self);
}

/// Opens an output stream that pulls audio through `fill` and calls `finished` at the end.
pub type OutputFactory = Arc<dyn Fn(FillFn, FinishedFn) -> Result<Box<dyn OutputStream>> + Send + Sync>;

#[derive(Debug, Clone, Default)]
pub struct ReadStats {
    pub t0: Option<Instant>,
    pub chunks: usize,
    pub chars: usize,
    pub first_audio_s: Option<f64>,
    pub first_synth_s: Option<f64>,
    pub underruns: u32,
    pub underrun_s: f64,
}

#[derive(Default)]
pub struct ReaderOptions {
    pub on_error: Option<Box<dyn Fn(&str) + Send + Sync>>,
    pub busy: Option<Box<dyn Fn() -> bool + Send + Sync>>,
    pub on_done: Option<Box<dyn Fn() + Send + Sync>>,
    /// Replaces the WASAPI stream (tests, benchmarks).
    pub output: Option<OutputFactory>,
    /// Keepalive check interval (Python: 60 s).
    pub keepalive_every: Option<Duration>,
}

struct State {
    gen: u64,
    epoch: u64,
    chunks: Vec<Chunk>,
    next: usize,     // next chunk index to synthesize
    playing: isize,  // chunk index currently playing
    queue: VecDeque<(usize, Vec<f32>)>,
    cur: Option<Vec<f32>>,
    pos: usize,
    produced_all: bool,
    paused: bool,
    active: bool,
    starved: bool,
    stream: Option<Box<dyn OutputStream>>,
    speed: f64,
    stats: ReadStats,
}

impl State {
    fn ahead_s(&self) -> f64 {
        let mut n: usize = self.queue.iter().map(|(_, a)| a.len()).sum();
        if let Some(c) = &self.cur {
            n += c.len() - self.pos;
        }
        n as f64 / SR as f64
    }
}

pub struct Reader {
    voice: Arc<dyn Synth>,
    get_voice: Box<dyn Fn() -> String + Send + Sync>,
    get_speed: Box<dyn Fn() -> f64 + Send + Sync>,
    opts: ReaderOptions,
    st: Mutex<State>,
    cv: Condvar,
    me: Weak<Reader>,
}

impl Reader {
    /// The app's constructor (docs/rust-architecture.md).
    pub fn new(
        voice: Arc<Voice>,
        get_voice: Box<dyn Fn() -> String + Send + Sync>,
        get_speed: Box<dyn Fn() -> f64 + Send + Sync>,
        on_error: Box<dyn Fn(&str) + Send + Sync>,
        busy: Box<dyn Fn() -> bool + Send + Sync>,
    ) -> Arc<Self> {
        Self::with_options(
            voice,
            get_voice,
            get_speed,
            ReaderOptions { on_error: Some(on_error), busy: Some(busy), ..Default::default() },
        )
    }

    pub fn with_options(
        voice: Arc<dyn Synth>,
        get_voice: Box<dyn Fn() -> String + Send + Sync>,
        get_speed: Box<dyn Fn() -> f64 + Send + Sync>,
        opts: ReaderOptions,
    ) -> Arc<Self> {
        let speed = clamp_speed(get_speed());
        let r = Arc::new_cyclic(|me| Reader {
            voice,
            get_voice,
            get_speed,
            opts,
            st: Mutex::new(State {
                gen: 0,
                epoch: 0,
                chunks: Vec::new(),
                next: 0,
                playing: -1,
                queue: VecDeque::new(),
                cur: None,
                pos: 0,
                produced_all: false,
                paused: false,
                active: false,
                starved: false,
                stream: None,
                speed,
                stats: ReadStats::default(),
            }),
            cv: Condvar::new(),
            me: me.clone(),
        });
        let every = r.opts.keepalive_every.unwrap_or(Duration::from_secs(60));
        let weak = Arc::downgrade(&r);
        std::thread::Builder::new()
            .name("tts-keepalive".into())
            .spawn(move || keepalive_loop(weak, every))
            .ok();
        r
    }

    // ---------------------------------------------------------------- public
    pub fn active(&self) -> bool {
        self.st.lock().active
    }

    pub fn paused(&self) -> bool {
        self.st.lock().paused
    }

    pub fn speed(&self) -> f64 {
        self.st.lock().speed
    }

    pub fn stats(&self) -> ReadStats {
        self.st.lock().stats.clone()
    }

    /// Start reading `text` (already cleaned). Stops anything currently being read.
    pub fn speak(&self, text: &str, t0: Option<Instant>) -> bool {
        let cs = chunks_natural(text);
        if cs.is_empty() {
            return false;
        }
        self.stop();
        let t0 = t0.unwrap_or_else(Instant::now);
        let gen = {
            let mut s = self.st.lock();
            s.gen += 1;
            let n = cs.len();
            s.chunks = cs;
            s.next = 0;
            s.playing = -1;
            s.queue.clear();
            s.cur = None;
            s.pos = 0;
            s.produced_all = false;
            s.paused = false;
            s.starved = false;
            s.active = true;
            s.speed = clamp_speed((self.get_speed)());
            s.stats = ReadStats { t0: Some(t0), chunks: n, chars: text.chars().count(), ..Default::default() };
            s.gen
        };
        let me = self.me.clone();
        std::thread::Builder::new()
            .name("tts-produce".into())
            .spawn(move || {
                if let Some(r) = me.upgrade() {
                    r.produce(gen)
                }
            })
            .ok();
        if let Err(e) = self.open_stream(gen) {
            log::error!("could not open the audio output: {e:#}");
            self.stop();
            self.error("Couldn't play sound — check your speakers");
            return false;
        }
        true
    }

    fn error(&self, msg: &str) {
        if let Some(f) = &self.opts.on_error {
            f(msg);
        }
    }

    pub fn stop(&self) {
        let (was, stream) = {
            let mut s = self.st.lock();
            let was = s.active;
            s.gen += 1;
            s.active = false;
            s.paused = false;
            s.queue.clear();
            s.cur = None;
            self.cv.notify_all();
            (was, s.stream.take())
        };
        self.voice.cancel();
        if let Some(mut stream) = stream {
            stream.abort();
            stream.close();
        }
        if was {
            self.log_stats("stopped");
        }
    }

    /// Returns true if now paused.
    pub fn toggle_pause(&self) -> bool {
        let mut s = self.st.lock();
        if !s.active {
            return false;
        }
        s.paused = !s.paused;
        s.paused
    }

    /// New speed from the next chunk on; already-synthesized audio is redone at the new speed.
    pub fn set_speed(&self, speed: f64) {
        let speed = clamp_speed(speed);
        {
            let mut s = self.st.lock();
            if speed == s.speed {
                return;
            }
            s.speed = speed;
            if !s.active {
                return;
            }
            s.epoch += 1;
            s.queue.clear();
            s.next = (s.playing + 1) as usize;
            s.produced_all = false;
            self.cv.notify_all();
        }
        self.voice.cancel();
    }

    /// Test/inspection hooks mirroring the Python attributes.
    pub fn produced_all(&self) -> bool {
        self.st.lock().produced_all
    }
    pub fn ahead_s(&self) -> f64 {
        self.st.lock().ahead_s()
    }

    // ---------------------------------------------------------------- producer
    fn produce(&self, gen: u64) {
        let voice = (self.get_voice)();
        loop {
            let (idx, epoch, speed, ch) = {
                let mut s = self.st.lock();
                while s.gen == gen && (s.next >= s.chunks.len() || s.ahead_s() > AHEAD_S) {
                    if s.next >= s.chunks.len() {
                        s.produced_all = true;
                    }
                    self.cv.wait_for(&mut s, Duration::from_millis(500));
                }
                if s.gen != gen {
                    return;
                }
                let idx = s.next;
                s.next += 1;
                (idx, s.epoch, s.speed, s.chunks[idx].clone())
            };
            let t = Instant::now();
            let mut audio = match self.voice.synth(&ch.text, &voice, speed) {
                Ok(a) => a,
                Err(SynthError::Cancelled) => {
                    // a cancel aimed at an older read/speed can land on this chunk: redo it
                    let mut s = self.st.lock();
                    if s.gen == gen && s.epoch == epoch && s.next == idx + 1 {
                        s.next = idx;
                    }
                    continue;
                }
                Err(SynthError::Failed(e)) => {
                    log::error!("synthesis failed for chunk {idx}: {e:#}");
                    if !self.voice.loaded() {
                        // model missing/corrupt: don't sit there silent
                        let mine = self.st.lock().gen == gen;
                        if mine {
                            let me = self.me.clone();
                            std::thread::spawn(move || {
                                if let Some(r) = me.upgrade() {
                                    r.stop()
                                }
                            });
                            self.error("Couldn't load the voice — see the log");
                        }
                        return;
                    }
                    Vec::new()
                }
            };
            let pad = (SR as f64 * ch.pause / speed.max(0.5)) as usize;
            audio.extend(std::iter::repeat(0f32).take(pad));
            let mut s = self.st.lock();
            if s.gen != gen {
                return;
            }
            if s.epoch != epoch {
                continue; // speed changed while synthesizing: next was rewound, redo it
            }
            if s.stats.first_synth_s.is_none() {
                s.stats.first_synth_s = Some(py_round(t.elapsed().as_secs_f64(), 3));
            }
            s.queue.push_back((idx, audio));
            if s.next >= s.chunks.len() {
                s.produced_all = true; // so playback can end right after the last chunk
            }
            self.cv.notify_all();
        }
    }

    // ---------------------------------------------------------------- playback
    fn open_stream(&self, gen: u64) -> Result<()> {
        let me = self.me.clone();
        let fill: FillFn = Arc::new(move |out: &mut [f32]| match me.upgrade() {
            Some(r) => r.fill(out),
            None => {
                out.fill(0.0);
                false
            }
        });
        let me2 = self.me.clone();
        let finished: FinishedFn = Box::new(move || {
            if let Some(r) = me2.upgrade() {
                r.finished(gen)
            }
        });
        {
            if self.st.lock().gen != gen {
                return Ok(()); // stopped meanwhile: don't open anything
            }
        }
        let stream = match &self.opts.output {
            Some(f) => f(fill, finished)?,
            None => crate::output::open_wasapi(fill, finished)?,
        };
        let mut s = self.st.lock();
        if s.gen == gen {
            s.stream = Some(stream);
        } else {
            drop(s);
            let mut stream = stream; // stopped while starting
            stream.abort();
            stream.close();
        }
        Ok(())
    }

    /// Fill `out` with the next samples. Returns false once everything has played.
    pub fn fill(&self, out: &mut [f32]) -> bool {
        let n = out.len();
        let mut w = 0;
        let mut s = self.st.lock();
        if s.paused || !s.active {
            out.fill(0.0);
            return s.active;
        }
        while w < n {
            if s.cur.as_ref().map_or(true, |c| s.pos >= c.len()) {
                let Some((idx, a)) = s.queue.pop_front() else { break };
                s.cur = Some(a);
                s.pos = 0;
                s.playing = idx as isize;
                self.cv.notify_all();
            }
            let st = &mut *s;
            let cur = st.cur.as_ref().unwrap();
            let take = (n - w).min(cur.len() - st.pos);
            out[w..w + take].copy_from_slice(&cur[st.pos..st.pos + take]);
            st.pos += take;
            w += take;
        }
        if w > 0 && s.stats.first_audio_s.is_none() {
            if let Some(t0) = s.stats.t0 {
                s.stats.first_audio_s = Some(py_round(t0.elapsed().as_secs_f64(), 3));
            }
        }
        if w < n {
            out[w..].fill(0.0);
            if s.produced_all && s.queue.is_empty() && s.next >= s.chunks.len() {
                return false;
            }
            if s.stats.first_audio_s.is_some() {
                // a gap in the middle of reading
                if !s.starved {
                    s.stats.underruns += 1;
                }
                s.starved = true;
                s.stats.underrun_s += (n - w) as f64 / SR as f64;
            }
        } else {
            s.starved = false;
        }
        true
    }

    fn finished(&self, gen: u64) {
        let stream = {
            let mut s = self.st.lock();
            if s.gen != gen {
                return;
            }
            s.active = false;
            s.stream.take()
        };
        if let Some(mut stream) = stream {
            stream.close(); // never joins its own thread
        }
        self.log_stats("finished");
        if let Some(f) = &self.opts.on_done {
            f();
        }
    }

    fn log_stats(&self, how: &str) {
        let (s, speed) = {
            let g = self.st.lock();
            (g.stats.clone(), g.speed)
        };
        if s.t0.is_some() {
            log::info!(
                "read {} at {:.1}x: {} chars, {} chunks, first audio {:.3}s (first synth {:.3}s), gaps {} ({:.2}s), device underflows {}",
                how,
                speed,
                s.chars,
                s.chunks,
                s.first_audio_s.unwrap_or(-1.0),
                s.first_synth_s.unwrap_or(-1.0),
                s.underruns,
                s.underrun_s,
                crate::output::UNDERFLOWS.load(std::sync::atomic::Ordering::Relaxed)
            );
        }
    }
}

fn keepalive_loop(me: Weak<Reader>, every: Duration) {
    loop {
        // sleep in short steps so a dropped Reader ends this thread promptly
        let end = Instant::now() + every;
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(250).min(every));
            if me.strong_count() == 0 {
                return;
            }
        }
        let Some(r) = me.upgrade() else { return };
        let busy = r.opts.busy.as_ref().map_or(false, |b| b());
        if !r.active() && !busy {
            r.voice.keepalive();
        }
    }
}
