//! Meeting note-taker (port of meeting.py's recording side; the text parts live in yappr_core::meeting_text).
//!
//! Records two tracks: your mic ("Me") and what your speakers play ("Others", via WASAPI loopback, so it works
//! with Meet in a browser, Zoom, Teams, Slack, Discord...). Audio goes straight to disk in 5-minute chunks
//! (16 kHz mono, 16-bit WAV, written as it arrives), so memory stays flat however long the call is. Each finished
//! chunk is transcribed locally in the background while the call goes on, then its audio is deleted. At the end,
//! the text transcript (never audio) goes to the AI for a summary.
//!
//! The Python app wrote FLAC chunks. A call cut off under it can still be recovered here: recovery reads both.

use anyhow::Result;
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use yappr_core::config::Entry;
use yappr_core::meeting_text::{event_info, fmt_ts, merge_segments, summarize_folder};
use yappr_win::capture::{MeetingSource, TrackSink};

pub const SR: usize = 16_000;
pub const CHUNK_S: usize = 300;

/// The speech-to-text a meeting needs (yappr_asr::Transcriber; a fake in tests).
pub trait Stt: Send + Sync {
    fn pin(&self);
    fn unpin(&self);
    fn transcribe_segments(&self, audio: &[f32]) -> Result<Vec<(f64, f64, String)>>;
}

impl Stt for yappr_asr::Transcriber {
    fn pin(&self) {
        yappr_asr::Transcriber::pin(self)
    }
    fn unpin(&self) {
        yappr_asr::Transcriber::unpin(self)
    }
    fn transcribe_segments(&self, audio: &[f32]) -> Result<Vec<(f64, f64, String)>> {
        yappr_asr::Transcriber::transcribe_segments(self, audio)
    }
}

pub type Summarizer = Arc<dyn Fn(&Path, &[String]) -> Result<()> + Send + Sync>;

// ------------------------------------------------------------------ WAV chunks
fn wav_header(data_bytes: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data_bytes).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
    h[24..28].copy_from_slice(&(SR as u32).to_le_bytes());
    h[28..32].copy_from_slice(&(SR as u32 * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    h
}

struct WavWriter {
    f: std::fs::File,
    bytes: u32,
}

impl WavWriter {
    fn create(p: &Path) -> Result<WavWriter> {
        let mut f = std::fs::File::create(p)?;
        f.write_all(&wav_header(0))?;
        Ok(WavWriter { f, bytes: 0 })
    }

    fn write(&mut self, x: &[f32]) -> Result<()> {
        let mut buf = Vec::with_capacity(x.len() * 2);
        for &s in x {
            // soundfile's PCM_16: clip, scale by 32767... it uses 0x7FFF for positive and 0x8000 for negative
            let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            buf.extend_from_slice(&v.to_le_bytes());
        }
        self.f.write_all(&buf)?;
        self.bytes += buf.len() as u32;
        Ok(())
    }

    fn close(mut self) -> Result<()> {
        self.f.seek(SeekFrom::Start(0))?;
        self.f.write_all(&wav_header(self.bytes))?;
        self.f.flush()?;
        Ok(())
    }
}

/// Read a 16 kHz mono 16-bit chunk. Tolerates a header never finalised (crash): reads to the end of the file.
pub fn read_wav_chunk(p: &Path) -> Result<Vec<f32>> {
    let mut b = Vec::new();
    std::fs::File::open(p)?.read_to_end(&mut b)?;
    anyhow::ensure!(b.len() >= 44 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE", "not a WAV file");
    // find the data chunk (our files have it at 36, but be lenient)
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        if id == b"data" {
            let start = i + 8;
            let end = if len == 0 || start + len > b.len() { b.len() } else { start + len };
            let body = &b[start..end - (end - start) % 2];
            return Ok(body.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect());
        }
        i += 8 + len + (len % 2);
    }
    anyhow::bail!("no audio in {}", p.display())
}

/// Read a FLAC chunk left by the Python app.
pub fn read_flac_chunk(p: &Path) -> Result<Vec<f32>> {
    let mut r = claxon::FlacReader::open(p)?;
    let bits = r.streaminfo().bits_per_sample;
    let scale = 1.0 / (1u64 << (bits - 1)) as f32;
    let mut out = Vec::new();
    for s in r.samples() {
        out.push(s? as f32 * scale);
    }
    Ok(out)
}

pub fn read_chunk(p: &Path) -> Result<Vec<f32>> {
    match p.extension().and_then(|e| e.to_str()) {
        Some("flac") => read_flac_chunk(p),
        _ => read_wav_chunk(p),
    }
}

// ------------------------------------------------------------------ tracks
struct TrackState {
    pos: usize,
    file: Option<WavWriter>,
    idx: i64,
    finished: usize,
    peak: f32,
}

/// Writes one 16 kHz mono timeline into fixed-length chunks; pads gaps with silence.
pub struct Track {
    folder: PathBuf,
    name: String,
    chunk_len: usize,
    st: Mutex<TrackState>,
}

impl Track {
    pub fn new(folder: &Path, name: &str, chunk_s: usize) -> Track {
        Track {
            folder: folder.to_path_buf(),
            name: name.into(),
            chunk_len: chunk_s * SR,
            st: Mutex::new(TrackState { pos: 0, file: None, idx: -1, finished: 0, peak: 0.0 }),
        }
    }

    pub fn path(&self, i: usize) -> PathBuf {
        self.folder.join(format!("{}_{i:04}.wav", self.name))
    }

    fn write_locked(&self, st: &mut TrackState, mut x: &[f32]) {
        if !x.is_empty() {
            let m = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            st.peak = (st.peak * 0.8).max(m);
        }
        while !x.is_empty() {
            let i = st.pos / self.chunk_len;
            if i as i64 != st.idx {
                if let Some(f) = st.file.take() {
                    let _ = f.close();
                }
                match WavWriter::create(&self.path(i)) {
                    Ok(f) => st.file = Some(f),
                    Err(e) => log::error!("meeting audio {}: {e}", self.name),
                }
                st.idx = i as i64;
            }
            let room = (i + 1) * self.chunk_len - st.pos;
            let n = room.min(x.len());
            if let Some(f) = st.file.as_mut() {
                if let Err(e) = f.write(&x[..n]) {
                    log::error!("meeting audio {}: {e}", self.name);
                }
            }
            x = &x[n..];
            st.pos += n;
            if st.pos % self.chunk_len == 0 {
                // chunk full: finalise the file now so it can be read safely
                if let Some(f) = st.file.take() {
                    let _ = f.close();
                }
                st.finished = st.pos / self.chunk_len;
            }
        }
    }

    /// Fill silence up to `target` samples (computed and written in one lock hold).
    pub fn pad_to(&self, target: usize) {
        let mut st = self.st.lock();
        if target > st.pos {
            let gap = vec![0.0f32; target - st.pos];
            self.write_locked(&mut st, &gap);
        }
    }

    pub fn close(&self) {
        let mut st = self.st.lock();
        if let Some(f) = st.file.take() {
            let _ = f.close();
        }
        st.finished = st.pos.div_ceil(self.chunk_len); // the partial last chunk is final too
    }

    pub fn pos(&self) -> usize {
        self.st.lock().pos
    }
    pub fn finished(&self) -> usize {
        self.st.lock().finished
    }
    pub fn peak(&self) -> f32 {
        self.st.lock().peak
    }
}

impl TrackSink for Track {
    fn write(&self, samples: &[f32]) {
        let mut st = self.st.lock();
        self.write_locked(&mut st, samples);
    }
}

// ------------------------------------------------------------------ the session
pub type CaptureFactory = Box<dyn Fn(Arc<dyn TrackSink>, Arc<dyn TrackSink>) -> Result<Box<dyn MeetingSource>> + Send + Sync>;

struct Shared {
    dir: PathBuf,
    audio_dir: PathBuf,
    title: String,
    started: chrono::DateTime<chrono::Local>,
    chunk_s: usize,
    event: Map<String, Value>,
    tracks: [Arc<Track>; 2],
    stt: Arc<dyn Stt>,
    summarize: Summarizer,
    dictionary: Arc<dyn Fn() -> Arc<Vec<Entry>> + Send + Sync>,
    on_status: Arc<dyn Fn(&str) + Send + Sync>,
    failed_chunks: Mutex<Vec<usize>>,
    notes: Mutex<Vec<(f64, String)>>,
    append_lock: Mutex<()>,
    carry: Mutex<[(Vec<f32>, f64); 2]>,
    error: Mutex<Option<String>>,
}

pub struct MeetingSession {
    sh: Arc<Shared>,
    new_capture: Arc<CaptureFactory>,
    follow_devices: bool,
    capture: Arc<Mutex<Box<dyn MeetingSource>>>,
    t0: Mutex<Option<Instant>>,
    queue: (Sender<Option<usize>>, Receiver<Option<usize>>),
    next_chunk: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    done: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    monitor: Mutex<Option<std::thread::JoinHandle<()>>>,
}

pub struct MeetingOptions {
    pub meetings_dir: PathBuf,
    pub title: String,
    pub stt: Arc<dyn Stt>,
    pub summarize: Summarizer,
    pub dictionary: Arc<dyn Fn() -> Arc<Vec<Entry>> + Send + Sync>,
    pub on_status: Arc<dyn Fn(&str) + Send + Sync>,
    pub chunk_s: usize,
    /// None = the real devices (mic chosen in Settings + speaker loopback), which also follow device changes.
    pub capture: Option<CaptureFactory>,
    pub mic_device: String,
    pub event: Option<Value>,
}

impl MeetingSession {
    pub fn new(o: MeetingOptions) -> Result<Arc<MeetingSession>> {
        let title = if o.title.is_empty() { "Meeting".to_string() } else { o.title };
        let event = event_info(o.event.as_ref());
        let dir = yappr_core::storage::new_meeting_dir(&o.meetings_dir, &title)?;
        let audio_dir = dir.join("audio");
        std::fs::create_dir(&audio_dir)?;
        let tracks = [Arc::new(Track::new(&audio_dir, "mic", o.chunk_s)), Arc::new(Track::new(&audio_dir, "sys", o.chunk_s))];
        let follow_devices = o.capture.is_none();
        let mic = o.mic_device.clone();
        let factory: CaptureFactory = o.capture.unwrap_or_else(|| {
            Box::new(move |m, s| Ok(Box::new(yappr_win::capture::MeetingCapture::new(m, s, &mic)) as Box<dyn MeetingSource>))
        });
        let capture = factory(tracks[0].clone(), tracks[1].clone()).inspect_err(|_| {
            for t in &tracks {
                t.close();
            }
            let _ = std::fs::remove_dir_all(&dir); // nothing was recorded: leave no stray folder
        })?;
        let sh = Arc::new(Shared {
            dir,
            audio_dir,
            title,
            started: chrono::Local::now(),
            chunk_s: o.chunk_s,
            event,
            tracks,
            stt: o.stt,
            summarize: o.summarize,
            dictionary: o.dictionary,
            on_status: o.on_status,
            failed_chunks: Mutex::new(Vec::new()),
            notes: Mutex::new(Vec::new()),
            append_lock: Mutex::new(()),
            carry: Mutex::new([(Vec::new(), 0.0), (Vec::new(), 0.0)]),
            error: Mutex::new(None),
        });
        Ok(Arc::new(MeetingSession {
            sh,
            new_capture: Arc::new(factory),
            follow_devices,
            capture: Arc::new(Mutex::new(capture)),
            t0: Mutex::new(None),
            queue: unbounded(),
            next_chunk: Arc::new(AtomicUsize::new(0)),
            stop: Arc::new(AtomicBool::new(false)),
            done: Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new())),
            monitor: Mutex::new(None),
        }))
    }

    pub fn dir(&self) -> &Path {
        &self.sh.dir
    }

    pub fn start(self: &Arc<Self>) -> Result<()> {
        let sh = &self.sh;
        sh.stt.pin();
        yappr_core::pyfmt::write_text(&sh.dir.join("transcript.md"), &format!("# {}\n\n{}\n\n", sh.title, sh.started.format("%A, %B %d, %Y at %H:%M")))?;
        sh.write_state(json!({"finished": false}));
        *self.t0.lock() = Some(Instant::now());
        if let Err(e) = self.capture.lock().start() {
            // nothing was recorded: undo everything so no stray folder or pinned model is left
            sh.stt.unpin();
            let _ = std::fs::remove_dir_all(&sh.dir);
            return Err(e);
        }
        let me = self.clone();
        *self.monitor.lock() = Some(std::thread::Builder::new().name("meeting-monitor".into()).spawn(move || me.monitor_loop())?);
        let me = self.clone();
        std::thread::Builder::new().name("meeting-transcribe".into()).spawn(move || me.worker())?;
        Ok(())
    }

    /// Stop recording; transcription + summary finish in the background.
    pub fn stop(&self) {
        if self.stop.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(h) = self.monitor.lock().take() {
            // it enqueues chunks / may be reopening a device; let it finish, but never wait for a stuck driver
            let end = Instant::now() + Duration::from_secs(15);
            while !h.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        self.capture.lock().stop();
        let end = self.sh.tracks.iter().map(|t| t.pos()).max().unwrap_or(0);
        for t in &self.sh.tracks {
            t.pad_to(end);
            t.close();
        }
        let chunk = self.sh.chunk_s * SR;
        if end > 0 {
            let last = (end - 1) / chunk;
            while self.next_chunk.load(Ordering::SeqCst) <= last {
                let _ = self.queue.0.send(Some(self.next_chunk.fetch_add(1, Ordering::SeqCst)));
            }
        }
        let _ = self.queue.0.send(None);
    }

    /// Wait until the notes are written. None = wait forever.
    pub fn wait(&self, timeout: Option<Duration>) -> bool {
        let (m, cv) = &*self.done;
        let g = m.lock().unwrap();
        match timeout {
            None => *cv.wait_while(g, |d| !*d).unwrap(),
            Some(t) => *cv.wait_timeout_while(g, t, |d| !*d).unwrap().0,
        }
    }

    pub fn elapsed(&self) -> f64 {
        self.t0.lock().map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0)
    }

    pub fn levels(&self) -> f32 {
        self.sh.tracks.iter().map(|t| t.peak()).fold(0.0, f32::max)
    }

    fn monitor_loop(self: Arc<Self>) {
        let mut sig = yappr_win::capture::default_devices_signature().ok();
        let mut last_check = Instant::now();
        let (mut retry_at, mut failed_before) = (Instant::now(), false);
        let t0 = self.t0.lock().unwrap_or_else(Instant::now);
        loop {
            for _ in 0..5 {
                if self.stop.load(Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let target = ((t0.elapsed().as_secs_f64() - 0.5).max(0.0) * SR as f64) as usize;
            for t in &self.sh.tracks {
                t.pad_to(target); // loopback delivers nothing while the speakers are silent
            }
            let done_upto = self.sh.tracks.iter().map(|t| t.finished()).min().unwrap_or(0);
            while self.next_chunk.load(Ordering::SeqCst) < done_upto {
                let _ = self.queue.0.send(Some(self.next_chunk.fetch_add(1, Ordering::SeqCst)));
            }
            if self.follow_devices && last_check.elapsed() > Duration::from_secs(3) {
                last_check = Instant::now();
                let now_sig = yappr_win::capture::default_devices_signature().ok();
                let changed = now_sig != sig;
                let broken = !self.capture.lock().healthy() && Instant::now() >= retry_at;
                if changed || broken {
                    sig = now_sig;
                    let ok = self.restart_capture(changed || !failed_before);
                    failed_before = !ok;
                    retry_at = Instant::now() + Duration::from_secs(if ok { 0 } else { 30 });
                }
            }
        }
    }

    /// Default device changed (or a stream died): reopen on the current devices.
    fn restart_capture(&self, note: bool) -> bool {
        let when = self.elapsed();
        if self.stop.load(Ordering::SeqCst) {
            return true;
        }
        let mut cap = self.capture.lock();
        cap.stop();
        let r = (self.new_capture)(self.sh.tracks[0].clone(), self.sh.tracks[1].clone()).and_then(|mut c| {
            c.start()?;
            Ok(c)
        });
        let (msg, ok) = match r {
            Ok(c) => {
                *cap = c;
                if self.stop.load(Ordering::SeqCst) {
                    cap.stop();
                    return true;
                }
                let d = cap.devices();
                log::info!("meeting capture restarted on new devices");
                (format!("_(audio device changed: now recording {} and {})_", d.get("mic").cloned().unwrap_or_default(), d.get("sys").cloned().unwrap_or_default()), true)
            }
            Err(e) => {
                log::error!("could not reopen meeting capture: {e:#}");
                (self.sh.on_status)("device-error");
                (format!("_(audio device changed and could not be reopened: {e}; part of the call may be missing)_"), false)
            }
        };
        if note {
            self.sh.notes.lock().push((when, msg));
        }
        ok
    }

    fn worker(self: Arc<Self>) {
        let sh = self.sh.clone();
        let r = (|| -> Result<()> {
            while let Ok(Some(i)) = self.queue.1.recv() {
                if let Err(e) = sh.process_chunk(i, false) {
                    // keep going: one bad chunk must not lose the rest of the call
                    log::error!("meeting chunk {i} failed: {e:#}");
                    sh.failed_chunks.lock().push(i);
                    sh.write_state(json!({"finished": false, "chunks_done": i + 1}));
                    sh.append(vec![((i * sh.chunk_s) as f64, "Note".into(), format!("_(this part could not be transcribed: {e}; its audio is kept and Yappr retries it next time it starts)_"))]);
                }
            }
            sh.flush_carry()?;
            (sh.on_status)("summarizing");
            let terms: Vec<String> = (sh.dictionary)().iter().map(|e| e.word.clone()).collect();
            if let Err(e) = (sh.summarize)(&sh.dir, &terms) {
                log::error!("meeting summary failed: {e:#}");
                *sh.error.lock() = Some(format!("summary failed: {e}"));
            }
            let _ = std::fs::remove_dir(&sh.audio_dir); // only audio of failed chunks is left (kept for a retry)
            let err = sh.error.lock().clone();
            sh.write_state(json!({"finished": true, "error": err}));
            (sh.on_status)(if err.is_some() { "error" } else { "done" });
            Ok(())
        })();
        if let Err(e) = r {
            log::error!("meeting processing failed: {e:#}");
            *sh.error.lock() = Some(e.to_string());
            sh.write_state(json!({"finished": false, "error": e.to_string()}));
            (sh.on_status)("error");
        }
        sh.stt.unpin();
        let (m, cv) = &*self.done;
        *m.lock().unwrap() = true;
        cv.notify_all();
    }
}

impl Shared {
    fn write_state(&self, extra: Value) {
        // failed_chunks is saved on every write: recovery must never treat a failed piece as done
        let mut st = json!({
            "title": self.title, "started": self.started.format("%Y-%m-%dT%H:%M:%S").to_string(),
            "chunk_s": self.chunk_s, "failed_chunks": *self.failed_chunks.lock(),
        });
        if let (Some(o), Some(x)) = (st.as_object_mut(), extra.as_object()) {
            for (k, v) in x {
                o.insert(k.clone(), v.clone());
            }
            if !self.event.is_empty() {
                o.insert("event".into(), Value::Object(self.event.clone()));
            }
        }
        let _ = std::fs::write(self.dir.join("state.json"), yappr_core::pyfmt::dumps(&st, true));
    }

    fn transcribe_track(&self, k: usize, audio: Vec<f32>, chunk_start_s: f64, last: bool) -> Result<Vec<(f64, f64, String)>> {
        // copied, not taken: if transcribing fails, this speech stays for the next piece (its own audio is gone)
        let (carry, carry_start) = self.carry.lock()[k].clone();
        let (audio, base) = if carry.is_empty() { (audio, chunk_start_s) } else { ([carry, audio].concat(), carry_start) };
        let peak = audio.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        let mut segs = if peak > 0.003 { self.stt.transcribe_segments(&audio)? } else { Vec::new() };
        self.carry.lock()[k] = Default::default();
        let total = audio.len() as f64 / SR as f64;
        if !last && segs.last().is_some_and(|s| s.1 > total - 0.6) {
            // speech runs into the chunk boundary: carry it into the next chunk instead of cutting a word
            let cs = segs.last().unwrap().0;
            let from = ((cs * SR as f64) as usize).min(audio.len());
            self.carry.lock()[k] = (audio[from..].to_vec(), base + cs);
            segs.pop();
        }
        Ok(segs.into_iter().map(|(s, e, t)| (base + s, base + e, t)).collect())
    }

    fn process_chunk(&self, i: usize, last: bool) -> Result<()> {
        let start = (i * self.chunk_s) as f64;
        let read = |k: usize| -> Result<Vec<f32>> {
            let p = self.tracks[k].path(i);
            if p.exists() { read_chunk(&p) } else { Ok(Vec::new()) }
        };
        let (me, others) = {
            let _bg = yappr_asr::BackgroundPriority::new();
            (self.transcribe_track(0, read(0)?, start, last)?, self.transcribe_track(1, read(1)?, start, last)?)
        };
        let mut rows = merge_segments(&me, &others);
        rows.extend(self.take_notes(start + self.chunk_s as f64));
        self.append(rows);
        // record progress before deleting audio, so a crash in between can't transcribe it twice
        self.write_state(json!({"finished": false, "chunks_done": i + 1}));
        for t in &self.tracks {
            let _ = std::fs::remove_file(t.path(i)); // audio gone once transcribed
        }
        log::info!("meeting chunk {i} transcribed ({}+{} segments)", me.len(), others.len());
        Ok(())
    }

    /// Transcribe speech that was held back at the last chunk boundary.
    fn flush_carry(&self) -> Result<()> {
        let mut segs: [Vec<(f64, f64, String)>; 2] = [Vec::new(), Vec::new()];
        for (k, out) in segs.iter_mut().enumerate() {
            let (carry, start) = std::mem::take(&mut self.carry.lock()[k]);
            if !carry.is_empty() {
                *out = self.stt.transcribe_segments(&carry)?.into_iter().map(|(s, e, t)| (start + s, start + e, t)).collect();
            }
        }
        let mut rows = merge_segments(&segs[0], &segs[1]);
        rows.extend(self.take_notes(f64::INFINITY));
        self.append(rows);
        Ok(())
    }

    fn take_notes(&self, upto: f64) -> Vec<(f64, String, String)> {
        let mut notes = self.notes.lock();
        let (due, keep): (Vec<_>, Vec<_>) = notes.drain(..).partition(|n| n.0 < upto);
        *notes = keep;
        due.into_iter().map(|(t, m)| (t, "Note".to_string(), m)).collect()
    }

    fn append(&self, mut rows: Vec<(f64, String, String)>) {
        if rows.is_empty() {
            return;
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let entries = (self.dictionary)();
        let _g = self.append_lock.lock();
        let mut text = String::new();
        for (s, who, body) in rows {
            let body = if who == "Note" { body } else { yappr_core::cleanup::apply_dictionary(&body, &entries) };
            text.push_str(&format!("[{}] **{who}:** {body}\n\n", fmt_ts(s)));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(self.dir.join("transcript.md")) {
            let _ = f.write_all(yappr_core::pyfmt::to_os_newlines(&text).as_bytes());
        }
    }
}

// ------------------------------------------------------------------ recovery
fn chunk_files(audio: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(audio)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default();
                    (ext == "wav" || ext == "flac") && name.contains('_')
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Meeting folders left mid-way (app closed/crashed during a call) or with leftover audio.
pub fn unfinished_meetings(meetings_dir: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(meetings_dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    dirs.sort();
    dirs.into_iter()
        .filter(|d| yappr_core::storage::meeting_marker(d).is_some())
        .filter(|d| {
            let st: Value = std::fs::read_to_string(d.join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
            st.get("finished") == Some(&Value::Bool(false)) || !chunk_files(&d.join("audio")).is_empty()
        })
        .collect()
}

/// Finish notes for calls that were cut off: transcribe leftover audio, summarize, delete audio.
pub fn recover_unfinished(
    meetings_dir: &Path,
    stt: &dyn Stt,
    summarize: &Summarizer,
    dictionary: &dyn Fn() -> Arc<Vec<Entry>>,
    active: &dyn Fn() -> Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut done = Vec::new();
    for d in unfinished_meetings(meetings_dir) {
        if active().as_deref() == Some(d.as_path()) {
            continue;
        }
        stt.pin();
        let r = {
            let _bg = yappr_asr::BackgroundPriority::new(); // runs at logon: stay out of the way
            recover_folder(&d, stt, summarize, &dictionary())
        };
        stt.unpin();
        match r {
            Ok(()) => done.push(d),
            Err(e) => log::error!("recovering {} failed; will retry next start: {e:#}", d.display()),
        }
    }
    done
}

fn recover_folder(d: &Path, stt: &dyn Stt, summarize: &Summarizer, entries: &[Entry]) -> Result<()> {
    let mut st: Map<String, Value> = std::fs::read_to_string(d.join("state.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let chunk_s = st.get("chunk_s").and_then(Value::as_u64).unwrap_or(CHUNK_S as u64) as usize;
    let already = st.get("chunks_done").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut failed: std::collections::BTreeSet<usize> =
        st.get("failed_chunks").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_u64().map(|x| x as usize)).collect()).unwrap_or_default();
    let crashed = st.get("finished") == Some(&Value::Bool(false));
    let audio = d.join("audio");
    let files = chunk_files(&audio);
    let idx: std::collections::BTreeSet<usize> = files
        .iter()
        .filter_map(|p| p.file_stem()?.to_str()?.split('_').nth(1)?.parse().ok())
        .collect();
    log::info!("recovering meeting {} ({} audio pieces)", d.display(), idx.len());
    let piece = |name: &str, i: usize| -> Option<PathBuf> {
        ["wav", "flac"].iter().map(|ext| audio.join(format!("{name}_{i:04}.{ext}"))).find(|p| p.exists())
    };
    let remove = |i: usize| {
        for name in ["mic", "sys"] {
            for ext in ["wav", "flac"] {
                let _ = std::fs::remove_file(audio.join(format!("{name}_{i:04}.{ext}")));
            }
        }
    };
    let mut first = true;
    for i in idx {
        if crashed && i < already && !failed.contains(&i) {
            remove(i); // transcribed before the crash; only the delete was missed
            continue;
        }
        let mut tracks: Vec<Vec<(f64, f64, String)>> = Vec::new();
        for name in ["mic", "sys"] {
            let a = match piece(name, i).map(|p| read_chunk(&p)) {
                Some(Ok(a)) => a,
                Some(Err(_)) => {
                    log::warn!("unreadable audio piece {name}_{i:04}"); // cut off mid-write by the crash
                    Vec::new()
                }
                None => Vec::new(),
            };
            let base = (i * chunk_s) as f64;
            let segs = if a.is_empty() { Vec::new() } else { stt.transcribe_segments(&a)? };
            tracks.push(segs.into_iter().map(|(s, e, t)| (base + s, base + e, t)).collect());
        }
        let rows = merge_segments(&tracks[0], &tracks[1]);
        let mut text = String::new();
        if first {
            let why = if crashed { "Yappr was closed during the call" } else { "a transcription error; retried" };
            text.push_str(&format!("[{}] **Note:** _(the part below was recovered after {why})_\n\n", fmt_ts((i * chunk_s) as f64)));
            first = false;
        }
        for (s, who, body) in rows {
            text.push_str(&format!("[{}] **{who}:** {}\n\n", fmt_ts(s), yappr_core::cleanup::apply_dictionary(&body, entries)));
        }
        std::fs::OpenOptions::new().append(true).create(true).open(d.join("transcript.md"))?.write_all(yappr_core::pyfmt::to_os_newlines(&text).as_bytes())?;
        failed.remove(&i);
        st.insert("chunks_done".into(), json!(already.max(i + 1)));
        st.insert("failed_chunks".into(), json!(failed.iter().collect::<Vec<_>>()));
        std::fs::write(d.join("state.json"), yappr_core::pyfmt::dumps(&Value::Object(st.clone()), true))?;
        remove(i);
    }
    let terms: Vec<String> = entries.iter().map(|e| e.word.clone()).collect();
    if let Err(e) = summarize(d, &terms) {
        log::error!("summary during recovery failed: {e:#}");
    }
    let _ = std::fs::remove_dir(&audio);
    st.insert("finished".into(), json!(true));
    st.insert("recovered".into(), json!(true));
    std::fs::write(d.join("state.json"), yappr_core::pyfmt::dumps(&Value::Object(st), true))?;
    Ok(())
}

/// The default summarizer: yappr_core's summarize_folder with the app's current AI client.
pub fn summarizer(llm: Arc<dyn Fn() -> Option<Arc<dyn yappr_core::llm::Chat>> + Send + Sync>, summary_model: Arc<dyn Fn() -> String + Send + Sync>) -> Summarizer {
    Arc::new(move |dir: &Path, terms: &[String]| {
        summarize_folder(dir, llm().as_deref(), &summary_model(), terms).map(|_| ())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip_and_unfinished_header() {
        let d = std::env::temp_dir().join(format!("yappr-wav-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("mic_0000.wav");
        let x: Vec<f32> = (0..1600).map(|i| ((i as f32) / 50.0).sin() * 0.5).collect();
        let mut w = WavWriter::create(&p).unwrap();
        w.write(&x).unwrap();
        // a crash: the header still says 0 bytes, but the samples are on disk
        drop(w);
        let got = read_wav_chunk(&p).unwrap();
        assert_eq!(got.len(), x.len());
        assert!(got.iter().zip(&x).all(|(a, b)| (a - b).abs() < 1e-3));
        let mut w = WavWriter::create(&p).unwrap();
        w.write(&x).unwrap();
        w.close().unwrap();
        assert_eq!(read_wav_chunk(&p).unwrap().len(), x.len());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn track_splits_into_chunks_and_pads() {
        let d = std::env::temp_dir().join(format!("yappr-track-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let t = Track::new(&d, "mic", 1); // 1-second chunks
        t.write(&vec![0.1; 24_000]);
        assert_eq!(t.finished(), 1);
        t.pad_to(40_000);
        assert_eq!(t.pos(), 40_000);
        assert_eq!(t.finished(), 2);
        t.close();
        assert_eq!(t.finished(), 3);
        assert_eq!(read_wav_chunk(&t.path(0)).unwrap().len(), 16_000);
        assert_eq!(read_wav_chunk(&t.path(2)).unwrap().len(), 8_000);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn notes_that_cannot_start_leave_no_folder() {
        let tmp = Tmp::new("no-start");
        let r = MeetingSession::new(MeetingOptions {
            meetings_dir: tmp.0.clone(),
            title: "Plan".into(),
            stt: Arc::new(FakeStt::default()),
            summarize: Arc::new(|_, _| anyhow::bail!("not used")),
            dictionary: Arc::new(|| Arc::new(Vec::new())),
            on_status: Arc::new(|_| {}),
            chunk_s: 1,
            capture: Some(Box::new(|_, _| anyhow::bail!("no such device"))),
            mic_device: String::new(),
            event: None,
        });
        assert!(r.is_err());
        assert_eq!(std::fs::read_dir(&tmp.0).unwrap().count(), 0);
    }

    #[test]
    fn a_device_that_cannot_be_reopened_is_noted_once_and_said_each_time() {
        struct Gone;
        impl MeetingSource for Gone {
            fn start(&mut self) -> Result<()> {
                Ok(())
            }
            fn stop(&mut self) {}
            fn devices(&self) -> std::collections::HashMap<String, String> {
                Default::default()
            }
            fn healthy(&self) -> bool {
                false
            }
        }
        let tmp = Tmp::new("reopen");
        let (said, opened) = (Arc::new(Mutex::new(Vec::new())), AtomicUsize::new(0));
        let s2 = said.clone();
        let m = MeetingSession::new(MeetingOptions {
            meetings_dir: tmp.0.clone(),
            title: "Plan".into(),
            stt: Arc::new(FakeStt::default()),
            summarize: Arc::new(|_, _| anyhow::bail!("not used")),
            dictionary: Arc::new(|| Arc::new(Vec::new())),
            on_status: Arc::new(move |s| s2.lock().push(s.to_string())),
            chunk_s: 1,
            capture: Some(Box::new(move |_, _| if opened.fetch_add(1, Ordering::SeqCst) == 0 { Ok(Box::new(Gone)) } else { anyhow::bail!("no device") })),
            mic_device: String::new(),
            event: None,
        })
        .unwrap();
        assert!(!m.restart_capture(true)); // the first failure
        assert!(!m.restart_capture(false)); // the retry 30 s later: the monitor asks for no second note
        assert_eq!(*said.lock(), ["device-error", "device-error"]);
        let notes = m.sh.notes.lock();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].1.contains("could not be reopened: no device"), "{}", notes[0].1);
    }

    // ---------------------------------------------------------- recovery (port of tests/test_recovery.py)
    use yappr_core::storage::new_meeting_dir;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Tmp {
            let d = std::env::temp_dir().join(format!("yappr-meeting-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Hears "hello from akifer" at 1-2 s in anything louder than silence.
    #[derive(Default)]
    struct FakeStt {
        pins: Mutex<i64>,
        fail: AtomicBool,
        /// Report speech as running up to the very end of the audio.
        to_the_end: AtomicBool,
        heard: Mutex<Vec<usize>>,
    }
    impl Stt for FakeStt {
        fn pin(&self) {
            *self.pins.lock() += 1;
        }
        fn unpin(&self) {
            *self.pins.lock() -= 1;
        }
        fn transcribe_segments(&self, audio: &[f32]) -> Result<Vec<(f64, f64, String)>> {
            anyhow::ensure!(!self.fail.load(Ordering::SeqCst), "engine failed");
            self.heard.lock().push(audio.len());
            let peak = audio.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            if peak <= 0.01 {
                return Ok(Vec::new());
            }
            let total = audio.len() as f64 / SR as f64;
            Ok(if self.to_the_end.load(Ordering::SeqCst) { vec![(0.5, total, "held back".into())] } else { vec![(1.0, 2.0, "hello from akifer".into())] })
        }
    }

    fn piece(p: PathBuf, v: f32) {
        let mut w = WavWriter::create(&p).unwrap();
        w.write(&vec![v; SR]).unwrap();
        w.close().unwrap();
    }

    fn state(d: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(d.join("state.json")).unwrap()).unwrap()
    }

    fn text(d: &Path) -> String {
        yappr_core::pyfmt::read_text(&d.join("transcript.md")).unwrap()
    }

    /// A summary that only records that it was asked for.
    fn summary() -> Summarizer {
        Arc::new(|d: &Path, _: &[String]| Ok(std::fs::write(d.join("summary.md"), "# s")?))
    }

    fn recover(dir: &Path, stt: &FakeStt, words: Vec<Entry>, active: Option<PathBuf>) -> Vec<PathBuf> {
        let words = Arc::new(words);
        recover_unfinished(dir, stt, &summary(), &move || words.clone(), &move || active.clone())
    }

    fn cut_off(t: &Path, title: &str, state: &str) -> (PathBuf, PathBuf) {
        let d = new_meeting_dir(t, title).unwrap();
        std::fs::write(d.join("transcript.md"), "# t\n\nMonday\n\n[0:00:01] **Me:** first part\n\n").unwrap();
        std::fs::write(d.join("state.json"), state).unwrap();
        let audio = d.join("audio");
        std::fs::create_dir(&audio).unwrap();
        (d, audio)
    }

    #[test]
    fn interrupted_call_is_finished_and_its_audio_deleted() {
        let t = Tmp::new("rec1");
        let (d, audio) = cut_off(&t.0, "Client call", r#"{"finished": false, "chunk_s": 300}"#);
        piece(audio.join("mic_0001.wav"), 0.2);
        piece(audio.join("sys_0001.wav"), 0.0);
        std::fs::write(audio.join("sys_0002.wav"), b"truncated by a crash").unwrap(); // must not stop recovery
        let other = new_meeting_dir(&t.0, "Done call").unwrap();
        std::fs::write(other.join("state.json"), r#"{"finished": true}"#).unwrap();
        assert_eq!(unfinished_meetings(&t.0), vec![d.clone()]);

        let stt = FakeStt::default();
        let done = recover(&t.0, &stt, vec![Entry { word: "Okafor".into(), sounds_like: vec!["akifer".into()] }], None);
        assert_eq!(done, vec![d.clone()]);
        assert_eq!(*stt.pins.lock(), 0);
        let x = text(&d);
        assert!(x.contains("first part") && x.contains("recovered after Yappr was closed"), "{x}");
        assert!(x.contains("[0:05:01] **Me:** hello from Okafor"), "{x}");
        assert!(!audio.exists());
        assert_eq!(state(&d)["finished"], true);
        assert!(d.join("summary.md").exists());
        assert!(unfinished_meetings(&t.0).is_empty());
    }

    #[test]
    fn a_call_cut_off_under_the_python_app_is_finished_from_its_flac_audio() {
        let t = Tmp::new("recflac");
        let (d, audio) = cut_off(&t.0, "Before the upgrade", r#"{"finished": false, "chunk_s": 300}"#);
        let flac = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/piece_0.2.flac"); // written by soundfile
        std::fs::copy(flac, audio.join("sys_0000.flac")).unwrap();
        recover(&t.0, &FakeStt::default(), vec![], None);
        assert!(text(&d).contains("[0:00:01] **Others:** hello from akifer"), "{}", text(&d));
        assert!(!audio.exists());
    }

    #[test]
    fn a_call_cut_off_under_murmur_is_still_found() {
        let t = Tmp::new("recmurmur");
        let d = t.0.join("2026-01-01 0900 Old call");
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join(".murmur-meeting"), "2026-01-01T09:00:00").unwrap();
        std::fs::write(d.join("state.json"), r#"{"finished": false}"#).unwrap();
        assert_eq!(unfinished_meetings(&t.0), vec![d]);
    }

    #[test]
    fn active_meeting_is_not_recovered() {
        let t = Tmp::new("rec2");
        let (d, _) = cut_off(&t.0, "Live", r#"{"finished": false}"#);
        assert!(recover(&t.0, &FakeStt::default(), vec![], Some(d)).is_empty());
    }

    #[test]
    fn piece_transcribed_before_crash_is_not_duplicated() {
        let t = Tmp::new("rec3");
        let (d, audio) = cut_off(&t.0, "Crash after append", r#"{"finished": false, "chunk_s": 300, "chunks_done": 1}"#);
        piece(audio.join("mic_0000.wav"), 0.2); // already in the transcript
        piece(audio.join("mic_0001.wav"), 0.2);
        recover(&t.0, &FakeStt::default(), vec![], None);
        let x = text(&d);
        assert!(x.matches("hello from akifer").count() == 1 && x.contains("[0:05:01]") && !audio.exists(), "{x}");
    }

    #[test]
    fn one_broken_folder_does_not_block_the_others() {
        let t = Tmp::new("rec4");
        let (_, bad) = cut_off(&t.0, "A bad", r#"{"finished": false}"#);
        let (good, _) = cut_off(&t.0, "B good", r#"{"finished": false}"#);
        piece(bad.join("mic_0000.wav"), 0.2);
        let stt = FakeStt::default();
        stt.fail.store(true, Ordering::SeqCst);
        assert_eq!(recover(&t.0, &stt, vec![], None), vec![good]);
        assert_eq!(*stt.pins.lock(), 0);
        assert!(bad.join("mic_0000.wav").exists()); // kept for the next try
    }

    #[test]
    fn failed_piece_is_retried_not_deleted_after_a_crash() {
        let t = Tmp::new("rec5");
        let (d, audio) = cut_off(&t.0, "Failed then crash", r#"{"finished": false, "chunk_s": 300, "chunks_done": 2, "failed_chunks": [0]}"#);
        piece(audio.join("mic_0000.wav"), 0.2); // failed: must be transcribed
        recover(&t.0, &FakeStt::default(), vec![], None);
        assert!(text(&d).contains("[0:00:01] **Me:** hello from akifer"));
        assert!(!audio.exists());
        assert_eq!(
            std::fs::read_to_string(d.join("state.json")).unwrap(), // key order and layout as Python's json.dumps(st)
            r#"{"finished": true, "chunk_s": 300, "chunks_done": 2, "failed_chunks": [], "recovered": true}"#
        );
    }

    // ---------------------------------------------------------- speech across a piece boundary
    struct NoCapture;
    impl MeetingSource for NoCapture {
        fn start(&mut self) -> anyhow::Result<()> {
            Ok(())
        }
        fn stop(&mut self) {}
        fn healthy(&self) -> bool {
            true
        }
        fn devices(&self) -> std::collections::HashMap<String, String> {
            Default::default()
        }
    }

    #[test]
    fn speech_held_over_a_boundary_survives_a_piece_that_fails() {
        let t = Tmp::new("carry");
        let stt = Arc::new(FakeStt::default());
        let m = MeetingSession::new(MeetingOptions {
            meetings_dir: t.0.clone(),
            title: "Call".into(),
            stt: stt.clone(),
            summarize: summary(),
            dictionary: Arc::new(|| Arc::new(Vec::new())),
            on_status: Arc::new(|_| {}),
            chunk_s: 1,
            capture: Some(Box::new(|_, _| Ok(Box::new(NoCapture) as Box<dyn MeetingSource>))),
            mic_device: String::new(),
            event: None,
        })
        .unwrap();
        let sh = &m.sh;
        for i in 0..2 {
            piece(sh.tracks[0].path(i), 0.2);
        }
        stt.to_the_end.store(true, Ordering::SeqCst);
        sh.process_chunk(0, false).unwrap(); // the sentence runs into the boundary: held back, its audio deleted
        assert!(!sh.tracks[0].path(0).exists());
        assert!(!text_or_empty(m.dir()).contains("held back"));
        stt.fail.store(true, Ordering::SeqCst);
        assert!(sh.process_chunk(1, false).is_err());
        stt.fail.store(false, Ordering::SeqCst);
        yappr_core::pyfmt::write_text(&m.dir().join("transcript.md"), "").unwrap();
        sh.flush_carry().unwrap();
        assert!(text(m.dir()).contains("**Me:** held back"), "{:?}", text(m.dir()));
    }

    fn text_or_empty(d: &Path) -> String {
        yappr_core::pyfmt::read_text(&d.join("transcript.md")).unwrap_or_default()
    }
}
