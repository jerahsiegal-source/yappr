use crate::paste::send_keys;
use std::{
    cell::RefCell,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::*},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::*, Threading::*},
    UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*},
};
pub const TAG: usize = 0x59415052;
const MASK: u8 = 232;
const TICK_MS: u32 = 100;
const HEAL_MS: u64 = 150;
const MODS: [u8; 11] = [16, 17, 18, 91, 92, 160, 161, 162, 163, 164, 165];
fn group(k: u8) -> u8 {
    match k {
        16 | 160 | 161 => 1,
        17 | 162 | 163 => 2,
        18 | 164 | 165 => 4,
        91 | 92 => 8,
        _ => 0,
    }
}
#[derive(Default, PartialEq, Debug)]
enum Mode {
    #[default]
    Idle,
    Hold,
    Free,
}
type Event = &'static str;
pub struct Machine {
    chord: u8,
    down: [bool; 256],
    masked: [bool; 256],
    swallow: [bool; 256],
    mode: Mode,
    start: u64,
    consumed: bool,
}
impl Machine {
    pub fn new(chord: &str) -> anyhow::Result<Self> {
        let names = chord.to_ascii_lowercase();
        let parts: Vec<_> = names.split('+').collect();
        anyhow::ensure!(parts.len() == 2, "invalid chord");
        let mut chord = 0;
        for key in parts {
            chord |= match key {
                "shift" => 1,
                "ctrl" => 2,
                "alt" => 4,
                "win" => 8,
                _ => anyhow::bail!("invalid chord"),
            }
        }
        Ok(Self {
            chord,
            down: [false; 256],
            masked: [false; 256],
            swallow: [false; 256],
            mode: Mode::Idle,
            start: 0,
            consumed: false,
        })
    }
    fn mods(&self) -> u8 {
        MODS.iter()
            .filter(|&&k| self.down[k as usize])
            .fold(0, |m, &k| m | group(k))
    }
    pub fn reset(&mut self) {
        self.mode = Mode::Idle
    }
    pub fn key(&mut self, k: u8, press: bool, ms: u64) -> (bool, &'static [Event]) {
        let i = k as usize;
        let mods = self.mods();
        let was = mods & self.chord == self.chord;
        if group(k) != 0 {
            if press && self.masked[i] {
                return (true, &[]);
            }
            self.down[i] = press;
            if !press {
                self.masked[i] = false
            }
            let now = self.mods();
            let both = now & self.chord == self.chord;
            if both && !was {
                let events: &[Event] = match self.mode {
                    Mode::Idle if !self.consumed && now == self.chord => {
                        self.mode = Mode::Hold;
                        self.start = ms;
                        &["mask", "start"]
                    }
                    Mode::Free => {
                        self.reset();
                        self.consumed = true;
                        &["mask", "stop"]
                    }
                    _ => return (false, &[]),
                };
                self.masked[91..93].copy_from_slice(&self.down[91..93]);
                return (false, events);
            }
            if was && !both {
                self.consumed = false;
                if self.mode == Mode::Hold {
                    self.reset();
                    return (
                        false,
                        if ms - self.start < 300 {
                            &["cancel"]
                        } else {
                            &["stop"]
                        },
                    );
                }
            }
            return (false, &[]);
        }
        if !press {
            return (std::mem::take(&mut self.swallow[i]), &[]);
        }
        if was {
            if k == 32 && self.mode != Mode::Idle {
                self.swallow[i] = true;
                let first = self.mode == Mode::Hold;
                self.mode = Mode::Free;
                return (true, if first { &["handsfree"] } else { &[] });
            }
            if self.mode == Mode::Hold {
                self.reset();
                self.consumed = true;
                return (false, &["cancel"]);
            }
        } else if mods == 6 && (self.down[18] || self.down[164] || self.down[165] && self.down[163])
        {
            let events: &[Event] = match k {
                88 | 80 if self.swallow[i] => &[],
                88 => &["read"],
                80 => &["mask", "read_pause"],
                219 => &["mask", "read_slower"],
                221 => &["mask", "read_faster"],
                _ => return (false, &[]),
            };
            self.swallow[i] = true;
            return (true, events);
        } else if mods == 5 && k == 90 {
            self.swallow[i] = true;
            return (true, &["mask", "paste_last"]);
        }
        (false, &[])
    }
}
struct State {
    machine: Machine,
    clock: Instant,
    tx: mpsc::Sender<Event>,
    held: Arc<[AtomicBool; 256]>,
    since: [u64; 256],
    stale: [bool; 256],
    heal: [Option<u64>; 256],
}
impl State {
    fn feed(&mut self, k: u8, d: bool) -> bool {
        let now = self.clock.elapsed().as_millis() as u64;
        let i = k as usize;
        if !self.machine.down[i] {
            self.since[i] = now;
            self.stale[i] = false
        }
        let (s, e) = self.machine.key(k, d, now);
        self.held[i].store(self.machine.down[i], Release);
        for event in e {
            let _ = self.tx.send(event);
        }
        s
    }
    fn tick(&mut self) {
        self.resync(
            self.clock.elapsed().as_millis() as u64,
            |k| unsafe { GetAsyncKeyState(k.into()) < 0 },
            |s| {
                send_keys(s);
            },
        );
    }
    fn resync(&mut self, t: u64, held: impl Fn(u8) -> bool, mut inject: impl FnMut(&[(u8, bool)])) {
        for k in MODS {
            let i = k as usize;
            let down = self.machine.down[i];
            if !down && self.heal[i].is_some_and(|at| t >= at) {
                self.heal[i] = None;
                if held(k) {
                    inject(&[(MASK, false), (MASK, true), (k, true)]);
                }
            }
            if down && t - self.since[i] >= 300 {
                let up = !held(k);
                if up && self.stale[i] {
                    self.feed(k, false);
                }
                self.stale[i] = up;
            }
        }
    }
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
static CALLBACK_ERROR: AtomicBool = AtomicBool::new(false);
fn suppress_key(tag: usize, feed: impl FnOnce() -> bool + std::panic::UnwindSafe) -> bool {
    tag != TAG
        && std::panic::catch_unwind(feed).unwrap_or_else(|_| {
            CALLBACK_ERROR.store(true, Release);
            false
        })
}
fn report_callback_error(log: impl FnOnce(&str)) {
    if CALLBACK_ERROR.swap(false, Acquire) {
        log("keyboard hook callback failed; key passed through");
    }
}
unsafe extern "system" fn callback(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 {
        let kb = &*(l as *const KBDLLHOOKSTRUCT);
        if suppress_key(kb.dwExtraInfo, || {
            STATE.with(|s| {
                s.try_borrow_mut()
                    .ok()
                    .and_then(|mut s| {
                        s.as_mut().map(|s| {
                            s.feed(
                                kb.vkCode as u8,
                                matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
                            )
                        })
                    })
                    .unwrap_or(false)
            })
        }) {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
// A fresh modifier transition visible to Windows but absent from the
// callback for two consecutive ticks is evidence of a dropped hook.
// Ignore keys already held at startup and the tagged copy/restore sequence.
#[derive(Default)]
struct Watch {
    previous: u16,
    missing: u16,
}
impl Watch {
    fn observe(&mut self, physical: u16, known: u16) -> u16 {
        let unmatched = physical & !known;
        let confirmed = self.missing & unmatched;
        self.missing = unmatched & (!self.previous | self.missing);
        self.previous = physical;
        confirmed
    }
}
const SIDES: [u8; 8] = [160, 161, 162, 163, 164, 165, 91, 92];
fn modifier_bits(mut down: impl FnMut(u8) -> bool) -> u16 {
    SIDES
        .iter()
        .enumerate()
        .fold(0, |bits, (i, &k)| bits | ((down(k) as u16) << i))
}
#[cfg(test)]
static INSTALLS: AtomicU32 = AtomicU32::new(0);
fn await_ready(
    receive: impl FnOnce(Duration) -> Result<std::io::Result<()>, mpsc::RecvTimeoutError>,
    stopped: &AtomicBool,
    log: impl FnOnce(&str),
) -> anyhow::Result<()> {
    if let Err(e) = receive(Duration::from_secs(5))
        .map_err(anyhow::Error::from)
        .and_then(|r| r.map_err(Into::into))
    {
        log(&format!("keyboard hook failed to start: {e}"));
        stopped.store(true, Release);
        return Err(e);
    }
    Ok(())
}
pub struct Hook {
    tid: Arc<AtomicU32>,
    stopped: Arc<AtomicBool>,
    held: Arc<[AtomicBool; 256]>,
}
impl Hook {
    pub fn start(handler: impl Fn(Event) + Send + 'static) -> anyhow::Result<Self> {
        let chord =
            yappr_core::config::getenv("YAPPR_TEST_CHORD").unwrap_or_else(|| "ctrl+win".into());
        Machine::new(&chord)?;
        let (tx, rx) = mpsc::channel();
        let (ready, id) = mpsc::channel();
        let held = Arc::new([const { AtomicBool::new(false) }; 256]);
        let keys = held.clone();
        let tid = Arc::new(AtomicU32::new(0));
        let stopped = Arc::new(AtomicBool::new(false));
        let (current, stop) = (tid.clone(), stopped.clone());
        thread::spawn(move || {
            while !stop.load(Acquire) {
                let (ready, events, state_keys, current_id, stop_flag) = (
                    ready.clone(),
                    tx.clone(),
                    keys.clone(),
                    current.clone(),
                    stop.clone(),
                );
                let machine = Machine::new(&chord).unwrap();
                let worker = thread::spawn(move || unsafe {
                    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
                    if let Some(dir) = yappr_core::config::getenv("YAPPR_WINDOW_TEST_DIR") {
                        let _ = std::fs::write(
                            std::path::PathBuf::from(dir).join("hook.txt"),
                            format!(
                                "hook thread {} priority {}",
                                GetCurrentThreadId(),
                                GetThreadPriority(GetCurrentThread())
                            ),
                        );
                    }
                    let mut msg = MSG::default();
                    PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
                    #[cfg(test)]
                    let events_for_test = events.clone();
                    STATE.with(|s| {
                        s.replace(Some(State {
                            machine,
                            tx: events,
                            held: state_keys,
                            clock: Instant::now(),
                            since: [0; 256],
                            stale: [false; 256],
                            heal: [None; 256],
                        }))
                    });
                    let install = || {
                        let result = SetWindowsHookExW(
                            WH_KEYBOARD_LL,
                            Some(callback),
                            GetModuleHandleW(std::ptr::null()),
                            0,
                        );
                        #[cfg(test)]
                        if !result.is_null() {
                            INSTALLS.fetch_add(1, Release);
                        }
                        result
                    };
                    let mut hook = install();
                    if hook.is_null() {
                        let _ = ready.send(Err(std::io::Error::last_os_error()));
                        return;
                    }
                    let timer = SetTimer(null_mut(), 0, TICK_MS, None);
                    let physical = || modifier_bits(|k| GetAsyncKeyState(k.into()) < 0);
                    let mut watch = Watch {
                        previous: physical(),
                        missing: 0,
                    };
                    let mut lost = false;
                    current_id.store(GetCurrentThreadId(), Release);
                    let _ = ready.send(Ok(()));
                    if !stop_flag.load(Acquire) {
                        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                            #[cfg(test)]
                            if msg.message == WM_APP + 2 {
                                assert_ne!(UnhookWindowsHookEx(hook), 0);
                                let _ = events_for_test.send("removed");
                            }
                            if msg.message == WM_TIMER {
                                report_callback_error(hook_log);
                                let actual = physical();
                                let known = STATE.with(|s| {
                                    let state = s.borrow();
                                    let state = state.as_ref().unwrap();
                                    modifier_bits(|k| {
                                        state.machine.down[k as usize]
                                            || state.heal[k as usize].is_some()
                                    })
                                });
                                let confirmed = watch.observe(actual, known);
                                lost |= confirmed != 0;
                                if lost {
                                    let next = install();
                                    if !next.is_null() {
                                        UnhookWindowsHookEx(hook);
                                        hook = next;
                                        lost = false;
                                        // Preserve a held chord across the outage. Feed only
                                        // confirmed missing presses, never replay a callback.
                                        STATE.with(|s| {
                                            let mut state = s.borrow_mut();
                                            let state = state.as_mut().unwrap();
                                            for (i, k) in SIDES.iter().enumerate() {
                                                if confirmed & (1 << i) != 0 {
                                                    state.feed(*k, true);
                                                }
                                            }
                                        });
                                        watch.missing = 0;
                                        hook_log("missed keyboard transition; hook reinstalled");
                                    }
                                }
                            }
                            STATE.with(|s| {
                                let mut s = s.borrow_mut();
                                let s = s.as_mut().unwrap();
                                match msg.message {
                                    WM_TIMER => s.tick(),
                                    WM_APP => s.machine.reset(),
                                    x if x == WM_APP + 1 => {
                                        s.heal[msg.wParam & 255] =
                                            Some(s.clock.elapsed().as_millis() as u64 + HEAL_MS)
                                    }
                                    _ => {}
                                }
                            })
                        }
                    }
                    KillTimer(null_mut(), timer);
                    UnhookWindowsHookEx(hook);
                });
                let _ = worker.join();
                current.store(0, Release);
                if stop.load(Acquire) {
                    break;
                }
                hook_log("keyboard hook thread exited; restarting");
                for key in keys.iter() {
                    key.store(false, Release)
                }
                let _ = tx.send("cancel");
                thread::sleep(Duration::from_millis(250));
            }
        });
        await_ready(|duration| id.recv_timeout(duration), &stopped, hook_log)?;
        thread::spawn(move || {
            for e in rx {
                if e == "mask" {
                    send_keys(&[(MASK, false), (MASK, true)]);
                } else {
                    handler(e)
                }
            }
        });
        Ok(Self { tid, held, stopped })
    }
    pub fn reset(&self) {
        unsafe {
            PostThreadMessageW(self.tid.load(Acquire), WM_APP, 0, 0);
        }
    }
    pub fn copy(&self, key: u8) {
        let down = |k: u8| self.held[k as usize].load(Acquire);
        let (seq, release) = copy_keys(key, down);
        send_keys(&seq);
        thread::sleep(Duration::from_millis(20));
        let restore = restore_keys(release, down, |k| unsafe {
            PostThreadMessageW(self.tid.load(Acquire), WM_APP + 1, k.into(), 0);
        });
        if !restore.is_empty() {
            send_keys(&restore);
        }
    }
}
fn restore_keys(
    release: Vec<u8>,
    down: impl Fn(u8) -> bool,
    mut heal: impl FnMut(u8),
) -> Vec<(u8, bool)> {
    let mut restore = vec![];
    for k in still_down(release, down) {
        heal(k);
        restore.push((k, false));
    }
    if !restore.is_empty() {
        restore.extend([(MASK, false), (MASK, true)]);
    }
    restore
}
fn still_down(keys: Vec<u8>, down: impl Fn(u8) -> bool) -> impl Iterator<Item = u8> {
    keys.into_iter().filter(move |&k| down(k))
}
#[test]
#[ignore = "requires exclusive interactive Alt+Win test desktop"]
fn watchdog_recovery() {
    assert_eq!(
        yappr_core::config::getenv("YAPPR_TEST_CHORD").unwrap(),
        "alt+win"
    );
    assert!(yappr_core::config::getenv("YAPPR_DATA_DIR").is_some());
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::keybd_event;
    let (tx, rx) = mpsc::channel();
    let hook = Hook::start(move |e| {
        let _ = tx.send(e);
    })
    .unwrap();
    let idle = std::env::var("YAPPR_WATCH_SECONDS")
        .unwrap_or("2".into())
        .parse()
        .unwrap();
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(idle)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    assert_eq!(INSTALLS.load(Relaxed), 1);
    println!("idle {idle}s, exactly one initial installation");
    for msg in [WM_APP + 2, WM_QUIT] {
        let started = Instant::now();
        let count = INSTALLS.load(Relaxed);
        let before = hook.tid.load(Acquire);
        assert_ne!(unsafe { PostThreadMessageW(before, msg, 0, 0) }, 0);
        if msg != WM_QUIT {
            assert_eq!(rx.recv_timeout(Duration::from_secs(1)).unwrap(), "removed");
            unsafe {
                keybd_event(164, 0, 0, 0);
            }
        }
        while INSTALLS.load(Relaxed) == count && started.elapsed() < Duration::from_secs(1) {
            thread::sleep(Duration::from_millis(10));
        }
        let elapsed = started.elapsed();
        if msg == WM_QUIT {
            assert_ne!(before, hook.tid.load(Acquire));
            assert_eq!(rx.recv_timeout(Duration::from_secs(1)).unwrap(), "cancel");
        }
        unsafe {
            if msg == WM_QUIT {
                keybd_event(164, 0, 0, 0);
            }
            keybd_event(91, 0, 0, 0);
            thread::sleep(Duration::from_millis(400));
            keybd_event(91, 0, 2, 0);
            keybd_event(164, 0, 2, 0);
        }
        println!("fault {msg} recovery {:?}", elapsed);
        assert!(elapsed < Duration::from_secs(1));
        for event in ["start", "stop"] {
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), event)
        }
        assert!(matches!(
            rx.recv_timeout(Duration::from_millis(250)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        assert_eq!(INSTALLS.load(Relaxed), count + 1);
        println!("message {msg} recovered, Alt+Win start/stop received");
    }
}
#[test]
fn copy_does_not_restore_released_alt() {
    let (_, keys) = copy_keys(45, |k| k == 164);
    assert_eq!(
        still_down(keys.clone(), |_| true).collect::<Vec<_>>(),
        [164]
    );
    assert_eq!(still_down(keys, |_| false).count(), 0);
}
pub(crate) fn copy_keys(key: u8, down: impl Fn(u8) -> bool) -> (Vec<(u8, bool)>, Vec<u8>) {
    let release: Vec<_> = MODS
        .into_iter()
        .filter(|&k| group(k) != 2 && down(k))
        .collect();
    let mut seq = vec![(162, false)];
    seq.extend(release.iter().map(|&k| (k, true)));
    seq.extend([(key, false), (key, true)]);
    if !down(162) {
        seq.push((162, true))
    }
    (seq, release)
}
fn hook_log(msg: &str) {
    if let Ok(root) = yappr_core::config::data_dir() {
        crate::runtime::write_source(&root, "WARNING", "hotkeys", msg)
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        self.stopped.store(true, Release);
        unsafe {
            PostThreadMessageW(self.tid.load(Acquire), WM_QUIT, 0, 0);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watchdog_requires_a_fresh_sustained_miss() {
        let mut watch = Watch {
            previous: 1,
            missing: 0,
        };
        // Already held at installation, a late callback and a quick release.
        for (physical, known) in [(1, 0), (1, 0), (3, 0), (3, 2), (7, 2), (3, 2)] {
            assert_eq!(watch.observe(physical, known), 0);
        }
        assert_eq!(watch.observe(11, 2), 0);
        assert_eq!(watch.observe(11, 2), 8);
        assert_eq!(watch.observe(11, 10), 0);
    }
    #[test]
    fn startup_errors() {
        for timeout in [true, false] {
            let stopped = AtomicBool::new(false);
            let mut message = String::new();
            assert!(await_ready(
                |limit| {
                    assert_eq!(limit, Duration::from_secs(5));
                    if timeout {
                        Err(mpsc::RecvTimeoutError::Timeout)
                    } else {
                        Ok(Err(std::io::Error::other("install failed")))
                    }
                },
                &stopped,
                |text| message = text.into()
            )
            .is_err());
            assert!(stopped.load(Acquire));
            assert!(message.starts_with("keyboard hook failed to start: "));
            assert!(timeout || message.ends_with("install failed"));
        }
    }
    #[test]
    fn repeats() {
        for win in [91, 92] {
            for ctrl in [162, 163] {
                for first in [ctrl, win] {
                    for up in [ctrl, win] {
                        let mut m = Machine::new("ctrl+win").unwrap();
                        let other = |k| if k == win { ctrl } else { win };
                        assert_eq!(m.key(first, true, 0), (false, &[][..]));
                        assert_eq!(m.key(other(first), true, 100).1, ["mask", "start"]);
                        assert!(m.key(win, true, 500).0);
                        assert_eq!(m.key(up, false, 1000).1, ["stop"]);
                        if up == ctrl {
                            assert!(m.key(win, true, 1100).0)
                        }
                        m.key(other(up), false, 1200);
                        assert!(!m.key(win, true, 1300).0);
                    }
                }
            }
        }
    }
    #[test]
    fn modifier_passthrough() {
        for extra in [160, 161, 164, 165] {
            let mut m = Machine::new("ctrl+win").unwrap();
            for k in [extra, 162, 91] {
                assert_eq!(m.key(k, true, 0), (false, &[][..]));
            }
            for k in [91, 162, extra] {
                assert_eq!(m.key(k, false, 400), (false, &[][..]));
            }
        }
        for mods in [
            &[162][..],
            &[164],
            &[162, 164, 160],
            &[162, 164, 91],
            &[162, 165],
        ] {
            for key in [88, 80, 219, 221] {
                let mut m = Machine::new("ctrl+win").unwrap();
                for &k in mods {
                    assert!(!m.key(k, true, 0).0);
                }
                assert_eq!(m.key(key, true, 100), (false, &[][..]));
                assert_eq!(m.key(key, false, 200), (false, &[][..]));
            }
        }
    }
    #[test]
    fn shortcuts() {
        assert!(Machine::new("ctrl+q").is_err());
        for (keys, want) in [
            (&[162, 91, -91][..], "mask start cancel"),
            (&[162, 91, 68, -68, -91], "mask start cancel"),
            (
                &[162, 91, 32, -32, -91, 91],
                "mask start handsfree mask stop",
            ),
            (&[164, 160, 90, -90], "mask paste_last"),
            (&[164, 162, 91], ""),
            (&[162, 164, 88, 88, -88], "read"),
            (&[163, 165, 88], "read"),
            (
                &[162, 164, 80, 80, 221, 221, 219],
                "mask read_pause mask read_faster mask read_faster mask read_slower",
            ),
            (&[162, 165, 88, 80, 219, 221], ""),
            (&[32, -32, 90, 88], ""),
        ] {
            let mut m = Machine::new("ctrl+win").unwrap();
            let mut got = vec![];
            for &k in keys {
                let (s, e) = m.key(i32::unsigned_abs(k) as u8, k > 0, 0);
                got.extend_from_slice(e);
                assert_eq!(
                    s,
                    !want.is_empty() && matches!(k.abs(), 32 | 90 | 88 | 80 | 219 | 221)
                );
            }
            assert_eq!(got.join(" "), want)
        }
    }
    #[test]
    fn copy() {
        for ctrl in [162, 163, 0] {
            let (s, r) = copy_keys(45, |k| k == 164 || k == ctrl);
            assert_eq!(r, [164]);
            assert_eq!(s[..4], [(162, false), (164, true), (45, false), (45, true)]);
            assert_eq!(s.contains(&(162, true)), ctrl != 162)
        }
    }
    #[test]
    fn alternate_and_reset() {
        let mut m = Machine::new("ctrl+shift").unwrap();
        m.key(162, true, 0);
        assert_eq!(m.key(91, true, 10).1, [] as [Event; 0]);
        m.key(91, false, 20);
        assert_eq!(m.key(160, true, 30).1, ["mask", "start"]);
        assert_eq!(m.key(160, false, 330).1, ["stop"]);
        let mut m = Machine::new("ctrl+win").unwrap();
        m.key(162, true, 0);
        m.key(91, true, 1);
        m.key(32, true, 10);
        m.key(162, false, 50);
        assert!(m.key(91, true, 90).0);
        m.key(91, false, 100);
        m.key(162, true, 500);
        assert_eq!(m.key(91, true, 501).1, ["mask", "stop"]);
        m.reset();
        assert!(m.key(91, true, 600).0);
        assert!(!m.key(91, false, 700).0);
    }
    #[test]
    fn callback_fail_open() {
        assert!(!suppress_key(0x59415052, || panic!(
            "tagged key reached callback"
        )));
        report_callback_error(|_| panic!("tagged callback failed"));
        assert!(!suppress_key(0, || panic!("fault")));
        let mut logged = false;
        report_callback_error(|msg| {
            assert!(msg.contains("key passed through"));
            logged = true
        });
        assert!(logged);
        report_callback_error(|_| panic!("duplicate log"));
    }
    #[test]
    fn copy_sequence() {
        let (seq, release) = copy_keys(45, |k| [163, 164, 160, 91].contains(&k));
        assert_eq!(
            seq,
            [
                (162, false),
                (91, true),
                (160, true),
                (164, true),
                (45, false),
                (45, true),
                (162, true)
            ]
        );
        let mut heal = vec![];
        assert_eq!(
            restore_keys(release, |k| k != 160, |k| heal.push(k)),
            [(91, false), (164, false), (232, false), (232, true)]
        );
        assert_eq!(heal, [91, 164]);
    }
    #[test]
    fn consumed_chord() {
        for handsfree in [true, false] {
            let mut m = Machine::new("ctrl+win").unwrap();
            m.key(162, true, 0);
            assert_eq!(m.key(91, true, 1).1, ["mask", "start"]);
            if handsfree {
                m.key(32, true, 10);
                m.key(32, false, 20);
                m.key(91, false, 30);
                assert_eq!(m.key(91, true, 40).1, ["mask", "stop"]);
            } else {
                assert_eq!(m.key(68, true, 10).1, ["cancel"]);
            }
            for key in [162, 91, 163, 92] {
                assert!(m.key(key, true, 50).1.is_empty());
            }
            for key in [162, 91, 163, 92] {
                assert!(m.key(key, false, 60).1.is_empty());
            }
            m.key(162, true, 70);
            assert_eq!(m.key(91, true, 80).1, ["mask", "start"]);
        }
    }
    #[test]
    fn heals_and_resyncs() {
        let (tx, rx) = mpsc::channel();
        let mut s = State {
            machine: Machine::new("ctrl+win").unwrap(),
            clock: Instant::now(),
            tx,
            held: Arc::new([const { AtomicBool::new(false) }; 256]),
            since: [0; 256],
            stale: [false; 256],
            heal: [None; 256],
        };
        assert_eq!(TICK_MS, 100);
        s.heal[164] = Some(HEAL_MS);
        s.feed(162, true);
        s.resync(149, |_| true, |_| panic!());
        let mut keys = vec![];
        s.resync(150, |k| k == 164, |seq| keys.extend_from_slice(seq));
        s.resync(299, |_| false, |_| panic!());
        s.resync(300, |_| false, |_| panic!());
        assert_eq!(keys, [(MASK, false), (MASK, true), (164, true)]);
        assert!(s.machine.down[162]);
        s.resync(400, |_| false, |_| panic!());
        assert!(!s.machine.down[162]);
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn exact_modifiers() {
        for mods in [&[162][..], &[164], &[162, 164, 160], &[162, 164, 91]] {
            let mut m = Machine::new("ctrl+win").unwrap();
            for &k in mods {
                m.key(k, true, 0);
            }
            assert_eq!(m.key(88, true, 100), (false, &[][..]));
        }
    }
}
