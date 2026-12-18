//! Global hotkeys via a Windows low-level keyboard hook (port of yappr/hotkeys.py + hotkey_host.py).
//!
//! Chord behaviour:
//! - Hold Ctrl+Win            -> dictate while held, release -> paste
//! - Ctrl+Win, then Space     -> hands-free (keeps recording after release)
//! - Ctrl+Win again           -> stop hands-free and paste
//! - Ctrl+Win + any other key -> cancelled (so Ctrl+Win+D / arrows still work normally)
//! - Alt+Shift+Z              -> paste the last result again
//! - Ctrl+Alt+X               -> read the highlighted text aloud (again: stop)
//! - Ctrl+Alt+P               -> pause / resume reading
//! - Ctrl+Alt+] / Ctrl+Alt+[  -> read faster / slower
//!
//! The decision logic is a pure state machine (`HotkeyMachine`) so it can be unit tested;
//! `KeyboardHook` wires it to Windows. In Python the hook lived in a helper process so a busy
//! interpreter could not stall it; here it is a dedicated time-critical thread that only runs the
//! state machine, so inference on other threads never delays it.
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::Mutex;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
    THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_LSHIFT: u16 = 0xA0;
pub const VK_RSHIFT: u16 = 0xA1;
pub const VK_LCONTROL: u16 = 0xA2;
pub const VK_RCONTROL: u16 = 0xA3;
pub const VK_LMENU: u16 = 0xA4;
pub const VK_RMENU: u16 = 0xA5;
pub const VK_LWIN: u16 = 0x5B;
pub const VK_RWIN: u16 = 0x5C;
pub const VK_SPACE: u16 = 0x20;
pub const VK_Z: u16 = 0x5A;
pub const VK_X: u16 = 0x58;
pub const VK_P: u16 = 0x50;
pub const VK_C: u16 = 0x43;
pub const VK_V: u16 = 0x56;
pub const VK_INSERT: u16 = 0x2D;
pub const VK_OEM_4: u16 = 0xDB; // [
pub const VK_OEM_6: u16 = 0xDD; // ]
/// Unassigned; used to stop the Start menu from opening on Win release.
pub const VK_MASK: u16 = 0xE8;
/// dwExtraInfo tag on events we inject ourselves, so the hook ignores them ("YAPR").
pub const YAPPR_TAG: usize = 0x5941_5052;

pub const CTRL: &[u16] = &[VK_CONTROL, VK_LCONTROL, VK_RCONTROL];
pub const WIN: &[u16] = &[VK_LWIN, VK_RWIN];
pub const SHIFT: &[u16] = &[VK_SHIFT, VK_LSHIFT, VK_RSHIFT];
pub const ALT: &[u16] = &[VK_MENU, VK_LMENU, VK_RMENU];
const GROUPS: [(&str, &[u16]); 4] = [("ctrl", CTRL), ("win", WIN), ("alt", ALT), ("shift", SHIFT)];

fn read_key(vk: u16) -> Option<&'static str> {
    match vk {
        VK_X => Some("read"),
        VK_P => Some("read_pause"),
        VK_OEM_6 => Some("read_faster"),
        VK_OEM_4 => Some("read_slower"),
        _ => None,
    }
}
/// Holding [ or ] keeps changing speed; X and P act once per press.
fn read_repeats(vk: u16) -> bool {
    vk == VK_OEM_6 || vk == VK_OEM_4
}
pub fn is_modifier(vk: u16) -> bool {
    CTRL.contains(&vk) || WIN.contains(&vk) || SHIFT.contains(&vk) || ALT.contains(&vk)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Idle,
    Hold,
    Handsfree,
}

pub struct HotkeyMachine {
    a: &'static [u16],
    b: &'static [u16],
    others: Vec<&'static [u16]>,
    pub down: BTreeSet<u16>,
    pub mode: Mode,
    hold_start: f64,
    chord_was: bool,
    chord_consumed: bool,
    suppressed_up: BTreeSet<u16>,
    masked_win: BTreeSet<u16>,
}

impl HotkeyMachine {
    /// Shorter taps are treated as accidental.
    pub const MIN_HOLD_S: f64 = 0.30;

    /// `chord` is two modifier names. Ctrl+Win is the product hotkey; tests may pass another pair
    /// (via YAPPR_TEST_CHORD) so they don't also trigger other dictation apps.
    pub fn new(chord: &str) -> anyhow::Result<Self> {
        let lower = chord.to_lowercase();
        let names: Vec<&str> = lower.split('+').collect();
        let group = |n: &str| GROUPS.iter().find(|(g, _)| *g == n).map(|(_, v)| *v);
        if names.len() != 2 || names.iter().any(|n| group(n).is_none()) {
            anyhow::bail!("bad chord {chord:?}");
        }
        Ok(Self {
            a: group(names[0]).unwrap(),
            b: group(names[1]).unwrap(),
            others: GROUPS
                .iter()
                .filter(|(n, _)| !names.contains(n))
                .map(|(_, g)| *g)
                .collect(),
            down: BTreeSet::new(),
            mode: Mode::Idle,
            hold_start: 0.0,
            chord_was: false,
            chord_consumed: false,
            suppressed_up: BTreeSet::new(),
            masked_win: BTreeSet::new(),
        })
    }

    fn has(&self, group: &[u16]) -> bool {
        group.iter().any(|vk| self.down.contains(vk))
    }

    pub fn chord(&self) -> bool {
        self.has(self.a) && self.has(self.b)
    }

    /// Called when the app finishes/cancels a recording on its own.
    pub fn reset(&mut self) {
        self.mode = Mode::Idle;
    }

    /// Feed one key event at the current time. Returns (suppress_event, events).
    pub fn key_now(&mut self, vk: u16, is_down: bool) -> (bool, Vec<&'static str>) {
        self.key(vk, is_down, crate::monotonic())
    }

    /// Feed one key event. Returns (suppress_event, events).
    pub fn key(&mut self, vk: u16, is_down: bool, now: f64) -> (bool, Vec<&'static str>) {
        let mut events: Vec<&'static str> = Vec::new();
        let mut suppress = false;

        if is_modifier(vk) {
            if is_down {
                // Win auto-repeat can undo the Start-menu mask, even after Ctrl
                // comes up. Pass the original down and the real up to Windows.
                if self.masked_win.contains(&vk) {
                    return (true, events);
                }
                self.down.insert(vk);
            } else {
                self.down.remove(&vk);
                self.masked_win.remove(&vk);
            }
            let chord = self.chord();
            if chord && !self.chord_was {
                if self.mode == Mode::Idle
                    && !self.chord_consumed
                    && !self.others.iter().any(|g| self.has(g))
                {
                    self.mode = Mode::Hold;
                    self.hold_start = now;
                    events.extend(["mask", "start"]);
                } else if self.mode == Mode::Handsfree {
                    self.mode = Mode::Idle;
                    self.chord_consumed = true;
                    events.extend(["mask", "stop"]);
                }
                if events.contains(&"mask") {
                    let wins: Vec<u16> = self
                        .down
                        .iter()
                        .copied()
                        .filter(|v| WIN.contains(v))
                        .collect();
                    self.masked_win.extend(wins);
                }
            } else if !chord && self.chord_was {
                if self.mode == Mode::Hold {
                    self.mode = Mode::Idle;
                    events.push(if now - self.hold_start < Self::MIN_HOLD_S {
                        "cancel"
                    } else {
                        "stop"
                    });
                }
                self.chord_consumed = false;
            }
            self.chord_was = chord;
            return (false, events);
        }

        // non-modifier key
        if !is_down {
            if self.suppressed_up.remove(&vk) {
                return (true, events);
            }
            return (false, events);
        }

        if self.chord() {
            if vk == VK_SPACE && matches!(self.mode, Mode::Hold | Mode::Handsfree) {
                if self.mode == Mode::Hold {
                    self.mode = Mode::Handsfree;
                    events.push("handsfree");
                }
                self.suppressed_up.insert(vk);
                return (true, events);
            }
            if self.mode == Mode::Hold {
                // Ctrl+Win+<other>: a Windows shortcut, not dictation.
                self.mode = Mode::Idle;
                self.chord_consumed = true;
                events.push("cancel");
            }
            return (false, events);
        }

        // AltGr arrives as LCtrl+RAlt: on many layouts AltGr+X/P/[/] types a character, so leave it alone
        let left_alt = self.down.contains(&VK_MENU)
            || self.down.contains(&VK_LMENU)
            || (self.down.contains(&VK_RMENU) && self.down.contains(&VK_RCONTROL));
        if let Some(name) = read_key(vk) {
            if self.has(CTRL) && left_alt && !self.has(WIN) && !self.has(SHIFT) {
                let repeat = self.suppressed_up.contains(&vk); // key auto-repeat while held
                self.suppressed_up.insert(vk);
                if !repeat || read_repeats(vk) {
                    if vk != VK_X {
                        // with the key swallowed, apps would see a bare Ctrl+Alt tap (Office/ONLYOFFICE then
                        // show key tips and eat the next shortcut). X is masked by the app: when it starts a
                        // read, the copy keys do that job, and a mask tap would clear a terminal's selection.
                        events.push("mask");
                    }
                    events.push(name);
                }
                return (true, events);
            }
        }

        if vk == VK_Z && self.has(ALT) && self.has(SHIFT) && !self.has(CTRL) && !self.has(WIN) {
            self.suppressed_up.insert(vk);
            // mask: with Z swallowed, Windows would see a bare Alt+Shift tap and switch keyboard layout
            events.extend(["mask", "paste_last"]);
            suppress = true;
        }
        (suppress, events)
    }
}

// ---------------------------------------------------------------- Windows glue

type SendFn = Arc<dyn Fn(&[(u16, bool)]) + Send + Sync>;
type SleepFn = Arc<dyn Fn(f64) + Send + Sync>;

struct State {
    machine: HotkeyMachine,
    down_at: HashMap<u16, f64>,
    /// Modifiers we pressed back down after a copy.
    repressed: HashMap<u16, f64>,
}

struct Inner {
    state: Mutex<State>,
    on_event: Box<dyn Fn(&str) + Send + Sync>,
    events: Sender<Option<&'static str>>,
    events_rx: Receiver<Option<&'static str>>,
    thread_id: AtomicU32,
    stopping: AtomicBool,
    send_keys: SendFn,
    sleep: Mutex<SleepFn>,
    key_state: fn(i32) -> i16,
}

impl Inner {
    fn feed(&self, vk: u16, is_down: bool) -> bool {
        let (suppress, events) = {
            let mut st = self.state.lock();
            if is_down {
                st.down_at.entry(vk).or_insert_with(crate::monotonic);
            } else {
                st.down_at.remove(&vk);
            }
            st.machine.key_now(vk, is_down)
        };
        for e in events {
            let _ = self.events.send(Some(e));
        }
        suppress
    }

    /// If the user let go of a modifier just as we pressed it back down, release it for them.
    fn heal_repressed(&self, now: f64) {
        let items: Vec<(u16, f64)> = self
            .state
            .lock()
            .repressed
            .iter()
            .map(|(k, v)| (*k, *v))
            .collect();
        for (vk, t) in items {
            if self.state.lock().machine.down.contains(&vk) || now - t < 0.15 {
                continue; // still physically held (fine) or too soon to tell
            }
            self.state.lock().repressed.remove(&vk);
            if (self.key_state)(vk as i32) as u16 & 0x8000 != 0 {
                log::warn!("modifier vk {vk:#x} stuck down after copy; releasing");
                (self.send_keys)(&[(VK_MASK, false), (VK_MASK, true), (vk, true)]);
            }
        }
    }

    fn copy(&self, copy_vk: u16) {
        let down: BTreeSet<u16> = self.state.lock().machine.down.clone();
        let release: Vec<u16> = down
            .iter()
            .copied()
            .filter(|vk| ALT.contains(vk) || SHIFT.contains(vk) || WIN.contains(vk))
            .collect();
        let lctrl_held = down.contains(&VK_LCONTROL);
        // A Ctrl press goes first: it sits between the user's Alt/Win press and our release, so no
        // menu / Start menu opens. (Not the VK_MASK tap: terminals clear the selection on any key.)
        // Left Ctrl is released again unless the user is physically holding Left Ctrl themselves
        // (if they hold Right Ctrl, an injected Left Ctrl must not be left down).
        let mut seq = vec![(VK_LCONTROL, false)];
        seq.extend(release.iter().map(|&vk| (vk, true)));
        seq.extend([(copy_vk, false), (copy_vk, true)]);
        if !lctrl_held {
            seq.push((VK_LCONTROL, true));
        }
        (self.send_keys)(&seq);
        let sleep = self.sleep.lock().clone();
        sleep(0.02);
        let still: Vec<u16> = {
            let mut st = self.state.lock();
            let still: Vec<u16> = release
                .iter()
                .copied()
                .filter(|vk| st.machine.down.contains(vk))
                .collect();
            let now = crate::monotonic();
            for &vk in &still {
                st.repressed.insert(vk, now);
            }
            still
        };
        if !still.is_empty() {
            // the mask tap stops the later real Alt/Win release from opening a menu
            let mut seq: Vec<(u16, bool)> = still.iter().map(|&vk| (vk, false)).collect();
            seq.extend([(VK_MASK, false), (VK_MASK, true)]);
            (self.send_keys)(&seq);
        }
    }

    fn resync_loop(&self) {
        let mut stale: HashMap<u16, u32> = HashMap::new();
        while !self.stopping.load(Ordering::SeqCst) {
            crate::sleep_s(0.1);
            let now = crate::monotonic();
            self.heal_repressed(now);
            let (down, down_at): (Vec<u16>, HashMap<u16, f64>) = {
                let st = self.state.lock();
                (
                    st.machine.down.iter().copied().collect(),
                    st.down_at.clone(),
                )
            };
            for vk in down {
                if now - down_at.get(&vk).copied().unwrap_or(now) < 0.3 {
                    continue;
                }
                if (self.key_state)(vk as i32) as u16 & 0x8000 != 0 {
                    stale.remove(&vk);
                    continue;
                }
                let n = stale.entry(vk).or_insert(0);
                *n += 1;
                if *n >= 2 {
                    // up for two checks in a row: we missed the key-up
                    stale.remove(&vk);
                    log::warn!("missed key-up for vk {vk:#x}; resyncing");
                    self.feed(vk, false);
                }
            }
        }
    }

    /// Sends mask taps at once and passes everything else on, in order, to a thread of its own: a handler that takes
    /// a while (a microphone slow to open) must not delay a mask, or the Start menu opens.
    fn dispatch_loop(self: &Arc<Self>) {
        let (tx, rx) = unbounded::<&'static str>();
        let me = self.clone();
        let handlers = std::thread::Builder::new().name("hotkey-events".into()).spawn(move || {
            while let Ok(e) = rx.recv() {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (me.on_event)(e))).is_err() {
                    log::error!("hotkey handler for {e} panicked");
                }
            }
        });
        while let Ok(Some(e)) = self.events_rx.recv() {
            if e == "mask" {
                (self.send_keys)(&[(VK_MASK, false), (VK_MASK, true)]);
            } else {
                let _ = tx.send(e);
            }
        }
        drop(tx);
        if let Ok(h) = handlers {
            let _ = h.join();
        }
    }
}

thread_local! {
    // The hook procedure runs on the hook thread; it finds its state here.
    static HOOK_INNER: RefCell<Option<Arc<Inner>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn hook_proc(n_code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if n_code == 0 {
        let kb = &*(l_param.0 as *const KBDLLHOOKSTRUCT);
        if kb.dwExtraInfo != YAPPR_TAG {
            let is_down = w_param.0 as u32 == WM_KEYDOWN || w_param.0 as u32 == WM_SYSKEYDOWN;
            let suppress = HOOK_INNER.with(|h| {
                h.borrow().as_ref().map(|inner| {
                    // never let a panic kill keyboard input
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        inner.feed(kb.vkCode as u16, is_down)
                    }))
                    .unwrap_or(false)
                })
            });
            if suppress == Some(true) {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, n_code, w_param, l_param)
}

/// Runs the low-level hook on its own thread; delivers events on a worker thread.
///
/// A resync thread checks the real key state every 100 ms, so a key-up that Windows never
/// delivered to the hook (it skips slow hooks) can't leave a chord "stuck".
pub struct KeyboardHook {
    inner: Arc<Inner>,
}

impl KeyboardHook {
    /// Chord from `YAPPR_TEST_CHORD` (default ctrl+win).
    pub fn new(on_event: impl Fn(&str) + Send + Sync + 'static) -> anyhow::Result<Self> {
        let chord =
            yappr_core::config::getenv("YAPPR_TEST_CHORD").unwrap_or_else(|| "ctrl+win".into());
        Self::with_chord(&chord, on_event)
    }

    pub fn with_chord(
        chord: &str,
        on_event: impl Fn(&str) + Send + Sync + 'static,
    ) -> anyhow::Result<Self> {
        Self::build(
            chord,
            Box::new(on_event),
            Arc::new(crate::input::send_keys),
            crate::input::async_key_state,
        )
    }

    fn build(
        chord: &str,
        on_event: Box<dyn Fn(&str) + Send + Sync>,
        send_keys: SendFn,
        key_state: fn(i32) -> i16,
    ) -> anyhow::Result<Self> {
        let (tx, rx) = unbounded();
        Ok(Self {
            inner: Arc::new(Inner {
                state: Mutex::new(State {
                    machine: HotkeyMachine::new(chord)?,
                    down_at: HashMap::new(),
                    repressed: HashMap::new(),
                }),
                on_event,
                events: tx,
                events_rx: rx,
                thread_id: AtomicU32::new(0),
                stopping: AtomicBool::new(false),
                send_keys,
                sleep: Mutex::new(Arc::new(crate::sleep_s)),
                key_state,
            }),
        })
    }

    /// Start the hook, dispatch and resync threads. Fails if the hook can't be installed within 5 s.
    pub fn start(&self) -> anyhow::Result<()> {
        let inner = self.inner.clone();
        std::thread::Builder::new()
            .name("hotkey-dispatch".into())
            .spawn(move || inner.dispatch_loop())?;
        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<(), String>>(1);
        let inner = self.inner.clone();
        std::thread::Builder::new()
            .name("keyboard-hook".into())
            .spawn(move || unsafe {
                // Windows drops hooks that answer slowly: this thread must win the CPU over inference.
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
                inner
                    .thread_id
                    .store(GetCurrentThreadId(), Ordering::SeqCst);
                HOOK_INNER.with(|h| *h.borrow_mut() = Some(inner.clone()));
                let module = GetModuleHandleW(None).ok().map(|m| m.into());
                let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module, 0);
                let _ = ready_tx.send(hook.as_ref().map(|_| ()).map_err(|e| e.to_string()));
                if let Err(e) = &hook {
                    log::error!("SetWindowsHookEx failed: {e}");
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
                if let Ok(h) = hook {
                    let _ = UnhookWindowsHookEx(h);
                }
                HOOK_INNER.with(|h| *h.borrow_mut() = None);
            })?;
        let inner = self.inner.clone();
        std::thread::Builder::new()
            .name("hotkey-resync".into())
            .spawn(move || {
                unsafe {
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
                }
                inner.resync_loop()
            })?;
        match ready_rx.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => anyhow::bail!("keyboard hook did not start: {e}"),
            Err(_) => anyhow::bail!("keyboard hook did not start"),
        }
    }

    pub fn stop(&self) {
        self.inner.stopping.store(true, Ordering::SeqCst);
        let tid = self.inner.thread_id.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        let _ = self.inner.events.send(None);
    }

    pub fn reset(&self) {
        self.inner.state.lock().machine.reset();
    }

    /// Press Ctrl+<copy_vk> for the focused app while the user may still hold Ctrl+Alt.
    ///
    /// Alt/Shift/Win are released for the app (else it would see Ctrl+Alt+C), then pressed back
    /// down if the user is still physically holding them, so the next tap of X/P/]/[ is still
    /// Ctrl+Alt+<key> and never reaches the app as Ctrl+X (cut) or Ctrl+P (print).
    pub fn copy(&self, copy_vk: u16) {
        self.inner.copy(copy_vk)
    }

    /// The chord's current mode (for diagnostics and tests).
    pub fn mode(&self) -> Mode {
        self.inner.state.lock().machine.mode
    }
}

impl Drop for KeyboardHook {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests;
