use crate::{
    audio::{Meeting, MicRecorder},
    bar::{Action, Bar, Command, State},
    engine::{Fixture, Reader, Speech},
    hotkeys::Hook,
    meeting, paste,
    pipe::Server,
    startup, uia, window,
};
use anyhow::Result;
use chrono::{Local, Utc};
use serde_json::json;
use std::{
    fs,
    io::Write,
    path::Path,
    process::Child,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use yappr_core::{
    calendar_watch::{CalendarWatcher, Event},
    cleanup::Cleaner,
    config,
    google_auth::GoogleAccount,
    learn::{self, Session},
    screen, storage, Store, Vault,
};
enum Click {
    Undo(Arc<Mutex<Session>>, u64),
}
type Job = Box<dyn FnOnce() + Send>;
fn worker() -> Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    thread::spawn(move || {
        for job in rx {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
        }
    });
    tx
}
fn guarded<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("internal error")))
}
struct Recording {
    mic: MicRecorder,
    target: usize,
    terms: Option<Receiver<screen::Terms>>,
    parts: Receiver<Result<String>>,
    send: Sender<Result<String>>,
}
pub(crate) struct Work(Arc<AtomicUsize>);
impl Work {
    pub(crate) fn start(n: &Arc<AtomicUsize>) -> Self {
        n.fetch_add(1, SeqCst);
        Self(n.clone())
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}
/// Clears a flag even if the work that set it panics.
struct Clear<'a>(&'a AtomicBool);
impl Drop for Clear<'_> {
    fn drop(&mut self) {
        self.0.store(false, SeqCst);
    }
}
pub struct App {
    pub llm: Mutex<Arc<yappr_core::llm::LlmClient>>,
    pub store: Store,
    pub bar: Bar,
    pub stt: Arc<dyn Speech>,
    pub reader: Arc<dyn Reader>,
    pub google: GoogleAccount,
    pub google_error: Mutex<String>,
    pub signing: AtomicBool,
    pub calendar: Mutex<CalendarWatcher>,
    pub refresh: AtomicBool,
    pub watcher: uia::Watcher,
    pub page: Mutex<String>,
    pub finishing: Arc<AtomicUsize>,
    call: Mutex<Option<(Meeting, Instant)>>,
    switching: AtomicBool,
    active: AtomicBool,
    recording: AtomicBool,
    pending: Arc<AtomicUsize>,
    last: Mutex<String>,
    pub(crate) read_lock: Mutex<()>,
    click: Mutex<Option<Click>>,
    pub(crate) gate: Mutex<()>,
    pub(crate) closing: AtomicBool,
    updating: std::sync::OnceLock<Instant>,
    window_open: AtomicBool,
    last_key: Mutex<Instant>,
    updater: std::sync::OnceLock<crate::update::Updater>,
    stt_worker: Sender<Job>,
    finish_worker: Sender<Job>,
}
pub(crate) fn write_log(root: &Path, msg: impl AsRef<str>) {
    write_level(root, "INFO", msg.as_ref());
}
fn write_level(root: &Path, level: &str, msg: &str) {
    write_source(root, level, "runtime", msg)
}
pub(crate) fn write_source(root: &Path, level: &str, source: &str, msg: &str) {
    static LOCK: Mutex<()> = Mutex::new(());
    let _l = LOCK.lock().unwrap();
    let p = root.join("yappr.log");
    if p.metadata().is_ok_and(|m| m.len() > 1_000_000) {
        let _ = fs::rename(p.with_extension("log.1"), p.with_extension("log.2"));
        let _ = fs::rename(&p, p.with_extension("log.1"));
    }
    if config::getenv("YAPPR_DEBUG").is_some() {
        eprintln!("{level} yappr.{source}: {msg}");
    }
    if let Ok(mut f) = fs::OpenOptions::new().append(true).create(true).open(p) {
        let _ = writeln!(
            f,
            "{} {level} yappr.{source}: {}\r",
            Local::now().format("%Y-%m-%d %H:%M:%S,%3f"),
            msg
        );
    }
}
impl App {
    pub fn error(&self, msg: impl AsRef<str>) {
        write_level(&self.store.root, "ERROR", msg.as_ref())
    }
    pub fn warn(&self, msg: impl AsRef<str>) {
        write_level(&self.store.root, "WARNING", msg.as_ref())
    }
    pub fn log(&self, msg: impl AsRef<str>) {
        write_log(&self.store.root, msg)
    }
    pub(crate) fn request_page(&self, page: String) {
        if !page.is_empty() {
            *self.page.lock().unwrap() = page
        }
    }
    fn window_started(&self, page: &str, result: std::io::Result<Child>) -> Option<Child> {
        match result {
            Ok(child) => {
                self.window_open.store(true, SeqCst);
                self.log(format!("window opened ({page})"));
                Some(child)
            }
            Err(_) => {
                self.toast("Couldn't open Yappr. Try again from the tray icon", 4.);
                None
            }
        }
    }
    pub fn recording(&self) -> bool {
        self.recording.load(SeqCst)
    }
    pub fn in_call(&self) -> bool {
        self.active.load(SeqCst)
    }
    fn finishing_notice(&self) {
        self.toast("Finishing meeting notes\u{2026}", 600.)
    }
    pub fn toast(&self, msg: &str, seconds: f64) {
        if self.closing.load(SeqCst)
            && self.finishing.load(SeqCst) > 0
            && !msg.starts_with("Finishing meeting notes")
        {
            return;
        }
        if config::getenv("YAPPR_TEST_VAULT").is_some()
            && config::getenv("YAPPR_TEST_NOTICES").is_some()
            && matches!(
                msg,
                "Loading voice\u{2026}" | "Paused" | "Reading" | "Finishing meeting notes\u{2026}"
            )
        {
            self.log(format!("bar {msg} for {seconds}s"));
        }
        self.bar.send(Command::Toast(
            msg.into(),
            Duration::from_secs_f64(seconds),
            None,
        ))
    }
    pub fn check_updates(&self) {
        if let Some(updater) = self.updater.get() {
            updater.check_now()
        } else {
            self.toast("Couldn't check for updates", 4.)
        }
    }
    fn button(&self, msg: String, seconds: u64, label: &str, action: Click) {
        let mut c = self.click.lock().unwrap();
        *c = Some(action);
        self.bar.send(Command::Toast(
            msg,
            Duration::from_secs(seconds),
            Some(label.into()),
        ));
    }
    fn idle(&self) {
        if !self.recording() {
            let state = if self.pending.load(SeqCst) > 0 {
                State::Processing
            } else {
                self.call
                    .lock()
                    .unwrap()
                    .as_ref()
                    .map(|(_, t)| State::Meeting(*t))
                    .unwrap_or_default()
            };
            self.bar.send(Command::State(state))
        }
    }
    pub fn toggle(self: &Arc<Self>, event: Option<Event>) {
        drop(self.start_toggle(event));
    }
    pub(crate) fn start_toggle(
        self: &Arc<Self>,
        event: Option<Event>,
    ) -> Option<thread::JoinHandle<()>> {
        let _gate = self.gate.lock().unwrap();
        if self.closing.load(SeqCst)
            || !reserve_action(&self.switching, &self.active, event.is_some())
        {
            return None;
        }
        let app = self.clone();
        Some(thread::spawn(move || {
            let _switching = Clear(&app.switching);
            if app.in_call() {
                if event.is_none() {
                    app.end_call()
                }
            } else {
                let event = event.or_else(|| {
                    app.calendar
                        .lock()
                        .unwrap()
                        .current_event(Utc::now())
                        .cloned()
                });
                app.reader.stop();
                match meeting::start(app.clone(), event) {
                    Ok(m) => {
                        *app.call.lock().unwrap() = Some((m, Instant::now()));
                        app.active.store(true, SeqCst);
                        app.bar.send(Command::Next(None));
                        app.bar.send(Command::Recording(true));
                        app.idle();
                    }
                    Err(e) => {
                        app.error(format!("meeting start failed: {e}"));
                        app.toast("Couldn't start recording. Check your microphone.", 4.)
                    }
                }
            }
        }))
    }
    /// Quitting waits for a meeting that is starting and for text still being
    /// processed, so neither is lost.
    fn settle(&self) {
        let start = Instant::now();
        while self.switching.load(SeqCst) && start.elapsed().as_secs() < 10
            || self.pending.load(SeqCst) > 0 && start.elapsed().as_secs() < 120
        {
            thread::sleep(Duration::from_millis(50))
        }
    }
    fn end_call(&self) {
        let meeting = self.call.lock().unwrap().take();
        if let Some((mut m, _)) = meeting {
            self.active.store(false, SeqCst);
            self.bar.send(Command::Recording(false));
            self.toast("Finishing your notes…", 4.);
            if let Err(e) = m.stop() {
                self.error(format!("meeting stop failed: {e}"))
            }
            self.idle();
        }
    }
    fn prepare_context<T>(&self, read: impl FnOnce() -> T) -> Option<T> {
        self.watcher.cancel();
        self.store.settings().screen_context.then(read)
    }
    fn start_dictation(self: &Arc<Self>, target: usize, reset: impl FnOnce()) -> Option<Recording> {
        match self.begin(target) {
            Ok(r) => Some(r),
            Err(e) => {
                self.error(format!("mic start failed: {e}"));
                self.recording.store(false, SeqCst);
                reset();
                self.toast("Microphone unavailable", 2.);
                None
            }
        }
    }
    fn paste_last(self: &Arc<Self>, target: Option<usize>) {
        let t = self.last.lock().unwrap().clone();
        if t.is_empty() {
            self.toast("Nothing to paste yet", 2.)
        } else {
            let a = self.clone();
            let work = Work::start(&a.pending);
            thread::spawn(move || {
                paste::paste_text(&t, target);
                drop(work);
                a.idle();
            });
        }
    }
    fn begin(self: &Arc<Self>, target: usize) -> Result<Recording> {
        self.recording.store(true, SeqCst);
        let s = self.store.settings();
        let terms =
            self.prepare_context(|| uia::screen_read(target, |t| screen::extract_terms(&t)));
        self.reader.interrupt();
        self.stt.preload_async();
        if config::getenv("YAPPR_WINDOW_TEST_DIR").is_some() {
            self.log(format!(
                "speech preload requested, screen read started={}",
                terms.is_some()
            ));
        }
        let (send, parts) = mpsc::channel();
        let tx = send.clone();
        let level = self.clone();
        let a = self.clone();
        let mic = MicRecorder::start(
            s.mic_device,
            move |v| level.bar.level(v),
            move |audio| a.submit(audio, tx.clone()),
        )?;
        self.bar.send(Command::State(State::Listening));
        Ok(Recording {
            mic,
            target,
            terms,
            parts,
            send,
        })
    }
    fn submit(&self, audio: Vec<f32>, tx: Sender<Result<String>>) {
        let stt = self.stt.clone();
        if config::getenv("YAPPR_TEST_VAULT").is_some()
            && config::getenv("YAPPR_TEST_NOTICES").is_some()
        {
            self.log(format!("STT submitted {} samples", audio.len()));
        }
        let _ = self.stt_worker.send(Box::new(move || {
            // A lost piece must fail the dictation, not shorten it silently.
            let _ = tx.send(guarded(|| stt.transcribe(&audio)));
        }));
    }
    fn stop(self: &Arc<Self>, mut rec: Recording, cancel: bool) -> Result<()> {
        let tail = rec.mic.stop();
        let duration = rec.mic.duration();
        let failed = tail.is_err();
        let tail = tail.unwrap_or_else(|e| {
            self.error(format!("microphone stopped: {e}"));
            rec.mic.tail()
        });
        let _gate = self.gate.lock().unwrap();
        self.recording.store(false, SeqCst);
        if cancel {
            self.idle();
            return Ok(());
        }
        let now = Instant::now();
        if duration <= 15. {
            (rec.send, rec.parts) = mpsc::channel();
            self.submit(rec.mic.full_audio(), rec.send)
        } else {
            self.submit(tail, rec.send)
        }
        let work = Work::start(&self.pending);
        self.idle();
        let app = self.clone();
        self.finish_worker
            .send(Box::new(move || {
                if let Err(e) = guarded(|| {
                    app.finish(
                        rec.parts,
                        rec.target,
                        rec.terms,
                        now,
                        duration,
                        (paste::paste_text, |text, target| app.watch(text, target)),
                    )
                }) {
                    app.error(format!(
                        "dictation failed: {}",
                        yappr_core::llm::diagnostic(&e)
                    ));
                    app.toast("Something went wrong. Please try again", 3.);
                }
                if failed {
                    app.toast("The microphone stopped during dictation", 4.);
                }
                drop(work);
                app.idle();
            }))
            .map_err(|_| anyhow::anyhow!("finish worker stopped"))
    }
    fn finish(
        self: &Arc<Self>,
        parts: Receiver<Result<String>>,
        target: usize,
        terms: Option<Receiver<screen::Terms>>,
        start: Instant,
        duration: f64,
        (paste, watch): (
            impl FnOnce(&str, Option<usize>) -> bool,
            impl FnOnce(String, usize),
        ),
    ) -> Result<()> {
        let raw = parts
            .into_iter()
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let raw = raw.trim();
        let stt = start.elapsed().as_secs_f64();
        let s = self.store.settings();
        let terms = terms.and_then(|r| match r.recv_timeout(Duration::from_millis(250)) {
            Ok(terms) => Some(terms),
            Err(_) => {
                self.warn("screen spellings unavailable");
                None
            }
        });
        let llm = self.llm.lock().unwrap().clone();
        let (text, how) = Cleaner {
            settings: &s,
            entries: &self.store.dictionary(),
            llm: Some(&*llm),
        }
        .clean_logged(raw, terms.as_ref(), |msg| {
            write_source(&self.store.root, "WARNING", "cleanup", msg)
        });
        if text.is_empty() {
            self.toast("Didn't catch that", 2.);
            return Ok(());
        }
        let ready = start.elapsed().as_secs_f64();
        self.last.lock().unwrap().clone_from(&text);
        let ok = paste(&text, Some(target));
        storage::append_history(
            &self.store.root,
            json!({"raw":raw,"text":text,"method":how,"audio_s":(duration*10.).round()/10.,"stt_s":(stt*100.).round()/100.,"ready_s":(ready*100.).round()/100.,"pasted":ok}),
        )?;
        self.log(format!(
            "dictation {duration:.1}s audio -> ready in {ready:.2}s (stt {stt:.2}s, {how})"
        ));
        if ok {
            let n = text.split_whitespace().count();
            self.toast(
                &format!("✓ Pasted {n} word{}", if n == 1 { "" } else { "s" }),
                1.6,
            );
            if s.learn_from_edits && !self.recording() {
                watch(text, target)
            }
        } else {
            self.toast("Click where you want the text, then press Alt+Shift+Z", 5.)
        }
        Ok(())
    }
    fn watch(self: &Arc<Self>, pasted: String, target: usize) {
        self.watcher.watch(target, self.observer(pasted))
    }
    fn observer(self: &Arc<Self>, mut pasted: String) -> impl FnMut(&str) -> bool + Send + 'static {
        let app = self.clone();
        let mut before = String::new();
        let session = Arc::new(Mutex::new(Session::default()));
        move |after: &str| {
            if !app.store.settings().learn_from_edits {
                return false;
            }
            if before.is_empty() {
                before = after.into();
                let found = learn::locate(&learn::tokens(&pasted), &learn::tokens(after)).is_some();
                if !found {
                    app.log("can't see the pasted text in this app");
                }
                return found;
            }
            let Ok(notices) =
                session
                    .lock()
                    .unwrap()
                    .learn(&app.store, &mut pasted, &mut before, after)
            else {
                return false;
            };
            for (id, msg) in notices {
                app.log("learned a spelling from an edit");
                if app.store.settings().show_bar {
                    app.button(msg, 6, "Undo", Click::Undo(session.clone(), id))
                } else {
                    app.log("notification: spelling added to dictionary");
                    app.bar.send(Command::Balloon(
                        msg,
                        "To take it back, remove it in My words.".into(),
                    ))
                }
            }
            true
        }
    }
    fn read(&self, start: Instant, copy: impl FnOnce() -> Option<String>, mask: impl Fn()) {
        if self.closing.load(SeqCst) {
            return mask();
        }

        let Ok(_guard) = self.read_lock.try_lock() else {
            return mask();
        };
        if self.closing.load(SeqCst) {
            return mask();
        }
        if self.reader.active() {
            mask();
            self.reader.stop();
            return;
        }
        if self.recording() || self.in_call() {
            mask();
            self.toast(
                if self.recording() {
                    "Not while recording"
                } else {
                    "Not during meeting notes"
                },
                2.,
            );
            return;
        }
        let raw = copy().unwrap_or_else(|| {
            mask();
            String::new()
        });
        let copied = start.elapsed().as_secs_f64();
        let text = self.reader.clean(&raw);
        if text.is_empty() {
            self.toast("Highlight some text first", 2.);
            return;
        }
        if !self.reader.loaded() {
            self.toast("Loading voice…", 2.)
        }
        if self.recording() || self.in_call() || self.closing.load(SeqCst) {
            return;
        }
        self.playback_result(
            self.reader
                .speak(&text, &self.store.settings().read_voice, start),
            self.reader.error_reported(),
        );
        self.log(format!(
            "read: {} chars selected, copy {copied:.3}s",
            raw.chars().count()
        ));
    }
    fn playback_result(&self, result: Result<()>, reported: bool) {
        if result.is_err() && !reported {
            self.toast("Couldn't read that", 2.)
        }
    }
    fn accept_key(&self, key: &str, recording: bool) -> bool {
        if self.closing.load(SeqCst) {
            return false;
        }
        *self.last_key.lock().unwrap() = Instant::now();
        key != "start" || !recording
    }
    fn calendar_loop(self: Arc<Self>) {
        let mut cal = CalendarWatcher::default();
        loop {
            let s = self.store.settings();
            if self.refresh.swap(false, SeqCst) {
                cal.refresh_now()
            }
            let now = Utc::now();
            let due = cal.tick(
                now,
                Some(&self.google),
                &s.calendar_ics_url,
                s.calendar_prompt_min_before,
            );
            {
                let skipped = cal.take_skipped();
                if skipped > 0 {
                    write_source(
                        &self.store.root,
                        "WARNING",
                        "calendar",
                        &format!("skipped {skipped} unreadable calendar event(s)"),
                    );
                }
                if let Some(kind) = cal.take_failure() {
                    write_source(
                        &self.store.root,
                        "WARNING",
                        "calendar",
                        &format!("calendar fetch failed: {kind}"),
                    );
                }
                let mut view = self.calendar.lock().unwrap();
                view.events.clone_from(&cal.events);
                view.last_error.clone_from(&cal.last_error)
            }
            self.bar.send(Command::Next(if self.in_call() {
                None
            } else {
                cal.next_event(now)
                    .map(|e| (e.title.clone(), e.start.into()))
            }));
            for e in due {
                if !self.in_call() {
                    let app = self.clone();
                    thread::spawn(move || {
                        if crate::bar::meeting_prompt(&e.title, || {
                            app.in_call() || app.closing.load(SeqCst)
                        }) {
                            app.toggle(Some(e));
                        }
                    });
                }
            }
            for _ in 0..yappr_core::calendar_watch::CHECK_SECONDS {
                thread::sleep(Duration::from_secs(1));
                if self.refresh.load(SeqCst) {
                    break;
                }
            }
        }
    }
}
impl crate::update::App for Arc<App> {
    fn busy(&self) -> bool {
        self.recording()
            || self.pending.load(SeqCst) > 0
            || self.switching.load(SeqCst)
            || self.in_call()
            || self.finishing.load(SeqCst) > 0
            || self.read_lock.try_lock().is_err()
            || self.reader.active()
    }
    fn idle_for(&self) -> Duration {
        self.last_key.lock().unwrap().elapsed()
    }
    fn window_open(&self) -> bool {
        self.window_open.load(SeqCst)
    }
    fn auto_update(&self) -> bool {
        self.store.settings().auto_update
    }
    fn notify(&self, title: &str, text: &str) {
        self.log(format!("notification: {title}"));
        if config::getenv("YAPPR_TEST_VAULT").is_some()
            && config::getenv("YAPPR_TEST_NOTICES").is_some()
        {
            if let Ok(mut f) = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.store.root.join("notices.jsonl"))
            {
                let _ = writeln!(f, "{}", serde_json::json!([title, text]));
            }
        }
        self.bar.send(Command::Balloon(title.into(), text.into()))
    }
    fn log_update(&self, msg: &str) {
        write_source(&self.store.root, "INFO", "updater", msg)
    }
    fn begin_update(&self) -> bool {
        self.reserve_update(true)
    }
    fn reserve_update(&self, manual: bool) -> bool {
        let _guard = self.gate.lock().unwrap();
        if !manual
            && (self.window_open()
                || !self.auto_update()
                || self.idle_for() < crate::update::idle_threshold())
        {
            return false;
        }
        let Ok(_read) = self.read_lock.try_lock() else {
            return false;
        };
        if self.recording()
            || self.pending.load(SeqCst) > 0
            || self.switching.load(SeqCst)
            || self.in_call()
            || self.finishing.load(SeqCst) > 0
            || self.reader.active()
        {
            return false;
        }
        !self.closing.swap(true, SeqCst)
    }
    fn cancel_update(&self) {
        self.closing.store(false, SeqCst)
    }
    fn finish_for_update(&self) {
        self.log("Updating Yappr");
        self.toast("Updating Yappr\u{2026}", 2.);
        self.bar.send(Command::RemoveTray);
        self.updating.get_or_init(Instant::now);
    }
    fn mutex_name(&self) -> String {
        startup::instance_name()
    }
}
enum Input {
    Key(&'static str, usize),
    Bar(Action),
    Open(String),
}
fn reserve_action(switching: &AtomicBool, active: &AtomicBool, calendar: bool) -> bool {
    if switching.swap(true, SeqCst) {
        return false;
    }
    if calendar && active.load(SeqCst) {
        switching.store(false, SeqCst);
        return false;
    }
    true
}
#[test]
fn double_click_and_calendar_start() {
    let busy = AtomicBool::new(false);
    let active = AtomicBool::new(false);
    assert!(reserve_action(&busy, &active, false));
    assert!(!reserve_action(&busy, &active, false));
    active.store(true, SeqCst);
    busy.store(false, SeqCst);
    assert!(!reserve_action(&busy, &active, true));
    assert!(reserve_action(&busy, &active, false));
}
fn purge_interval(accelerated: bool) -> Duration {
    Duration::from_secs(if accelerated { 2 } else { 6 * 3600 })
}

#[test]
fn housekeeping_interval() {
    assert_eq!(purge_interval(false).as_secs(), 21600);
    assert_eq!(purge_interval(true).as_secs(), 2);
}

#[test]
fn fixes1_vault() {
    assert_eq!(
        profile_vault(true, None, false).unwrap().0,
        Vault::default().0
    );
    assert!(profile_vault(true, None, true).is_err());
    for reserved in ["yappr", "MURMUR", " "] {
        assert!(profile_vault(true, Some(reserved.into()), true).is_err());
    }
    assert_eq!(
        profile_vault(true, Some("Fixture-only".into()), true)
            .unwrap()
            .0,
        "Fixture-only"
    );
}
fn profile_vault(custom: bool, service: Option<String>, hooks: bool) -> Result<Vault> {
    if let Some(name) = service {
        anyhow::ensure!(
            custom
                && !name.trim().is_empty()
                && !["Yappr", "Murmur"]
                    .iter()
                    .any(|s| name.trim().eq_ignore_ascii_case(s)),
            "YAPPR_TEST_VAULT needs a scratch service and YAPPR_DATA_DIR"
        );
        return Ok(Vault(name));
    }
    anyhow::ensure!(
        !custom || !hooks,
        "Set YAPPR_TEST_VAULT to a scratch credential service before running test hooks"
    );
    Ok(Vault::default())
}
pub fn run() -> Result<()> {
    let root = config::data_dir()?;
    let custom = config::getenv("YAPPR_DATA_DIR").is_some();
    let service = yappr_core::config::getenv("YAPPR_TEST_VAULT");
    let isolated = service.is_some();
    let hooks = std::env::vars_os().any(|(k, _)| {
        let key = k.to_string_lossy().to_ascii_uppercase();
        [
            "YAPPR_TEST_",
            "YAPPR_FAKE_",
            "MURMUR_TEST_",
            "MURMUR_FAKE_",
            "YAPPR_WINDOW_TEST_DIR",
            "MURMUR_WINDOW_TEST_DIR",
        ]
        .iter()
        .any(|prefix| key.starts_with(prefix))
    });
    let vault =
        profile_vault(custom, service, hooks).inspect_err(|e| write_log(&root, e.to_string()))?;
    // Custom profiles skip legacy migration, just as in Python.
    let fixture = isolated
        && config::getenv("YAPPR_WINDOW_TEST_DIR").is_some()
        && config::getenv("YAPPR_TEST_MIGRATION").as_deref() == Some("1");
    if !custom || fixture {
        let (old, notes, legacy) = if fixture {
            (
                root.join("legacy-fixture"),
                root.join("legacy-notes"),
                Vault(format!("{}-legacy", vault.0)),
            )
        } else {
            (
                config::legacy_data_dir(),
                config::legacy_meetings_dir(),
                Vault("Murmur".into()),
            )
        };
        let migrated = config::migrate_from_murmur(&root, &old, &notes, &vault, &legacy)
            .unwrap_or_else(|e| vec![format!("migration failed: {e}")]);
        if !migrated.is_empty() {
            write_log(
                &root,
                format!("carried over from Murmur: {}", migrated.join("; ")),
            )
        }
    }
    let store = Store::with_vault(&root, vault.clone())?;
    let Some(_instance) = startup::Instance::acquire()? else {
        write_log(&root, "already running");
        return Ok(());
    };
    if !custom {
        match startup::migrate() {
            Ok(true) => write_log(&root, "start-with-Windows entry moved from Murmur to Yappr"),
            Err(e) => write_log(
                &root,
                format!("could not move the start-with-Windows entry: {e}"),
            ),
            _ => {}
        }
    } else if isolated && store.settings().meetings_dir == config::default_meetings_dir() {
        store
            .update_settings(|s| s.meetings_dir = root.join("Meetings").to_string_lossy().into())?
    }
    if let Some(text) = config::getenv("YAPPR_FAKE_STT").filter(|t| isolated && !t.is_empty()) {
        let f = Arc::new(Fixture(text, AtomicBool::new(false)));
        return run_with(store, f.clone(), f);
    }
    let s = store.settings();
    let speech = yappr_stt::Transcriber::new(
        s.stt_model,
        s.stt_quantization,
        s.stt_threads.max(1) as usize,
        s.stt_idle_unload_min,
    );
    let log = store.root.clone();
    speech.on_lifecycle(move |line| write_log(&log, line));
    let reader = crate::engine::Playback::new(store.root.clone(), s.read_speed)?;
    run_with(store, Arc::new(speech), Arc::new(reader))
}
pub(crate) fn make_app(
    store: Store,
    stt: Arc<dyn Speech>,
    reader: Arc<dyn Reader>,
    bar: Bar,
) -> Arc<App> {
    let last = storage::read_history(&store.root, 1)
        .first()
        .and_then(|v| v["text"].as_str())
        .unwrap_or("")
        .to_owned();
    let google = GoogleAccount::new(store.root.clone(), store.vault.clone())
        .with_warning(|root, msg| write_source(root, "WARNING", "google", msg));
    let app = Arc::new(App {
        llm: Mutex::new(Arc::new(meeting::client(&store))),
        store,
        google,
        bar,
        stt,
        reader,
        last: Mutex::new(last),
        stt_worker: worker(),
        finish_worker: worker(),
        google_error: Default::default(),
        signing: Default::default(),
        calendar: Default::default(),
        refresh: Default::default(),
        watcher: Default::default(),
        page: Default::default(),
        finishing: Default::default(),
        call: Default::default(),
        switching: Default::default(),
        active: Default::default(),
        recording: Default::default(),
        pending: Default::default(),
        read_lock: Default::default(),
        click: Default::default(),
        gate: Default::default(),
        updating: Default::default(),
        window_open: Default::default(),
        last_key: Mutex::new(Instant::now()),
        updater: Default::default(),
        closing: Default::default(),
    });
    app.reader.attach(Arc::downgrade(&app));
    app
}
pub fn run_with(store: Store, stt: Arc<dyn Speech>, reader: Arc<dyn Reader>) -> Result<()> {
    let s = store.settings();
    let pos = match s.bar_position.as_slice() {
        [x, y] => Some((*x, *y)),
        _ => None,
    };
    let (bar, actions) = Bar::start(pos, s.show_bar)?;
    let app = make_app(store, stt, reader, bar);
    // Snapshot before exposing start controls. Recovery must never race a live session.
    let recovery = Work::start(&app.finishing);
    let dirs = storage::unfinished_meetings(Path::new(&s.meetings_dir));
    let a = app.clone();
    let server = Server::start(move |m, v| a.dispatch(m, v).map_err(|e| e.to_string()))?;
    let (tx, rx) = mpsc::channel();
    let keys = tx.clone();
    let hook = Arc::new(Hook::start(move |k| {
        let _ = keys.send(Input::Key(k, paste::foreground()));
    })?);
    let events = tx.clone();
    thread::spawn(move || {
        for action in actions {
            let _ = events.send(Input::Bar(action));
        }
    });
    let a = app.clone();
    thread::spawn(move || a.calendar_loop());
    let a = app.clone();
    thread::spawn(move || {
        meeting::recover(&a, dirs);
        drop(recovery);
        loop {
            let s = a.store.settings();
            match storage::purge(
                &a.store.root,
                Path::new(&s.meetings_dir),
                s.retention_days,
                None,
            ) {
                Ok(counts) if counts["meetings"] != 0 || counts["history"] != 0 => {
                    a.log(format!("retention purge: {counts}"))
                }
                Err(error) => a.error(format!("retention purge failed: {error}")),
                _ => {}
            }
            thread::sleep(purge_interval(
                config::getenv("YAPPR_TEST_VAULT").is_some()
                    && config::getenv("YAPPR_TEST_PURGE").as_deref() == Some("1"),
            ))
        }
    });
    let a = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(3));
        a.reader.preload_async()
    });
    let initial = if app.store.onboarded() {
        config::getenv("YAPPR_TEST_OPEN_WINDOW")
    } else {
        Some("welcome".into())
    };
    if let Some(p) = initial {
        let tx = tx.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(600));
            let _ = tx.send(Input::Open(p));
        });
    }
    app.log("Yappr started");
    if yappr_core::config::getenv("YAPPR_UPDATE_URL").is_some()
        || yappr_core::config::getenv("YAPPR_UPDATE_RELEASES_URL").is_some()
    {
        app.warn("update URL override configured")
    }
    if let Err(e) = crate::update::mark_healthy() {
        app.error(format!("update health marker failed: {e}"))
    }
    match crate::update::Updater::start(app.clone(), &app.store.root) {
        Ok(updater) => {
            let _ = app.updater.set(updater);
        }
        Err(e) => app.error(format!("updater unavailable: {e}")),
    }
    let mut child: Option<Child> = None;
    let mut rec = None;
    let saved = |result: std::io::Result<()>| {
        if let Err(e) = result {
            app.error(format!("save failed: {}", e.kind()));
            app.toast("Couldn't save that change", 3.);
            false
        } else {
            true
        }
    };
    let mut reading = false;
    let result = (|| -> Result<()> {
        loop {
            if app.updating.get().is_some() {
                break;
            }
            if child
                .as_mut()
                .is_some_and(|c| matches!(c.try_wait(), Ok(Some(_))))
            {
                child = None;
                app.window_open.store(false, SeqCst);
            }
            if reading != app.reader.active() {
                reading = !reading;
                if config::getenv("YAPPR_TEST_VAULT").is_some()
                    && config::getenv("YAPPR_TEST_NOTICES").is_some()
                {
                    app.log(format!("reader active={reading}"));
                }
                app.bar.send(Command::Reading(reading))
            }
            let Ok(input) = rx.recv_timeout(Duration::from_millis(500)) else {
                continue;
            };
            if app.closing.load(SeqCst) {
                continue;
            }
            match input {
                Input::Open(page) => {
                    let _gate = app.gate.lock().unwrap();
                    if app.closing.load(SeqCst) {
                        continue;
                    }
                    if let Some(c) = child
                        .as_mut()
                        .and_then(|c| matches!(c.try_wait(), Ok(None)).then_some(c))
                    {
                        app.request_page(page);
                        window::focus_process(c.id());
                    } else {
                        app.page.lock().unwrap().clear();
                        let page = if page.is_empty() { "today" } else { &page };
                        child = app.window_started(page, server.spawn_window(page));
                    }
                }
                Input::Bar(action) => match action {
                    Action::Quit => break,
                    Action::Settings | Action::Notes | Action::Open => tx.send(Input::Open(
                        match action {
                            Action::Settings => "settings",
                            Action::Notes => "notes",
                            _ => "",
                        }
                        .into(),
                    ))?,
                    Action::Meeting => app.toggle(None),
                    Action::PasteLast(target) => tx.send(Input::Key("tray_paste_last", target))?,
                    Action::StopDictation => {
                        hook.reset();
                        tx.send(Input::Key("stop", 0))?
                    }
                    Action::Visible(v) => {
                        if !saved(app.store.update_settings(|s| s.show_bar = v)) {
                            continue;
                        }
                        app.bar.send(Command::Visible(v))
                    }
                    Action::Moved(pos) => {
                        saved(app.store.update_settings(|s| {
                            s.bar_position = pos.map(|(x, y)| vec![x, y]).unwrap_or_default()
                        }));
                    }
                    Action::StopReading => app.reader.stop(),
                    Action::Update => app.check_updates(),
                    Action::Toast => {
                        let c = app.click.lock().unwrap().take();
                        match c {
                            Some(Click::Undo(session, id)) => {
                                saved(session.lock().unwrap().undo(id, &app.store));
                            }
                            None => {}
                        }
                    }
                },
                Input::Key(k, target) => {
                    let _gate = app.gate.lock().unwrap();
                    if !app.accept_key(k, rec.is_some()) {
                        continue;
                    }
                    app.log(format!(
                        "hotkey {k} (recording={}, pending={})",
                        if rec.is_some() { "True" } else { "False" },
                        app.pending.load(SeqCst)
                    ));
                    match k {
                        "start" => rec = app.start_dictation(target, || hook.reset()),
                        "handsfree" if rec.is_some() => {
                            app.bar.send(Command::State(State::Handsfree))
                        }
                        "stop" | "cancel" => {
                            drop(_gate);
                            if let Some(r) = rec.take() {
                                if let Err(e) = app.stop(r, k == "cancel") {
                                    app.error(format!("mic stop failed: {e}"))
                                }
                            }
                        }
                        "paste_last" => app.paste_last(None),
                        "tray_paste_last" => app.paste_last(Some(target)),
                        "read" => {
                            let a = app.clone();
                            let h = hook.clone();
                            let start = Instant::now();
                            thread::spawn(move || {
                                a.read(
                                    start,
                                    || paste::copy_selection(Some(&h)),
                                    || {
                                        paste::send_keys(&[(232, false), (232, true)]);
                                    },
                                )
                            });
                        }
                        "read_pause" if app.reader.active() => app.toast(
                            if app.reader.toggle_pause() {
                                "Paused"
                            } else {
                                "Reading"
                            },
                            1.2,
                        ),
                        "read_faster" | "read_slower" => {
                            let speed = ((app.store.settings().read_speed * 10.
                                + if k == "read_faster" { 1. } else { -1. })
                            .round()
                                / 10.)
                                .clamp(0.8, 2.);
                            if !saved(app.store.update_settings(|s| s.read_speed = speed)) {
                                continue;
                            }
                            app.reader.set_speed(speed);
                            app.toast(&format!("Speed {speed:.1}×"), 1.2)
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    })();
    {
        let _gate = app.gate.lock().unwrap();
        app.closing.store(true, SeqCst);
    }
    drop(hook);
    app.reader.stop();
    if let Some(mut c) = child {
        let _ = c.kill();
        let _ = c.wait();
    }
    if let Some(start) = app.updating.get() {
        thread::sleep(Duration::from_millis(1500).saturating_sub(start.elapsed()))
    }
    let stop = Instant::now();
    app.settle();
    app.end_call();
    if app.finishing.load(SeqCst) > 0 {
        app.finishing_notice()
    }
    while app.finishing.load(SeqCst) > 0 && stop.elapsed().as_secs() < 600 {
        thread::sleep(Duration::from_millis(100))
    }
    app.bar.send(Command::Close);
    result
}

#[cfg(test)]
mod integration {
    use super::*;
    fn setup() -> (tempfile::TempDir, Arc<App>, Receiver<Command>) {
        let d = tempfile::tempdir().unwrap();
        let store = Store::with_vault(
            d.path(),
            Vault(format!("AppTest-{}", rand::random::<u64>())),
        )
        .unwrap();
        store
            .update_settings(|s| s.use_llm_cleanup = false)
            .unwrap();
        let (bar, rx) = Bar::detached();
        let f = Arc::new(Fixture("test".into(), Default::default()));
        (d, make_app(store, f.clone(), f, bar), rx)
    }
    #[test]
    fn capture_failures_and_recovery() -> Result<()> {
        // The fixture environment belongs only to the child. No real microphone,
        // hotkey, clipboard, credential or model is used by either process.
        let (d, mut app, rx) = setup();
        if std::env::var_os("YAPPR_CAPTURE_CHILD").is_none() {
            let status = std::process::Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "runtime::integration::capture_failures_and_recovery",
                ])
                .env("YAPPR_CAPTURE_CHILD", "1")
                .env("YAPPR_TEST_VAULT", &app.store.vault.0)
                .env("YAPPR_RUN_FILE", d.path().join("run"))
                .env("YAPPR_DATA_DIR", d.path())
                .env("YAPPR_FAKE_MIC", d.path().join("mic.wav"))
                .env("YAPPR_FAKE_MEETING", d.path())
                .status()?;
            assert!(status.success(), "child process: {status}");
            return Ok(());
        }
        for on in [true, false] {
            assert_eq!(
                app.dispatch("set_start_with_windows", vec![json!(on)])?,
                json!(on)
            );
            assert_eq!(startup::enabled(), on);
        }
        let toast = |expected: &str, seconds| {
            let end = Instant::now() + Duration::from_secs(5);
            loop {
                if let Command::Toast(m, duration, _) = rx
                    .recv_timeout(end.saturating_duration_since(Instant::now()))
                    .unwrap()
                {
                    assert_eq!(m, expected);
                    assert_eq!(duration, Duration::from_secs(seconds));
                    break;
                }
            }
        };
        assert!(app
            .window_started("today", Err(std::io::ErrorKind::NotFound.into()))
            .is_none());
        toast("Couldn't open Yappr. Try again from the tray icon", 4);
        assert!(!app.window_open.load(SeqCst));
        app.paste_last(None);
        toast("Nothing to paste yet", 2);
        let mut reset = false;
        assert!(app.start_dictation(0, || reset = true).is_none());
        assert!(reset && !app.recording());
        toast("Microphone unavailable", 2);
        let calls = d.path().join("calls");
        app.store
            .update_settings(|s| s.meetings_dir = calls.to_string_lossy().into())?;
        app.start_toggle(None).unwrap().join().unwrap();
        toast("Couldn't start recording. Check your microphone.", 4);
        assert!(!app.in_call() && !app.switching.load(SeqCst));
        assert_eq!(fs::read_dir(&calls)?.count(), 0);
        let path = yappr_core::config::getenv("YAPPR_FAKE_MIC").unwrap();
        let mut wav = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 16000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for _ in 0..16000 {
            wav.write_sample(16384_i16)?;
        }
        wav.finalize()?;
        Arc::get_mut(&mut app).unwrap().stt = Arc::new(Fixture::default());
        let mut rec = app.start_dictation(0, || panic!()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while rec.mic.duration() == 0. && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(app.recording());
        assert_eq!(rec.mic.full_audio()[..1600], [0.5; 1600]);
        assert_eq!(app.bar.meter(), 0.5);
        assert_eq!(rec.mic.full_audio().len() % 1600, 0);
        app.stop(rec, false)?;
        assert_eq!(app.bar.meter(), 0.);
        toast("Something went wrong. Please try again", 3);
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(2))?,
            Command::State(State::Idle)
        ));
        assert!(!app.recording() && app.pending.load(SeqCst) == 0);
        rec = app.start_dictation(0, || panic!()).unwrap();
        app.stop(rec, true)?;
        assert!(!app.recording());
        fs::copy(&path, Path::new(&path).with_file_name("sys.wav"))?;
        assert_eq!(app.dispatch("toggle_meeting", vec![])?, json!(true));
        assert!(app.in_call());
        let meeting = State::Meeting(app.call.lock().unwrap().as_ref().unwrap().1);
        for (pending, expected) in [(1, State::Processing), (0, meeting)] {
            app.pending.store(pending, SeqCst);
            let recording = app.start_dictation(0, || panic!()).unwrap();
            while rx.try_recv().is_ok() {}
            app.stop(recording, true)?;
            assert!(
                matches!(rx.recv_timeout(Duration::from_secs(2))?, Command::State(s) if s==expected)
            );
        }
        let folder = fs::read_dir(&calls)?.next().unwrap()?.path();
        let audio = folder.join("audio/mic_0000.flac");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !audio.is_file() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(audio.is_file());
        app.end_call();
        toast("Finishing your notes\u{2026}", 4);
        toast("Writing your meeting notes\u{2026}", 6);
        toast("\u{2713} Meeting notes ready. Open Yappr to read them", 4);
        let state: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("state.json"))?)?;
        assert_eq!(state["failed_chunks"], json!([0]));
        assert!(audio.is_file());
        assert!(fs::read_to_string(folder.join("transcript.md"))?
            .contains("its audio is kept and Yappr retries it next time it starts"));
        let healthy = Fixture("restored".into(), Default::default());
        meeting::Notes::new(folder.clone(), &app.store, &healthy).recover()?;
        assert!(!audio.exists());
        assert!(fs::read_to_string(folder.join("transcript.md"))?.contains("restored"));
        let broken = d.path().join("broken");
        let blocked = broken.join("mic_0000.flac");
        fs::create_dir_all(&blocked)?;
        let (tx, rx) = mpsc::channel();
        let mut capture = Meeting::start(broken.clone(), String::new(), 1, move |event| {
            if matches!(event, crate::audio::MeetingEvent::WriteError) {
                let _ = tx.send(());
            }
        })?;
        rx.recv_timeout(Duration::from_secs(3))?;
        fs::remove_dir(&blocked)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        while !blocked.is_file() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(25));
        }
        capture
            .stop()
            .expect("F8 capture must survive a temporary write failure");
        assert!(blocked.is_file());
        fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn key_activity() {
        use crate::update::App as _;
        let (_d, app, _) = setup();
        for key in [
            "start",
            "handsfree",
            "stop",
            "cancel",
            "paste_last",
            "read",
            "read_pause",
            "read_slower",
            "read_faster",
        ] {
            *app.last_key.lock().unwrap() = Instant::now() - Duration::from_secs(3600);
            assert!(app.accept_key(key, false));
            assert!(app.idle_for() < Duration::from_secs(1));
            assert!(!app.reserve_update(false));
        }
        assert!(!app.accept_key("start", true));
        assert!(app.begin_update());
        assert!(!app.accept_key("start", false));
        assert!(app.start_toggle(None).is_none());
        app.read(Instant::now(), || panic!(), || ());
        assert!(!app.reader.active());
    }
    #[test]
    fn quit_waits_for_text_in_progress() {
        let (_d, a, _) = setup();
        let work = Work::start(&a.pending);
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            drop(work)
        });
        a.settle();
        assert_eq!(a.pending.load(SeqCst), 0);
        worker.join().unwrap();
    }
    #[test]
    fn update_exclusion() {
        use crate::update::App as _;
        let (_d, a, _) = setup();
        for flag in [&a.recording, &a.active, &a.switching] {
            flag.store(true, SeqCst);
            assert!(a.busy() && !a.begin_update());
            flag.store(false, SeqCst);
        }
        for count in [&a.pending, &a.finishing] {
            count.store(1, SeqCst);
            assert!(a.busy() && !a.begin_update());
            count.store(0, SeqCst);
        }
        *a.last_key.lock().unwrap() = Instant::now() - Duration::from_secs(3600);
        a.window_open.store(true, SeqCst);
        assert!(!a.reserve_update(false));
        a.window_open.store(false, SeqCst);
        let guard = a.read_lock.lock().unwrap();
        assert!(a.busy() && !a.begin_update());
        drop(guard);
        a.reader.speak("test", "af_heart", Instant::now()).unwrap();
        assert!(a.busy() && !a.begin_update());
        a.reader.stop();
        assert!(a.begin_update());
        a.toggle(None);
        assert!(!a.switching.load(SeqCst));
        assert!(!a.begin_update());
        a.cancel_update();
        assert!(!a.closing.load(SeqCst));
    }
    #[test]
    fn queued_dictations_and_missing_screen() {
        let (dir, app, _) = setup();
        let (tx, rx) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        app.finish_worker
            .send(Box::new(move || gate.recv().unwrap()))
            .unwrap();
        for (text, target) in [("first", 12), ("second", 34)] {
            let a = app.clone();
            let tx = tx.clone();
            app.finish_worker
                .send(Box::new(move || {
                    let (part, parts) = mpsc::channel();
                    part.send(Ok(text.to_string())).unwrap();
                    drop(part);
                    let (send, terms) = mpsc::channel();
                    drop(send);
                    a.finish(
                        parts,
                        target,
                        Some(terms),
                        Instant::now(),
                        1.,
                        (
                            |s: &str, t| {
                                tx.send((s.to_owned(), t)).unwrap();
                                true
                            },
                            |_, _| (),
                        ),
                    )
                    .unwrap();
                }))
                .unwrap();
        }
        release.send(()).unwrap();
        for (text, target) in [("First", 12), ("Second", 34)] {
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(4)).unwrap(),
                (text.into(), Some(target))
            );
        }
        assert_eq!(
            fs::read_to_string(dir.path().join("yappr.log"))
                .unwrap()
                .matches("screen spellings unavailable")
                .count(),
            2
        );
    }
    #[test]
    fn queued_target() {
        let (d, app, rx) = setup();
        for (current, enabled) in [(12, true), (13, true), (0, true), (12, false)] {
            app.store
                .update_settings(|s| s.learn_from_edits = enabled)
                .unwrap();
            let (tx, parts) = mpsc::channel();
            tx.send(Ok("words".into())).unwrap();
            drop(tx);
            let mut watched = false;
            app.finish(
                parts,
                12,
                None,
                Instant::now(),
                1.,
                (
                    |text: &str, target| {
                        assert_eq!(text, "Words");
                        assert_eq!(target, Some(12));
                        target == Some(current)
                    },
                    |text: String, target| {
                        assert_eq!(text, "Words");
                        assert_eq!(target, 12);
                        watched = true
                    },
                ),
            )
            .unwrap();
            assert_eq!(watched, current == 12 && enabled);
            assert_eq!(*app.last.lock().unwrap(), "Words");
            let row = &storage::read_history(d.path(), 1)[0];
            assert_eq!(row["pasted"], current == 12);
            assert_eq!(row["text"], "Words");
            assert_eq!(row["method"], "rules");
            let Command::Toast(msg, duration, _) = rx.recv().unwrap() else {
                panic!()
            };
            let (expected, ms) = if current == 12 {
                ("\u{2713} Pasted 1 word", 1600)
            } else {
                (
                    "Click where you want the text, then press Alt+Shift+Z",
                    5000,
                )
            };
            assert_eq!(msg, expected);
            assert_eq!(duration, Duration::from_millis(ms));
        }
    }
    #[test]
    fn watch_threshold() {
        let (_d, app, _) = setup();
        app.store
            .update_settings(|s| s.learn_from_edits = true)
            .unwrap();
        let pasted = "one two three four five";
        assert!(!app.observer(pasted.into())("one two"));
        assert!(app.observer(pasted.into())("one two three"));
    }
    #[test]
    fn context_and_announcements() {
        let (_d, app, rx) = setup();
        for on in [false, true] {
            app.store
                .update_settings(|s| {
                    s.screen_context = on;
                    s.show_bar = on
                })
                .unwrap();
            let mut read = false;
            let previous = app.watcher.generation();
            app.prepare_context(|| {
                assert_ne!(app.watcher.generation(), previous);
                read = true;
            });
            assert_ne!(app.watcher.generation(), previous);
            assert_eq!(read, on);
            let mut observe = app.observer("Thanks Brian.".into());
            assert!(observe("Thanks Brian."));
            assert!(observe("Thanks Bryan."));
            match rx.recv().unwrap() {
                Command::Toast(m, _, Some(button)) => {
                    assert!(on);
                    assert_eq!(button, "Undo");
                    assert_eq!(m, "Added Bryan to dictionary");
                    let Some(Click::Undo(session, id)) = app.click.lock().unwrap().take() else {
                        panic!()
                    };
                    session.lock().unwrap().undo(id, &app.store).unwrap();
                }
                Command::Balloon(m, body) => {
                    assert_eq!(body, "To take it back, remove it in My words.");
                    assert!(!on);
                    assert_eq!(m, "Added Bryan to dictionary");
                    app.store.save_dictionary(vec![]).unwrap();
                }
                _ => panic!(),
            }
            assert!(app.store.dictionary().is_empty());
        }
        app.store
            .update_settings(|s| s.learn_from_edits = false)
            .unwrap();
        assert!(!app.observer("Thanks Brian.".into())("Thanks Brian."));
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn empty_and_idle() {
        let (d, app, rx) = setup();
        let (tx, empty) = mpsc::channel();
        drop(tx);
        app.finish(
            empty,
            12,
            None,
            Instant::now(),
            0.,
            (|_: &str, _| panic!(), |_, _| panic!()),
        )
        .unwrap();
        assert!(matches!(rx.recv().unwrap(),Command::Toast(m,_,_) if m=="Didn't catch that"));
        assert!(storage::read_history(d.path(), 1).is_empty());
        app.pending.store(1, SeqCst);
        app.idle();
        assert!(matches!(
            rx.recv().unwrap(),
            Command::State(State::Processing)
        ));
        app.pending.store(0, SeqCst);
        app.idle();
        assert!(matches!(rx.recv().unwrap(), Command::State(State::Idle)));
    }

    #[test]
    fn fixes2_output() {
        let (_d, app, rx) = setup();
        for msg in [
            "Couldn't play sound \u{2014} check your speakers",
            "Couldn't load the voice \u{2014} see the log",
        ] {
            let error = if msg.contains("voice") {
                "Voice synthesis failed"
            } else {
                "Cannot open speakers"
            };
            let (_, actual) = crate::engine::playback_error(&anyhow::anyhow!(error));
            app.toast(actual, 4.);
            app.playback_result(Err(anyhow::anyhow!("failed")), true);
            assert!(matches!(rx.try_recv(),Ok(Command::Toast(t,_,_)) if t==msg));
            assert!(rx.try_recv().is_err());
        }
    }
    #[test]
    fn reader_failure_toasts() {
        let (_d, mut app, rx) = setup();
        Arc::get_mut(&mut app).unwrap().reader = Arc::new(Fixture::default());
        app.read(Instant::now(), || Some("private".into()), || panic!());
        for expected in ["Loading voice\u{2026}", "Couldn't read that"] {
            assert!(matches!(rx.try_recv(), Ok(Command::Toast(msg, _, _)) if msg == expected));
        }
        assert!(!app.reader.active());
    }
    #[test]
    fn selection_gates() {
        let (_d, app, rx) = setup();
        let blocked = || {
            let masked = std::cell::Cell::new(false);
            app.read(
                Instant::now(),
                || panic!("copied while busy"),
                || masked.set(true),
            );
            assert!(masked.get());
        };
        for (flag, msg) in [
            (&app.recording, "Not while recording"),
            (&app.active, "Not during meeting notes"),
        ] {
            flag.store(true, SeqCst);
            blocked();
            flag.store(false, SeqCst);
            assert!(matches!(rx.recv().unwrap(),Command::Toast(m,_,_) if m==msg));
        }
        app.closing.store(true, SeqCst);
        blocked();
        app.closing.store(false, SeqCst);
        let lock = app.read_lock.lock().unwrap();
        blocked();
        drop(lock);
        let masked = std::cell::Cell::new(false);
        app.read(Instant::now(), || None, || masked.set(true));
        assert!(masked.get());
        assert!(
            matches!(rx.recv().unwrap(),Command::Toast(m,_,_) if m=="Highlight some text first")
        );
        for flag in [&app.recording, &app.active, &app.closing] {
            app.read(
                Instant::now(),
                || {
                    flag.store(true, SeqCst);
                    Some("private".into())
                },
                || (),
            );
            assert!(!app.reader.active());
            flag.store(false, SeqCst);
        }
        app.read(Instant::now(), || Some("private".into()), || ());
        assert!(app.reader.active());
        blocked();
        assert!(!app.reader.active());
        let log = fs::read_to_string(app.store.root.join("yappr.log")).unwrap();
        assert!(log.contains("7 chars selected") && !log.contains("private"));
    }
    #[test]
    fn fixes2_counter() {
        let (_d, app, _) = setup();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = Work::start(&app.finishing);
            panic!("worker failed")
        }));
        assert_eq!(app.finishing.load(SeqCst), 0);
    }
    #[test]
    fn panicking_piece_fails_the_dictation() {
        let (tx, parts) = mpsc::channel();
        tx.send(Ok("first half".into())).unwrap();
        tx.send(guarded(|| panic!("decoder"))).unwrap();
        drop(tx);
        let (_d, app, _) = setup();
        let mut pasted = false;
        let result = app.finish(
            parts,
            0,
            None,
            Instant::now(),
            1.,
            (
                |_, _| {
                    pasted = true;
                    true
                },
                |_, _| {},
            ),
        );
        assert!(result.is_err() && !pasted);
    }
    #[test]
    fn fixes2_device_error() {
        let (_d, app, rx) = setup();
        meeting::device_error(&app);
        assert!(
            matches!(rx.try_recv(),Ok(Command::Toast(t,d,_)) if t=="Your speakers or mic changed, and Yappr couldn't follow" && d==Duration::from_secs(6))
        );
    }
    #[test]
    fn fixes2_screen_wait() {
        let (_d, app, _) = setup();
        let (_tx, rx) = mpsc::channel();
        let (tx, parts) = mpsc::channel();
        tx.send(Ok("words".into())).unwrap();
        drop(tx);
        let now = Instant::now();
        app.finish(parts, 0, Some(rx), now, 1., (|_, _| false, |_, _| {}))
            .unwrap();
        assert!((Duration::from_millis(240)..Duration::from_millis(600)).contains(&now.elapsed()));
    }
    #[test]
    fn fixes2_notice() {
        let (_d, app, rx) = setup();
        app.finishing_notice();
        assert!(matches!(rx.recv().unwrap(),Command::Toast(_,d,_) if d==Duration::from_secs(600)));
    }
    #[test]
    fn fixes2_client_warning() {
        let (d, app, _) = setup();
        fs::write(d.path().join("google-client.json"), "broken").unwrap();
        assert!(!app.google.configured());
        assert!(fs::read_to_string(d.path().join("yappr.log"))
            .unwrap()
            .contains("isn't a valid Google client file"));
    }
    #[test]
    fn fixes2_levels() {
        let (d, app, _) = setup();
        app.warn("test warning");
        app.error("test error");
        let log = fs::read_to_string(d.path().join("yappr.log")).unwrap();
        assert!(
            log.contains("WARNING yappr.runtime: test warning")
                && log.contains("ERROR yappr.runtime: test error")
        );
    }
    #[test]
    fn rotation_and_redaction() {
        let (d, app, _) = setup();
        let p = d.path().join("yappr.log");
        for byte in [1, 2, 3] {
            fs::write(&p, vec![byte; 1_000_001]).unwrap();
            app.log("Yappr started");
            if yappr_core::config::getenv("YAPPR_UPDATE_URL").is_some()
                || yappr_core::config::getenv("YAPPR_UPDATE_RELEASES_URL").is_some()
            {
                app.warn("update URL override configured")
            }
            if let Err(e) = crate::update::mark_healthy() {
                app.error(format!("update health marker failed: {e}"))
            }
            match crate::update::Updater::start(app.clone(), &app.store.root) {
                Ok(updater) => {
                    let _ = app.updater.set(updater);
                }
                Err(e) => app.error(format!("updater unavailable: {e}")),
            }
        }
        assert_eq!(fs::read(p.with_extension("log.1")).unwrap()[0], 3);
        assert_eq!(fs::read(p.with_extension("log.2")).unwrap()[0], 2);
        assert!(fs::read_to_string(p)
            .unwrap()
            .contains("INFO yappr.runtime: Yappr started"));
    }
}
