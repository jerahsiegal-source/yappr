//! Yappr: hotkey dictation, read-aloud and meeting notes for Windows (port of app.py).
//!
//! One process. The UI thread runs the bar, the meeting prompt and the tray icon (ui.rs); the keyboard hook
//! has its own high-priority thread (yappr-win); speech-to-text, cleanup and pasting run on two worker
//! threads (one transcribes, one finishes dictations in order). The Yappr window is a separate process,
//! started only while open (window.rs), and talks to this one over a named pipe (api.rs).

use crate::meeting::{MeetingOptions, MeetingSession};
use crate::ui::{Action, BarCallbacks, TrayCallbacks, TrayItem, Ui};
use crate::{api, models, pipe, updater};
use anyhow::{anyhow, Result};
use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use parking_lot::{Mutex, RwLock};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use yappr_asr::{AsrFiles, Transcriber};
use yappr_core::cleanup::Cleaner;
use yappr_core::config::{getenv, Secrets, Store};
use yappr_core::google::GoogleAccount;
use yappr_core::learn::{Learner, TextSource};
use yappr_core::llm::{make_llm, Chat};
use yappr_core::screen::{PendingTerms, ScreenReader};
use yappr_core::storage;
use yappr_tts::{clamp_speed, clean_for_speech, Reader, Voice, VoiceFiles};
use yappr_win::capture::MicRecorder;
use yappr_win::hotkeys::{KeyboardHook, VK_MASK};
use yappr_win::input::{foreground_window, tap_key};
use yappr_win::{clipboard, system};

pub const WHOLE_PASS_MAX_S: f64 = 15.0;
const SCREEN_WAIT: Duration = Duration::from_millis(250); // the most screen context may hold up a paste

/// A result computed on a worker thread (Python's Future).
pub struct Pending<T>(Receiver<T>);

impl<T> Pending<T> {
    pub fn get(&self) -> Option<T> {
        self.0.recv().ok()
    }
}

/// One worker thread running jobs in order (Python's ThreadPoolExecutor(1)).
pub struct Worker(Sender<Box<dyn FnOnce() + Send>>);

impl Worker {
    pub fn new(name: &str) -> Worker {
        let (tx, rx) = unbounded::<Box<dyn FnOnce() + Send>>();
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    // a crash in one job (logged by the panic hook) must not end dictation until a restart
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                }
            })
            .ok();
        Worker(tx)
    }

    pub fn submit<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> Pending<T> {
        let (tx, rx) = bounded(1);
        let _ = self.0.send(Box::new(move || {
            let _ = tx.send(f());
        }));
        Pending(rx)
    }
}

/// UI Automation as the learner's view of the text box (yappr-win's Uia, or nothing if it is unavailable).
pub struct UiaSource(Option<yappr_win::uia::Uia>);

impl TextSource for UiaSource {
    type Element = yappr_win::uia::Element;
    fn focused(&self) -> Option<Self::Element> {
        self.0.as_ref()?.focused()
    }
    fn element_text(&self, el: &Self::Element) -> Option<String> {
        self.0.as_ref()?.element_text(el)
    }
    fn same(&self, a: &Self::Element, b: &Self::Element) -> bool {
        self.0.as_ref().is_some_and(|u| u.same(a, b))
    }
}

#[derive(Default)]
struct Dictation {
    recording: bool,
    pending: usize, // dictations still being transcribed/cleaned/pasted
    closing: bool,  // stopping for an update: no new dictation, reading or meeting may start
    target: isize,
    screen: Option<PendingTerms>,
}

/// Phrases already sent to speech recognition while the user is still talking. Not part of `Dictation`: the capture
/// thread adds to it, and stopping waits for that thread while holding the `Dictation` lock.
type Phrases = Mutex<Vec<Pending<Result<String>>>>;

/// What was recorded, and where it goes.
struct Recorded<T> {
    audio: T,
    phrases: Vec<Pending<Result<String>>>,
    target: isize,
    screen: Option<PendingTerms>,
}

/// End the dictation being recorded, if any: no start can slip in between. `stop` ends the recording and waits for
/// the capture thread, which may be handing over one more phrase. `keep`: it will be transcribed, not dropped.
fn end_recording<T>(dict: &Mutex<Dictation>, phrases: &Phrases, keep: bool, stop: impl FnOnce() -> T) -> Option<Recorded<T>> {
    let mut d = dict.lock();
    if !d.recording {
        return None;
    }
    let audio = stop();
    d.recording = false;
    if keep {
        d.pending += 1;
    }
    Some(Recorded { audio, phrases: std::mem::take(&mut *phrases.lock()), target: d.target, screen: d.screen.take() })
}

#[derive(Default)]
struct Meetings {
    current: Option<Arc<MeetingSession>>,
    busy: bool, // a start/stop is in progress
    finishing: Vec<Arc<MeetingSession>>,
}

impl Dictation {
    /// May a hotkey start a new dictation now?
    fn may_start(&self) -> bool {
        !(self.recording || self.closing)
    }
}

impl Meetings {
    /// May a meeting start or stop now (no other start/stop, no update or quit under way)?
    fn may_start_or_stop(&self) -> bool {
        !self.busy
    }

    /// Claim the one start/stop that may run at a time, so double-clicks can't create two sessions. `only_start`:
    /// a calendar prompt never stops notes that are already running.
    fn begin_action(&mut self, only_start: bool) -> MeetingAction {
        if !self.may_start_or_stop() || (only_start && self.current.is_some()) {
            return MeetingAction::Nothing;
        }
        self.busy = true;
        match self.current.take() {
            Some(m) => {
                self.finishing.retain(|f| !f.wait(Some(Duration::ZERO)));
                self.finishing.push(m.clone()); // notes still to write
                MeetingAction::Stop(m)
            }
            None => MeetingAction::Start,
        }
    }
}

enum MeetingAction {
    Nothing,
    Start,
    Stop(Arc<MeetingSession>),
}

/// Whether an update may begin, and stopping anything new from starting once it does. Free functions over the
/// app's state so they can be tested without a whole App.
mod update_gate {
    use super::{Dictation, Meetings};
    use parking_lot::Mutex;
    use std::time::Duration;

    pub(super) fn busy(dict: &Mutex<Dictation>, meetings: &Mutex<Meetings>, reader_active: &dyn Fn() -> bool) -> bool {
        let mut ms = meetings.lock();
        ms.finishing.retain(|m| !m.wait(Some(Duration::ZERO)));
        let d = dict.lock();
        d.recording || d.pending > 0 || ms.current.is_some() || ms.busy || !ms.finishing.is_empty() || reader_active()
    }

    pub(super) fn begin(dict: &Mutex<Dictation>, meetings: &Mutex<Meetings>, reader_active: &dyn Fn() -> bool, read_lock: &Mutex<()>) -> bool {
        {
            let mut d = dict.lock();
            if d.recording || d.pending > 0 {
                return false;
            }
            d.closing = true;
        }
        {
            let mut ms = meetings.lock();
            if ms.current.is_some() || ms.busy || ms.finishing.iter().any(|m| !m.wait(Some(Duration::ZERO))) {
                dict.lock().closing = false;
                return false;
            }
            ms.busy = true;
        }
        if reader_active() || read_lock.try_lock().is_none() {
            cancel(dict, meetings);
            return false;
        }
        true
    }

    pub(super) fn cancel(dict: &Mutex<Dictation>, meetings: &Mutex<Meetings>) {
        meetings.lock().busy = false;
        dict.lock().closing = false;
    }
}

pub struct App {
    pub store: Arc<Store>,
    pub data: PathBuf,
    pub root: PathBuf,
    pub secrets: Arc<dyn Secrets>,
    pub ui: Ui,
    llm: RwLock<Arc<dyn Chat>>,
    cleaner: Cleaner,
    screen: ScreenReader,
    learner: Learner<UiaSource>,
    pub transcriber: Arc<Transcriber>,
    rec: MicRecorder,
    stt: Worker,
    finish: Worker,
    hook: Mutex<Option<KeyboardHook>>,
    dict: Mutex<Dictation>,
    phrases: Phrases,
    pub last_text: Mutex<String>,
    meetings: Mutex<Meetings>,
    pub google: Arc<GoogleAccount>,
    pub calendar: yappr_core::calendar::CalendarWatcher,
    pub voice: Arc<Voice>,
    pub reader: Arc<Reader>,
    read_lock: Mutex<()>,
    window: Mutex<Option<std::process::Child>>,
    pub window_page: Mutex<String>,
    api_server: pipe::Server,
    last_input: Mutex<Instant>,
    pub updater: Mutex<Option<Arc<updater::Updater>>>,
    me: std::sync::Weak<App>,
}

fn asr_files() -> Result<AsrFiles> {
    let _ = models::ensure(models::SPEECH_FILES, &|_, _| {});
    AsrFiles::from_hf_cache()
}

fn voice_files(data: PathBuf, root: PathBuf) -> impl Fn() -> Result<VoiceFiles> + Send + Sync {
    move || {
        models::ensure(models::VOICE_FILES, &|_, _| {})?;
        let espeak = match models::espeak_dir(&data, &root) {
            Some(d) => d,
            None => models::ensure_espeak(&data, &|_, _| {})?,
        };
        let snap = models::snapshot(models::VOICE_FILES);
        let lex = root.join("lexicons");
        Ok(VoiceFiles {
            model: snap.join("onnx").join("model_quantized.onnx"),
            voices_dir: snap.join("voices"),
            espeak_dll: espeak.join("espeak-ng.dll"),
            espeak_data: espeak.join("espeak-ng-data"),
            lexicon_dir: lex.is_dir().then_some(lex),
        })
    }
}

impl App {
    pub fn new(store: Arc<Store>, ui: Ui) -> Arc<App> {
        let data = store.root.clone();
        let root = updater::install_root();
        let secrets: Arc<dyn Secrets> = Arc::new(yappr_win::secrets::CredentialStore);
        let s = store.settings();
        let llm = Self::make_llm_for(&store, &*secrets);
        let window_uia = yappr_win::uia::Uia::new().ok();
        let screen = ScreenReader::new(
            Arc::new(move |budget| match &window_uia {
                Some(u) => Ok(u.window_text(None, budget, 300_000)),
                None => anyhow::bail!("UI Automation unavailable"),
            }),
            1.5,
        );
        let transcriber = Transcriber::new(Box::new(asr_files), s.stt_threads.max(1) as usize, s.stt_idle_unload_min * 60.0);
        let voice = Voice::new(Box::new(voice_files(data.clone(), root.clone())), 2);
        let bundled = [root.join("yappr").join("assets").join("google-client.json"), root.join("google-client.json")]
            .into_iter()
            .find(|p| p.is_file());
        let google = Arc::new(GoogleAccount::new(
            Some(data.clone()),
            bundled,
            secrets.clone(),
            Box::new(|url: &str| system::open_url(url).is_ok()),
        ));
        Arc::new_cyclic(|me: &std::sync::Weak<App>| {
            let w = me.clone();
            let on_learned: yappr_core::learn::OnLearned = Arc::new(move |msg: &str, undo| {
                if let Some(a) = w.upgrade() {
                    a.learned(msg, undo);
                }
            });
            let w = me.clone();
            let ui2 = ui.clone();
            let rec = MicRecorder::new(
                move |lv| ui2.set_level(lv as f64),
                move |audio| {
                    if let Some(a) = w.upgrade() {
                        a.segment(audio);
                    }
                },
                Some(s.mic_device.clone()),
                WHOLE_PASS_MAX_S,
            );
            let (w1, w2, w3, w4) = (me.clone(), me.clone(), me.clone(), me.clone());
            let st1 = store.clone();
            let st2 = store.clone();
            let reader = Reader::new(
                voice.clone(),
                Box::new(move || st1.settings().read_voice),
                Box::new(move || st2.settings().read_speed),
                Box::new(move |msg| {
                    if let Some(a) = w1.upgrade() {
                        a.ui.toast(msg, 4.0, None);
                    }
                }),
                Box::new(move || w2.upgrade().is_some_and(|a| a.recording_anything())),
            );
            let st3 = store.clone();
            let st4 = store.clone();
            let calendar = yappr_core::calendar::CalendarWatcher::new(
                move || st3.settings().calendar_ics_url,
                move |ev: &yappr_core::calendar::Event| {
                    if let Some(a) = w3.upgrade() {
                        a.calendar_prompt(serde_json::to_value(ev).unwrap_or(Value::Null));
                    }
                },
                move || st4.settings().calendar_prompt_min_before,
                yappr_core::calendar::POLL_S,
                Some(Arc::new(GoogleJson(google.clone())) as Arc<dyn yappr_core::calendar::JsonGetter>),
            );
            let _ = w4;
            let mut last_text = String::new();
            for h in storage::read_history(&data, 1) {
                last_text = h.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
            }
            App {
                cleaner: Cleaner::new(Some(llm.clone()), store.clone()),
                llm: RwLock::new(llm),
                learner: Learner::new(store.clone(), on_learned, Arc::new(UiaSource(yappr_win::uia::Uia::new().ok()))),
                store,
                data,
                root,
                secrets,
                ui,
                screen,
                transcriber,
                rec,
                stt: Worker::new("stt"),
                finish: Worker::new("finish"),
                hook: Mutex::new(None),
                dict: Mutex::new(Dictation::default()),
                phrases: Phrases::default(),
                last_text: Mutex::new(last_text),
                meetings: Mutex::new(Meetings::default()),
                google,
                calendar,
                voice,
                reader,
                read_lock: Mutex::new(()),
                window: Mutex::new(None),
                window_page: Mutex::new(String::new()),
                api_server: pipe::Server::new(),
                last_input: Mutex::new(Instant::now()),
                updater: Mutex::new(None),
                me: me.clone(),
            }
        })
    }

    fn arc(&self) -> Arc<App> {
        self.me.upgrade().expect("app alive")
    }

    fn make_llm_for(store: &Store, secrets: &dyn Secrets) -> Arc<dyn Chat> {
        let s = store.settings();
        Arc::new(make_llm(
            &s.llm_provider,
            &s.llm_base_url,
            &Store::get_api_key(secrets, &s.llm_provider),
            &s.llm_model,
            s.price_in_per_m,
            s.price_out_per_m,
            &store.root.join("usage.jsonl"),
        ))
    }

    pub fn llm(&self) -> Arc<dyn Chat> {
        self.llm.read().clone()
    }

    pub fn reload_settings(&self) {
        let s = self.store.settings();
        let llm = Self::make_llm_for(&self.store, &*self.secrets);
        self.cleaner.set_llm(Some(llm.clone()));
        *self.llm.write() = llm;
        self.transcriber.set_idle_unload_s(s.stt_idle_unload_min * 60.0);
        self.rec.set_device(Some(s.mic_device.clone()));
        self.calendar.refresh_now();
    }

    // ------------------------------------------------------------ lifecycle
    pub fn start(&self) {
        let me = self.arc();
        let api = api::Api::new(me.clone());
        if let Err(e) = self.api_server.start(Arc::new(move |m: &str, args: Vec<Value>| api.call(m, args))) {
            log::error!("window API: {e:#}");
        }
        let w = self.me.clone();
        match KeyboardHook::new(move |e: &str| {
            if let Some(a) = w.upgrade() {
                a.on_hotkey(e);
            }
        }) {
            Ok(h) => {
                if let Err(e) = h.start() {
                    log::error!("keyboard hook: {e:#}");
                }
                *self.hook.lock() = Some(h);
            }
            Err(e) => log::error!("keyboard hook: {e:#}"),
        }
        self.calendar.start();
        let m = me.clone();
        std::thread::Builder::new().name("housekeeping".into()).spawn(move || m.housekeeping()).ok();
        self.start_bar_and_tray();
        let m = me.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3)); // after startup, so it never slows it down
            m.voice.preload_async();
        });
        if !self.store.onboarded() {
            let m = me.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600)); // first run: say hello
                m.open_window("welcome");
            });
        } else if let Some(page) = getenv("YAPPR_TEST_OPEN_WINDOW") {
            let m = me.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                m.open_window(&page);
            });
        }
        let up = updater::Updater::new(Arc::new(UpdateHost(self.me.clone())), self.root.clone());
        up.start();
        *self.updater.lock() = Some(up);
        let m = me.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            m.started();
        });
        log::info!("Yappr started");
    }

    /// A few seconds after startup: tell the update helper this version runs, and say how an update went.
    fn started(&self) {
        let started_by_helper = updater::mark_healthy(&self.data, &self.root);
        let mut r = updater::take_last_result(&self.data, &self.root);
        if started_by_helper {
            // the helper writes the outcome once it sees us running; skip any older one
            let ids = updater::my_ids();
            let mine = |r: &Option<Value>| r.as_ref().is_some_and(|r| updater::result_is_mine(r, &ids, updater::VERSION));
            let mut found = false;
            for _ in 0..60 {
                if mine(&r) {
                    found = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
                r = updater::take_last_result(&self.data, &self.root).or(r);
            }
            if !found {
                r = None;
            }
        }
        let Some(r) = r else { return };
        let label = r["label"].as_str().unwrap_or("").to_string();
        if r["ok"].as_bool() == Some(true) {
            let notes = r["notes"].as_str().filter(|n| !n.is_empty()).unwrap_or("Enjoy!");
            self.notify(&format!("Yappr updated to {}", if label.is_empty() { "the latest version" } else { &label }), notes);
        } else if r["skipped"].as_bool() == Some(true) {
            log::info!("update to {label} not installed: {}", r["reason"].as_str().unwrap_or(""));
        } else {
            log::warn!("update to {label} failed: {}", r["reason"].as_str().unwrap_or(""));
            let text = if r["rolled_back"].as_bool() == Some(true) {
                "So it went back to the version you had, which is running now. It will try the next one."
            } else {
                "Please run install.ps1 again to repair it."
            };
            self.notify(&format!("Yappr couldn't update to {}", if label.is_empty() { "the new version" } else { &label }), text);
        }
    }

    pub fn quit(&self) {
        let me = self.arc();
        std::thread::Builder::new()
            .name("quit".into())
            .spawn(move || {
                let mut m = None;
                for _ in 0..100 {
                    // let a start/stop that's already under way complete first
                    let mut ms = me.meetings.lock();
                    if !ms.busy {
                        m = ms.current.take();
                        ms.busy = true; // nothing new may start while quitting
                        break;
                    }
                    drop(ms);
                    std::thread::sleep(Duration::from_millis(100));
                }
                if let Some(m) = m {
                    me.ui.toast("Finishing meeting notes…", 600.0, None);
                    m.stop();
                    m.wait(Some(Duration::from_secs(600)));
                }
                me.reader.stop();
                me.close_window();
                if let Some(h) = me.hook.lock().as_ref() {
                    h.stop();
                }
                me.ui.quit();
            })
            .ok();
    }

    // ------------------------------------------------------------ updates
    pub fn busy(&self) -> bool {
        update_gate::busy(&self.dict, &self.meetings, &|| self.reader.active())
    }

    /// Seconds since Yappr was last used (0 while its window is open).
    pub fn idle_for(&self) -> f64 {
        if self.window_open() {
            return 0.0;
        }
        self.last_input.lock().elapsed().as_secs_f64()
    }

    pub fn begin_update(&self) -> bool {
        update_gate::begin(&self.dict, &self.meetings, &|| self.reader.active(), &self.read_lock)
    }

    pub fn cancel_update(&self) {
        update_gate::cancel(&self.dict, &self.meetings);
    }

    pub fn finish_for_update(&self) {
        self.ui.toast("Updating Yappr…", 10.0, None);
        self.close_window();
        if let Some(h) = self.hook.lock().as_ref() {
            h.stop();
        }
        self.ui.quit_after(1500); // long enough to see the toast
    }

    /// A Windows notification from the tray icon.
    pub fn notify(&self, title: &str, text: &str) {
        log::info!("notify: {title} | {text}");
        self.ui.notify(title, text);
    }

    fn learned(&self, msg: &str, undo: yappr_core::learn::Undo) {
        if self.store.settings().show_bar {
            let action: Action = Arc::new(move || undo());
            self.ui.toast(msg, 6.0, Some(("Undo".into(), action)));
        } else {
            self.notify(msg, "To take it back, remove it in My words.");
        }
    }

    fn summarizer(&self) -> crate::meeting::Summarizer {
        let w = self.me.clone();
        let w2 = self.me.clone();
        crate::meeting::summarizer(
            Arc::new(move || w.upgrade().map(|a| a.llm())),
            Arc::new(move || w2.upgrade().map(|a| a.store.settings().llm_summary_model).unwrap_or_default()),
        )
    }

    fn housekeeping(self: Arc<Self>) {
        let s = self.store.settings();
        let store = self.store.clone();
        let me = self.clone();
        // notes from a call that was cut off (crash, restart): finish them, then drop the audio
        crate::meeting::recover_unfinished(
            Path::new(&s.meetings_dir),
            &*self.transcriber,
            &self.summarizer(),
            &move || store.dictionary(),
            &move || me.meetings.lock().current.as_ref().map(|m| m.dir().to_path_buf()),
        );
        loop {
            let s = self.store.settings();
            storage::purge(&self.data, Path::new(&s.meetings_dir), s.retention_days as i64);
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    }

    // ------------------------------------------------------------ hotkeys
    pub fn on_hotkey(&self, e: &str) {
        {
            let d = self.dict.lock();
            log::info!("hotkey {e} (recording={}, pending={})", if d.recording { "True" } else { "False" }, d.pending);
        }
        *self.last_input.lock() = Instant::now();
        match e {
            "start" => self.start_dictation(),
            "handsfree" => {
                if self.dict.lock().recording {
                    self.ui.set_state("handsfree");
                }
            }
            "stop" => self.stop_dictation(),
            "cancel" => self.cancel_dictation(),
            "paste_last" => {
                let t = self.last_text.lock().clone();
                if t.is_empty() {
                    self.ui.toast("Nothing to paste yet", 2.5, None);
                } else {
                    std::thread::spawn(move || clipboard::paste_text(&t, None));
                }
            }
            "read" => {
                let me = self.arc();
                let t0 = Instant::now();
                std::thread::Builder::new().name("read".into()).spawn(move || me.read_selection_or_say_so(t0)).ok();
            }
            "read_pause" => {
                if self.reader.active() {
                    let paused = self.reader.toggle_pause();
                    self.ui.toast(if paused { "Paused" } else { "Reading" }, 1.2, None);
                }
            }
            "read_faster" => self.change_read_speed(0.1),
            "read_slower" => self.change_read_speed(-0.1),
            _ => {}
        }
    }

    // ------------------------------------------------------------ read aloud
    /// Never leave Ctrl+Alt+X looking dead: an unexpected failure says so (the panic hook logs the details).
    fn read_selection_or_say_so(&self, t0: Instant) {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.read_selection(Some(t0)))).is_err() {
            tap_key(VK_MASK); // the copy keys may not have been sent: don't leave the app a bare Ctrl+Alt tap
            self.ui.toast("Couldn't read that", 2.0, None);
        }
    }

    /// Ctrl+Alt+X: read the highlighted text, or stop if already reading.
    pub fn read_selection(&self, t0: Option<Instant>) {
        let Some(_guard) = self.read_lock.try_lock() else {
            tap_key(VK_MASK); // X was swallowed: don't leave the app a bare Ctrl+Alt tap
            return; // still grabbing the previous selection
        };
        if self.reader.active() {
            tap_key(VK_MASK);
            self.reader.stop();
            return;
        }
        let (recording, closing) = {
            let d = self.dict.lock();
            (d.recording, d.closing)
        };
        if closing {
            tap_key(VK_MASK);
            return;
        }
        let in_meeting = self.meetings.lock().current.is_some();
        if recording || in_meeting {
            tap_key(VK_MASK);
            // the mic / meeting recording would pick the voice up
            self.ui.toast(if recording { "Not while recording" } else { "Not during meeting notes" }, 2.0, None);
            return;
        }
        let t0 = t0.unwrap_or_else(Instant::now);
        // the copy keys (Ctrl+Insert/C) stand in for the mask from here on
        let hook = self.hook.lock();
        let press = |vk: u16| {
            if let Some(h) = hook.as_ref() {
                h.copy(vk)
            } else {
                clipboard::press_copy_locally(vk)
            }
        };
        let raw = clipboard::copy_selection(Some(&press));
        drop(hook);
        let t_copy = t0.elapsed().as_secs_f64();
        if raw.is_none() {
            log::info!("read: nothing was copied in {t_copy:.3}s");
            tap_key(VK_MASK); // nothing was copied; the copy keys may not have reached the app
        }
        let text = clean_for_speech(raw.as_deref().unwrap_or(""));
        if text.is_empty() {
            self.ui.toast("Highlight some text first", 2.0, None);
            return;
        }
        if !self.voice.loaded() {
            self.ui.toast("Loading voice…", 2.0, None);
        }
        if self.recording_anything() {
            return; // started while we were copying
        }
        self.reader.speak(&text, Some(t0));
        log::info!("read: {} chars selected, copy {t_copy:.3}s", raw.map(|r| r.chars().count()).unwrap_or(0));
    }

    pub fn change_read_speed(&self, delta: f64) {
        let cur = self.store.settings().read_speed;
        let new = clamp_speed(((cur + delta) * 10.0).round() / 10.0);
        if new != cur {
            self.store.update_settings(|s| s.read_speed = new);
            let _ = self.store.save_settings();
        }
        self.reader.set_speed(new);
        self.ui.toast(&format!("Speed {new:.1}×"), 1.2, None);
    }

    /// Dictating or taking meeting notes: reading aloud would be picked up.
    fn recording_anything(&self) -> bool {
        let dictating = self.dict.lock().recording; // one lock at a time: the update gate takes them the other way round
        dictating || self.meetings.lock().current.is_some()
    }

    fn idle_state(&self) -> &'static str {
        if self.meetings.lock().current.is_some() {
            "meeting"
        } else {
            "idle"
        }
    }

    // ------------------------------------------------------------ dictation
    fn start_dictation(&self) {
        // A new dictation may start while the previous one is still being cleaned up and pasted;
        // results are pasted in order by the single finish worker.
        {
            let mut d = self.dict.lock();
            if !d.may_start() {
                return;
            }
            d.recording = true;
            d.target = foreground_window();
            self.phrases.lock().clear();
        }
        self.learner.stop(); // a new dictation: stop watching the last one for fixes
        // screen context: read the window being dictated into while the user talks, so it costs nothing later
        let screen = self.store.settings().screen_context.then(|| self.screen.start());
        self.dict.lock().screen = screen;
        if self.reader.active() {
            self.reader.stop(); // don't dictate over the voice (the mic would hear it)
        }
        self.transcriber.preload_async();
        if let Err(e) = self.rec.start() {
            log::error!("mic start failed: {e:#}");
            self.dict.lock().recording = false;
            if let Some(h) = self.hook.lock().as_ref() {
                h.reset();
            }
            self.ui.toast("Microphone unavailable", 2.5, None);
            return;
        }
        self.ui.set_state("listening");
        if self.rec.using_another_mic() {
            self.ui.toast("Your microphone isn't connected. Using the default one", 3.0, None);
        }
    }

    fn segment(&self, audio: Vec<f32>) {
        let t = self.transcriber.clone();
        let p = self.stt.submit(move || t.transcribe(&audio));
        self.phrases.lock().push(p);
    }

    pub fn stop_handsfree(&self) {
        if let Some(h) = self.hook.lock().as_ref() {
            h.reset();
        }
        let me = self.arc();
        std::thread::spawn(move || me.stop_dictation());
    }

    fn stop_dictation(&self) {
        let stopped = end_recording(&self.dict, &self.phrases, true, || {
            let audio_s = self.rec.duration();
            let tail = self.rec.stop();
            (audio_s, tail, (audio_s <= WHOLE_PASS_MAX_S).then(|| self.rec.full_audio()))
        });
        let Some(Recorded { audio: (audio_s, tail, full), phrases, target, screen }) = stopped else { return };
        let t_stop = Instant::now();
        self.ui.set_state("processing");
        let parts: Vec<Pending<Result<String>>> = match full {
            // short dictation: one pass over everything gives the best punctuation (~1 s)
            Some(full) => {
                let t = self.transcriber.clone();
                vec![self.stt.submit(move || t.transcribe(&full))]
            }
            // long dictation: phrases were transcribed while talking; only the tail is left
            None => {
                let t = self.transcriber.clone();
                let mut v = phrases;
                v.push(self.stt.submit(move || t.transcribe(&tail)));
                v
            }
        };
        let me = self.arc();
        let _ = self.finish.submit(move || me.finish_dictation(parts, t_stop, audio_s, target, screen));
    }

    fn cancel_dictation(&self) {
        if end_recording(&self.dict, &self.phrases, false, || self.rec.stop()).is_none() {
            return;
        }
        let busy = self.dict.lock().pending > 0;
        self.ui.set_state(if busy { "processing" } else { self.idle_state() });
    }

    fn finish_dictation(&self, parts: Vec<Pending<Result<String>>>, t_stop: Instant, audio_s: f64, target: isize, screen: Option<PendingTerms>) {
        let finish = || -> Result<()> {
            let mut texts = Vec::new();
            for p in parts {
                let t = p.get().ok_or_else(|| anyhow!("speech recognition crashed"))??;
                if !t.is_empty() {
                    texts.push(t);
                }
            }
            let raw = texts.join(" ").trim().to_string();
            let t_stt = t_stop.elapsed().as_secs_f64();
            if raw.is_empty() {
                self.ui.toast("Didn't catch that", 2.5, None);
                return Ok(());
            }
            let terms = screen.and_then(|f| match f.result(SCREEN_WAIT) {
                Ok(t) => t,
                Err(_) => {
                    log::info!("screen context not ready in time; dictating without it");
                    None
                }
            });
            let (text, how) = self.cleaner.clean(&raw, terms.as_ref());
            let t_ready = t_stop.elapsed().as_secs_f64();
            if text.is_empty() {
                self.ui.toast("Didn't catch that", 2.5, None);
                return Ok(());
            }
            *self.last_text.lock() = text.clone();
            let ok = clipboard::paste_text(&text, Some(target));
            let mut rec = Map::new();
            rec.insert("raw".into(), json!(raw));
            rec.insert("text".into(), json!(text));
            rec.insert("method".into(), json!(how.as_str()));
            rec.insert("audio_s".into(), json!(yappr_core::pyfmt::py_round(audio_s, 1)));
            rec.insert("stt_s".into(), json!(yappr_core::pyfmt::py_round(t_stt, 2)));
            rec.insert("ready_s".into(), json!(yappr_core::pyfmt::py_round(t_ready, 2)));
            rec.insert("pasted".into(), json!(ok));
            if let Err(e) = storage::append_history(&self.data, Value::Object(rec)) {
                log::error!("history: {e:#}");
            }
            log::info!("dictation {audio_s:.1}s audio -> ready in {t_ready:.2}s (stt {t_stt:.2}s, {})", how.as_str());
            if !ok {
                self.ui.toast("Click where you want the text, then press Alt+Shift+Z", 5.0, None);
            } else {
                let n = text.split_whitespace().count();
                self.ui.toast(&format!("✓ Pasted {n} word{}", if n != 1 { "s" } else { "" }), 1.6, None);
                self.learner.watch(&text);
            }
            Ok(())
        };
        // `pending` below must go down whatever happens, or updates stay blocked and the bar stays on "Typing it out…"
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(finish)).unwrap_or_else(|_| Err(anyhow!("crashed; see above")));
        if let Err(e) = r {
            log::error!("dictation failed: {e:#}");
            self.ui.toast("Something went wrong. Please try again", 2.5, None);
        }
        let quiet = {
            let mut d = self.dict.lock();
            d.pending -= 1;
            !d.recording && d.pending == 0
        };
        if quiet {
            self.ui.set_state(self.idle_state());
        }
    }

    // ------------------------------------------------------------ meetings
    /// Bar / tray button: start if idle, stop if recording.
    pub fn toggle_meeting(&self) {
        let me = self.arc();
        std::thread::spawn(move || me.meeting_action(false, String::new(), None));
    }

    /// Calendar prompt: only ever starts (never stops a recording that is already running).
    pub fn start_meeting(&self, title: String, event: Option<Value>) {
        let me = self.arc();
        std::thread::spawn(move || me.meeting_action(true, title, event));
    }

    pub fn meeting_active(&self) -> bool {
        self.meetings.lock().current.is_some()
    }

    fn meeting_action(&self, only_start: bool, mut title: String, mut event: Option<Value>) {
        let stopping = match self.meetings.lock().begin_action(only_start) {
            MeetingAction::Nothing => return,
            MeetingAction::Start => None,
            MeetingAction::Stop(m) => Some(m),
        };
        let done = |me: &App| me.meetings.lock().busy = false;
        if let Some(m) = stopping {
            m.stop();
            if !self.dict.lock().recording {
                self.ui.set_state("idle");
            }
            self.ui.toast("Finishing your notes…", 4.0, None);
            done(self);
            return;
        }
        if event.is_none() && title.is_empty() {
            event = self.calendar.current_event(None).and_then(|e| serde_json::to_value(e).ok()); // "Take notes" during a calendar meeting: use its details
            title = event.as_ref().and_then(|e| e["title"].as_str()).unwrap_or_default().to_string();
        }
        let s = self.store.settings();
        let capture: Option<crate::meeting::CaptureFactory> = getenv("YAPPR_FAKE_MEETING").map(|fake| {
            // end-to-end tests: a recorded call instead of the devices
            let speed: f64 = getenv("YAPPR_FAKE_MEETING_SPEED").and_then(|v| v.parse().ok()).unwrap_or(1.0);
            let folder = PathBuf::from(fake);
            Box::new(move |m, sy| {
                Ok(Box::new(yappr_win::capture::FileCapture::new(m, sy, &folder, speed)?) as Box<dyn yappr_win::capture::MeetingSource>)
            }) as crate::meeting::CaptureFactory
        });
        let w = self.me.clone();
        let store = self.store.clone();
        let r = MeetingSession::new(MeetingOptions {
            meetings_dir: PathBuf::from(&s.meetings_dir),
            title: if title.is_empty() { "Meeting".into() } else { title },
            stt: self.transcriber.clone(),
            summarize: self.summarizer(),
            dictionary: Arc::new(move || store.dictionary()),
            on_status: Arc::new(move |st: &str| {
                if let Some(a) = w.upgrade() {
                    a.meeting_status(st);
                }
            }),
            chunk_s: crate::meeting::CHUNK_S,
            capture,
            mic_device: s.mic_device.clone(),
            event,
        })
        .and_then(|m| {
            m.start()?;
            Ok(m)
        });
        let m = match r {
            Ok(m) => m,
            Err(e) => {
                log::error!("meeting start failed: {e:#}");
                self.ui.toast("Couldn't start recording. Check your microphone.", 4.0, None);
                done(self);
                return;
            }
        };
        self.meetings.lock().current = Some(m.clone());
        self.ui.close_prompts();
        self.ui.set_meeting_started();
        if !self.dict.lock().recording {
            self.ui.set_state("meeting");
        }
        let me = self.arc();
        std::thread::spawn(move || {
            // the bar's wave follows the call's loudness
            while me.meetings.lock().current.as_ref().is_some_and(|c| Arc::ptr_eq(c, &m)) {
                me.ui.set_level(m.levels() as f64 / 6.0);
                std::thread::sleep(Duration::from_millis(250));
            }
        });
        done(self);
    }

    fn meeting_status(&self, status: &str) {
        match status {
            "summarizing" => self.ui.toast("Writing your meeting notes…", 6.0, None),
            "done" => self.ui.toast("✓ Meeting notes ready. Open Yappr to read them", 4.0, None),
            "error" => self.ui.toast("Couldn't finish the notes. Try again in Yappr → Notes", 5.0, None),
            "device-error" => self.ui.toast("Your speakers or mic changed, and Yappr couldn't follow", 6.0, None),
            _ => {}
        }
    }

    pub fn finished_meeting_dirs(&self) -> Vec<PathBuf> {
        let d = PathBuf::from(self.store.settings().meetings_dir);
        let mut v: Vec<PathBuf> = std::fs::read_dir(&d).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
        v.sort();
        v.reverse();
        v
    }

    fn calendar_prompt(&self, ev: Value) {
        if self.meetings.lock().current.is_some() {
            return;
        }
        let title = ev["title"].as_str().unwrap_or_default().to_string();
        let me = self.me.clone();
        let t2 = title.clone();
        self.ui.show_prompt(&title, Arc::new(move || {
            if let Some(a) = me.upgrade() {
                a.start_meeting(t2.clone(), Some(ev.clone()));
            }
        }));
    }

    fn next_meeting(&self) -> Option<(String, i64)> {
        if self.meetings.lock().current.is_some() {
            return None;
        }
        let ev = self.calendar.next_event(None)?;
        let mins = (ev.start - chrono::Utc::now()).num_seconds().div_euclid(60);
        Some((ev.title, mins))
    }

    // ------------------------------------------------------------ bar, tray, window
    fn start_bar_and_tray(&self) {
        let s = self.store.settings();
        let w = || self.me.clone();
        let (a, b, c, d, e, f) = (w(), w(), w(), w(), w(), w());
        let cb = BarCallbacks {
            on_notes: Arc::new(move || {
                if let Some(x) = a.upgrade() {
                    x.toggle_meeting();
                }
            }),
            on_stop_dictation: Arc::new(move || {
                if let Some(x) = b.upgrade() {
                    x.stop_handsfree();
                }
            }),
            on_open: Arc::new(move || {
                if let Some(x) = c.upgrade() {
                    x.open_window("");
                }
            }),
            on_moved: Arc::new(move |pos| {
                if let Some(x) = d.upgrade() {
                    x.store.update_settings(|s| s.bar_position = pos.map(|(a, b)| vec![a, b]).unwrap_or_default());
                    let _ = x.store.save_settings();
                }
            }),
            on_hide: Arc::new(move || {
                if let Some(x) = e.upgrade() {
                    x.set_bar_visible(false);
                }
            }),
            next_meeting: Arc::new(move || f.upgrade().and_then(|x| x.next_meeting())),
        };
        let pos = (s.bar_position.len() == 2).then(|| (s.bar_position[0], s.bar_position[1]));
        self.ui.create_bar(cb, pos, s.show_bar);
        let w = self.me.clone();
        let w2 = self.me.clone();
        self.ui.create_tray(TrayCallbacks {
            menu: Arc::new(move || w.upgrade().map(|a| a.tray_menu()).unwrap_or_default()),
            on_default: Arc::new(move || {
                if let Some(a) = w2.upgrade() {
                    a.open_window("");
                }
            }),
        });
    }

    fn tray_menu(&self) -> Vec<Option<TrayItem>> {
        let item = |label: &str, f: Action| Some(TrayItem { label: label.into(), action: Some(f), default: false });
        let w = || self.me.clone();
        let call = |f: fn(&App)| -> Action {
            let w = w();
            Arc::new(move || {
                if let Some(a) = w.upgrade() {
                    f(&a)
                }
            })
        };
        let show_bar = self.store.settings().show_bar;
        let mut v = vec![
            Some(TrayItem { label: "Open Yappr".into(), action: Some(call(|a| a.open_window(""))), default: true }),
            item(if self.meeting_active() { "Stop meeting notes" } else { "Take meeting notes" }, call(|a| a.toggle_meeting())),
            item("Paste last dictation", call(|a| a.on_hotkey("paste_last"))),
            item(if show_bar { "Hide the bar" } else { "Show the bar" }, call(|a| a.set_bar_visible(!a.store.settings().show_bar))),
        ];
        if self.reader.active() {
            v.push(item("Stop reading aloud", call(|a| a.reader.stop())));
        }
        v.push(None);
        v.push(item("Meeting notes", call(|a| a.open_window("notes"))));
        v.push(item("Settings", call(|a| a.open_window("settings"))));
        v.push(item("Check for updates now", call(|a| {
            if let Some(u) = a.updater.lock().as_ref() {
                u.check_now();
            }
        })));
        v.push(None);
        v.push(item("Quit Yappr", call(|a| a.quit())));
        v
    }

    /// Show or hide the floating bar (hotkeys keep working either way) and remember the choice.
    pub fn set_bar_visible(&self, on: bool) {
        self.store.update_settings(|s| s.show_bar = on);
        let _ = self.store.save_settings();
        self.ui.set_bar_visible(on);
    }

    pub fn window_open(&self) -> bool {
        self.window.lock().as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }

    /// Show the Yappr window (Today, Notes, My words, Settings, or the welcome).
    pub fn open_window(&self, page: &str) {
        let mut w = self.window.lock();
        if let Some(c) = w.as_mut() {
            if matches!(c.try_wait(), Ok(None)) {
                if !page.is_empty() {
                    // only a specific request moves an open window; "Open Yappr" just brings it forward
                    *self.window_page.lock() = page.to_string(); // picked up by the page (Api.take_page)
                }
                system::focus_process_window(c.id());
                return;
            }
        }
        self.window_page.lock().clear(); // a request left over from a window that has since closed
        let page = if page.is_empty() { "today" } else { page };
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("yappr.exe"));
        let mut cmd = std::process::Command::new(exe);
        cmd.args(["--window", page])
            .env("YAPPR_WINDOW_PIPE", &self.api_server.address)
            .env("YAPPR_WINDOW_KEY", self.api_server.key_hex())
            .env_remove("YAPPR_UPDATE_NONCE")
            .stdin(std::process::Stdio::null());
        match cmd.spawn() {
            Ok(c) => {
                log::info!("window opened ({page})");
                *w = Some(c);
            }
            Err(e) => {
                log::error!("could not open the window: {e:#}");
                self.ui.toast("Couldn't open Yappr. Try again from the tray icon", 4.0, None);
            }
        }
    }

    pub fn close_window(&self) {
        if let Some(c) = self.window.lock().as_mut() {
            if matches!(c.try_wait(), Ok(None)) {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

/// The Google account as the calendar's JSON source (only while it is connected).
struct GoogleJson(Arc<GoogleAccount>);

impl yappr_core::calendar::JsonGetter for GoogleJson {
    fn get_json(&self, url: &str, params: &[(String, String)]) -> Result<Value> {
        self.0.get_json(url, params)
    }
    fn connected(&self) -> bool {
        self.0.connected()
    }
}

/// The updater's view of the app.
struct UpdateHost(std::sync::Weak<App>);

impl updater::Host for UpdateHost {
    fn data(&self) -> PathBuf {
        self.0.upgrade().map(|a| a.data.clone()).unwrap_or_default()
    }
    fn auto_update(&self) -> bool {
        self.0.upgrade().is_some_and(|a| a.store.settings().auto_update)
    }
    fn busy(&self) -> bool {
        self.0.upgrade().is_none_or(|a| a.busy())
    }
    fn idle_for(&self) -> f64 {
        self.0.upgrade().map(|a| a.idle_for()).unwrap_or(0.0)
    }
    fn notify(&self, title: &str, text: &str) {
        if let Some(a) = self.0.upgrade() {
            a.notify(title, text);
        }
    }
    fn begin_update(&self) -> bool {
        self.0.upgrade().is_some_and(|a| a.begin_update())
    }
    fn cancel_update(&self) {
        if let Some(a) = self.0.upgrade() {
            a.cancel_update();
        }
    }
    fn finish_for_update(&self) {
        if let Some(a) = self.0.upgrade() {
            a.finish_for_update();
        }
    }
}

static STARTED: AtomicBool = AtomicBool::new(false);
static _UNUSED: AtomicUsize = AtomicUsize::new(0);

/// `yappr.exe` with no arguments: the app.
pub fn run() -> i32 {
    if STARTED.swap(true, Ordering::SeqCst) {
        return 0;
    }
    system::set_dpi_awareness();
    system::set_app_user_model_id();
    let mut migrated: Result<Vec<String>> = Ok(Vec::new());
    if getenv("YAPPR_DATA_DIR").is_none() {
        // a custom data folder (tests, scripts) never pulls in Murmur's data
        let secrets = yappr_win::secrets::CredentialStore;
        migrated = yappr_core::config::migrate_from_murmur(&yappr_core::config::data_dir(), None, None, Some(&secrets));
    }
    let store = Arc::new(Store::new(None));
    crate::logging::init(&store.root);
    match migrated {
        Ok(done) if !done.is_empty() => log::info!("carried over from Murmur: {}", done.join("; ")),
        Ok(_) => {}
        Err(e) => log::error!("migration failed: {e:#}"), // tried again at the next start
    }
    if !system::single_instance() {
        log::info!("already running");
        return 0;
    }
    if system::migrate_startup(&system::startup_command()) {
        log::info!("start-with-Windows entry moved to Yappr");
    }
    if system::adopt_python_startup(&updater::install_root(), &system::startup_command()) {
        log::info!("start-with-Windows now starts yappr.exe instead of the old Python copy");
    }
    let ui = Ui::create();
    let app = App::new(store, ui.clone());
    app.start();
    ui.run();
    0
}

#[cfg(test)]
mod update_gate_tests {
    //! Host::begin_update / busy on the app's real state (port of the bare-App tests in tests/test_updater.py).
    use super::*;
    use crate::meeting::{MeetingOptions, Stt};
    use std::collections::HashMap;
    use yappr_win::capture::MeetingSource;

    struct NoStt;
    impl Stt for NoStt {
        fn pin(&self) {}
        fn unpin(&self) {}
        fn transcribe_segments(&self, _audio: &[f32]) -> Result<Vec<(f64, f64, String)>> {
            Ok(Vec::new())
        }
    }

    struct NoSource;
    impl MeetingSource for NoSource {
        fn start(&mut self) -> Result<()> {
            Ok(())
        }
        fn stop(&mut self) {}
        fn healthy(&self) -> bool {
            true
        }
        fn devices(&self) -> HashMap<String, String> {
            HashMap::new()
        }
    }

    /// A meeting session that is never started, so its notes are never finished (wait() stays false).
    fn unfinished_meeting(dir: &Path) -> Arc<MeetingSession> {
        MeetingSession::new(MeetingOptions {
            meetings_dir: dir.to_path_buf(),
            title: "t".into(),
            stt: Arc::new(NoStt),
            summarize: Arc::new(|_, _| Ok(())),
            dictionary: Arc::new(|| Arc::new(Vec::new())),
            on_status: Arc::new(|_| {}),
            chunk_s: 30,
            capture: Some(Box::new(|_, _| Ok(Box::new(NoSource) as Box<dyn MeetingSource>))),
            mic_device: String::new(),
            event: None,
        })
        .unwrap()
    }

    struct State {
        dict: Mutex<Dictation>,
        meetings: Mutex<Meetings>,
        reading: std::sync::atomic::AtomicBool,
        read_lock: Mutex<()>,
    }

    impl State {
        fn new() -> State {
            State { dict: Default::default(), meetings: Default::default(), reading: Default::default(), read_lock: Mutex::new(()) }
        }
        fn busy(&self) -> bool {
            update_gate::busy(&self.dict, &self.meetings, &|| self.reading.load(Ordering::SeqCst))
        }
        fn begin(&self) -> bool {
            update_gate::begin(&self.dict, &self.meetings, &|| self.reading.load(Ordering::SeqCst), &self.read_lock)
        }
    }

    #[test]
    fn stopping_while_a_phrase_is_handed_over_does_not_hang() {
        let s = Arc::new((Mutex::new(Dictation { recording: true, target: 7, ..Default::default() }), Phrases::default()));
        let w = Arc::new(Worker::new("t"));
        let (tx, rx) = bounded(1);
        let s2 = s.clone();
        std::thread::spawn(move || {
            let r = end_recording(&s2.0, &s2.1, true, || {
                // the capture thread is cutting a phrase just now; stop waits for it
                let (s3, w) = (s2.clone(), w.clone());
                std::thread::spawn(move || s3.1.lock().push(w.submit(|| Ok("last phrase".into())))).join().unwrap();
            });
            let _ = tx.send(r.map(|r| (r.phrases.len(), r.target)));
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).expect("the stop hung"), Some((1, 7))); // nothing lost either
        assert!(!s.0.lock().recording && s.0.lock().pending == 1);
        assert!(end_recording(&s.0, &s.1, true, || ()).is_none()); // a second stop does nothing
    }

    #[test]
    fn a_crash_in_one_job_does_not_end_the_worker() {
        let w = Worker::new("t");
        assert_eq!(w.submit(|| -> i32 { panic!("a test crash") }).get(), None);
        assert_eq!(w.submit(|| 2).get(), Some(2));
    }

    #[test]
    fn double_click_creates_one_session() {
        let mut ms = Meetings::default();
        assert!(matches!(ms.begin_action(false), MeetingAction::Start));
        assert!(matches!(ms.begin_action(false), MeetingAction::Nothing)); // the first is still opening the devices
    }

    #[test]
    fn calendar_start_never_stops_a_running_meeting() {
        let d = std::env::temp_dir().join(format!("yappr-calstart-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let m = unfinished_meeting(&d);
        let mut ms = Meetings { current: Some(m.clone()), ..Default::default() };
        assert!(matches!(ms.begin_action(true), MeetingAction::Nothing)); // the prompt's "Start notes"
        assert!(ms.current.as_ref().is_some_and(|c| Arc::ptr_eq(c, &m)) && ms.may_start_or_stop());
        assert!(matches!(ms.begin_action(false), MeetingAction::Stop(s) if Arc::ptr_eq(&s, &m))); // the bar's Stop
        assert!(ms.current.is_none() && ms.finishing.len() == 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_update_never_begins_while_yappr_is_in_use() {
        let tmp = std::env::temp_dir().join(format!("yappr-gate-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        for state in ["recording", "pasting", "meeting", "notes", "meeting starting", "reading", "grabbing a selection"] {
            let s = State::new();
            let _held;
            match state {
                "recording" => s.dict.lock().recording = true,
                "pasting" => s.dict.lock().pending = 1,
                "meeting" => s.meetings.lock().current = Some(unfinished_meeting(&tmp)),
                "notes" => s.meetings.lock().finishing.push(unfinished_meeting(&tmp)), // stopped, notes still being written
                "meeting starting" => s.meetings.lock().busy = true,
                "reading" => s.reading.store(true, Ordering::SeqCst),
                _ => _held = s.read_lock.lock(), // Ctrl+Alt+X is copying the selection
            }
            if state != "grabbing a selection" {
                assert!(s.busy(), "{state}: busy");
            }
            assert!(!s.begin(), "{state}: an update must not begin");
            assert!(!s.dict.lock().closing, "{state}: dictation stays allowed");
            assert_eq!(s.meetings.lock().busy, state == "meeting starting", "{state}: meetings stay allowed");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn once_an_update_begins_nothing_new_starts() {
        let s = State::new();
        assert!(!s.busy());
        assert!(s.begin());
        assert!(!s.dict.lock().may_start(), "a dictation hotkey at the last moment is refused");
        assert!(!s.meetings.lock().may_start_or_stop(), "a meeting start is refused");
        assert!(s.busy(), "a second update can't begin either");
        update_gate::cancel(&s.dict, &s.meetings); // the hand-over failed: Yappr carries on
        assert!(s.dict.lock().may_start() && s.meetings.lock().may_start_or_stop());
        assert!(!s.busy());
    }
}
