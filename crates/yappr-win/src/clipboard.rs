//! Clipboard snapshot/restore, focus-safe paste and copy-the-selection (port of yappr/paste.py).
use std::sync::{Arc, OnceLock};

use parking_lot::{Mutex, MutexGuard};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

use crate::input::{
    self, VK_C, VK_INSERT, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RMENU, VK_RSHIFT, VK_RWIN,
    VK_V,
};

pub const CF_UNICODETEXT: u32 = 13;
/// Formats whose data is a GDI handle rather than memory can't be copied this way; Windows
/// re-creates CF_BITMAP etc. from CF_DIB, so skipping them loses nothing in practice.
const GDI_FORMATS: [u32; 8] = [2, 3, 9, 14, 0x80, 0x82, 0x83, 0x8E];
/// CF_TEXT / CF_OEMTEXT are synthesized from CF_UNICODETEXT.
const SYNTH_FORMATS: [u32; 2] = [1, 7];
pub const SNAPSHOT_BUDGET_BYTES: usize = 32 * 1024 * 1024;
/// Never hold up a paste for long: apps render some formats lazily. The budget is checked between
/// formats, so one slow format (e.g. a huge Excel range rendered on demand) can still overrun it once.
pub const SNAPSHOT_BUDGET_S: f64 = 0.15;
/// Terminals: Ctrl+C can interrupt the running program, so only Ctrl+Insert is used there.
pub const TERMINAL_CLASSES: [&str; 7] = [
    "ConsoleWindowClass",
    "CASCADIA_HOSTING_WINDOW_CLASS",
    "mintty",
    "VirtualConsoleClass",
    "PuTTY",
    "Alacritty",
    "org.wezfurlong.wezterm",
];

/// A clipboard snapshot: `(format, bytes)` pairs.
pub type ClipSnapshot = Vec<(u32, Vec<u8>)>;

pub fn register_format(name: &str) -> u32 {
    let w = crate::wide(name);
    unsafe { RegisterClipboardFormatW(PCWSTR(w.as_ptr())) }
}

/// "Don't keep in clipboard history / cloud clipboard": set on our dictations.
pub fn exclude_format() -> u32 {
    static F: OnceLock<u32> = OnceLock::new();
    *F.get_or_init(|| register_format("ExcludeClipboardContentFromMonitorProcessing"))
}

fn privacy_formats() -> &'static [u32; 3] {
    static F: OnceLock<[u32; 3]> = OnceLock::new();
    F.get_or_init(|| {
        [
            register_format("ExcludeClipboardContentFromMonitorProcessing"),
            register_format("CanIncludeInClipboardHistory"),
            register_format("CanUploadToCloudClipboard"),
        ]
    })
}

fn available(fmt: u32) -> bool {
    unsafe { IsClipboardFormatAvailable(fmt) }.is_ok()
}

/// Open the clipboard, retrying for up to ~0.5 s (another app may hold it).
pub(crate) fn open_clipboard() -> bool {
    for _ in 0..50 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return true;
        }
        crate::sleep_s(0.01);
    }
    false
}

pub(crate) fn close_clipboard() {
    unsafe {
        let _ = CloseClipboard();
    }
}

pub(crate) fn empty_clipboard() {
    unsafe {
        let _ = EmptyClipboard();
    }
}

pub fn get_clipboard_text() -> Option<String> {
    if !available(CF_UNICODETEXT) || !open_clipboard() {
        return None;
    }
    let out = (|| unsafe {
        let h = GetClipboardData(CF_UNICODETEXT).ok()?;
        if h.is_invalid() {
            return None;
        }
        let g = HGLOBAL(h.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return None;
        }
        let cap = GlobalSize(g) / 2;
        let mut n = 0;
        while n < cap && *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        let _ = GlobalUnlock(g);
        Some(s)
    })();
    close_clipboard();
    out
}

/// Movable global memory holding `data`, or None if Windows can't allocate it.
pub(crate) fn alloc_bytes(data: &[u8]) -> Option<HGLOBAL> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)).ok()?;
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return None;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(h);
        Some(h)
    }
}

fn text_bytes(text: &str) -> Vec<u8> {
    // UTF-16LE including the terminating NUL
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|u| u.to_le_bytes())
        .collect()
}

/// Hand `h` to the clipboard (which then owns it); frees it if Windows refuses.
pub(crate) fn put(fmt: u32, h: HGLOBAL) -> bool {
    match unsafe { SetClipboardData(fmt, Some(HANDLE(h.0))) } {
        Ok(_) => true,
        Err(_) => {
            unsafe {
                let _ = GlobalFree(Some(h));
            }
            false
        }
    }
}

pub fn set_clipboard_text(text: &str, private: bool) -> bool {
    if !open_clipboard() {
        return false;
    }
    let ok = (|| {
        empty_clipboard();
        let Some(h) = alloc_bytes(&text_bytes(text)) else {
            return false;
        };
        put(CF_UNICODETEXT, h);
        let ex = exclude_format();
        if private && ex != 0 {
            if let Some(h) = alloc_bytes(&[0, 0, 0, 0]) {
                put(ex, h);
            }
        }
        true
    })();
    close_clipboard();
    ok
}

fn read_format(fmt: u32) -> Option<Vec<u8>> {
    unsafe {
        let h = GetClipboardData(fmt).ok()?;
        if h.is_invalid() {
            return None;
        }
        let g = HGLOBAL(h.0);
        let size = GlobalSize(g);
        if size == 0 {
            return None;
        }
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p, size).to_vec();
        let _ = GlobalUnlock(g);
        Some(v)
    }
}

/// Copy the clipboard's memory-based formats (text first, then the rest while time/size allow).
///
/// Keeps privacy markers such as "ExcludeClipboardContentFromMonitorProcessing" (set by password
/// managers), so restored content stays out of clipboard history. None if the clipboard
/// couldn't be opened.
pub fn snapshot_clipboard_with(budget_s: f64, budget_bytes: usize) -> Option<ClipSnapshot> {
    let t0 = crate::monotonic();
    if !open_clipboard() {
        return None;
    }
    let pf = privacy_formats();
    let mut out: ClipSnapshot = Vec::new();
    let (mut total, mut partial) = (0usize, false);
    {
        let text = if available(CF_UNICODETEXT) {
            read_format(CF_UNICODETEXT)
        } else {
            None
        };
        if let Some(text) = text {
            // plain text always survives, whatever else happens
            total += text.len();
            out.push((CF_UNICODETEXT, text));
        }
        for &f in pf {
            // tiny, and must survive with the text (password managers)
            if f != 0 && available(f) {
                if let Some(d) = read_format(f) {
                    out.push((f, d));
                }
            }
        }
        let mut fmt = unsafe { EnumClipboardFormats(0) };
        while fmt != 0 {
            if !GDI_FORMATS.contains(&fmt)
                && !SYNTH_FORMATS.contains(&fmt)
                && fmt != CF_UNICODETEXT
                && !pf.contains(&fmt)
            {
                if crate::monotonic() - t0 > budget_s || total > budget_bytes {
                    partial = true;
                    break;
                }
                if let Some(d) = read_format(fmt) {
                    total += d.len();
                    if total > budget_bytes {
                        partial = true;
                        break;
                    }
                    out.push((fmt, d));
                }
            }
            fmt = unsafe { EnumClipboardFormats(fmt) };
        }
    }
    close_clipboard();
    let dt = crate::monotonic() - t0;
    if partial || dt > 0.05 {
        log::info!(
            "clipboard snapshot: {} formats, {:.1} MB, {:.0} ms{}",
            out.len(),
            total as f64 / 1e6,
            dt * 1000.0,
            if partial {
                " (partial: kept text and what fit)"
            } else {
                ""
            }
        );
    }
    Some(out)
}

pub fn snapshot_clipboard() -> Option<ClipSnapshot> {
    snapshot_clipboard_with(SNAPSHOT_BUDGET_S, SNAPSHOT_BUDGET_BYTES)
}

pub fn restore_clipboard(snap: &[(u32, Vec<u8>)]) -> bool {
    if !open_clipboard() {
        return false;
    }
    empty_clipboard();
    for (fmt, data) in snap {
        if let Some(h) = alloc_bytes(data) {
            put(*fmt, h);
        }
    }
    close_clipboard();
    true
}

pub fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

// ---------------------------------------------------------------- paste

/// Everything `paste_text` touches on the desktop, so tests can use a fake.
pub(crate) trait Desktop: Send + Sync + 'static {
    fn wait_modifiers_released(&self, timeout_s: f64) -> bool;
    fn snapshot_clipboard(&self) -> Option<ClipSnapshot>;
    fn set_clipboard_text(&self, text: &str) -> bool;
    fn get_clipboard_text(&self) -> Option<String>;
    fn restore_clipboard(&self, snap: &ClipSnapshot) -> bool;
    fn send_keys(&self, seq: &[(u16, bool)]);
    fn foreground_window(&self) -> isize;
    fn sleep(&self, s: f64) {
        crate::sleep_s(s)
    }
    /// Run the delayed clipboard restore (a thread in real use).
    fn spawn(&self, f: Box<dyn FnOnce() + Send>) {
        let _ = std::thread::Builder::new()
            .name("clipboard-restore".into())
            .spawn(f);
    }
}

pub(crate) struct RealDesktop;
impl Desktop for RealDesktop {
    fn wait_modifiers_released(&self, t: f64) -> bool {
        input::wait_modifiers_released(t)
    }
    fn snapshot_clipboard(&self) -> Option<ClipSnapshot> {
        snapshot_clipboard()
    }
    fn set_clipboard_text(&self, text: &str) -> bool {
        set_clipboard_text(text, true)
    }
    fn get_clipboard_text(&self) -> Option<String> {
        get_clipboard_text()
    }
    fn restore_clipboard(&self, snap: &ClipSnapshot) -> bool {
        restore_clipboard(snap)
    }
    fn send_keys(&self, seq: &[(u16, bool)]) {
        input::send_keys(seq)
    }
    fn foreground_window(&self) -> isize {
        input::foreground_window()
    }
}

#[derive(Default)]
pub(crate) struct Pending {
    pub token: u64,
    /// A restore that hasn't happened yet.
    pub snapshot: Option<ClipSnapshot>,
}

pub(crate) struct Paster<D: Desktop> {
    pub d: Arc<D>,
    pub lock: Arc<Mutex<Pending>>,
}

/// Called with the paste lock held. Keep anything the user has copied since.
fn restore_if_unchanged<D: Desktop>(d: &D, p: &mut MutexGuard<'_, Pending>, text: &str) {
    let snap = p.snapshot.take();
    if let Some(snap) = snap {
        if d.get_clipboard_text().as_deref() == Some(text) {
            d.restore_clipboard(&snap);
        }
    }
}

impl<D: Desktop> Paster<D> {
    pub fn new(d: D) -> Self {
        Self {
            d: Arc::new(d),
            lock: Arc::new(Mutex::new(Pending::default())),
        }
    }

    pub fn paste_text(
        &self,
        text: &str,
        restore_after: f64,
        max_wait: f64,
        target: Option<isize>,
    ) -> bool {
        if text.is_empty() || target == Some(0) {
            return false;
        }
        let d = &*self.d;
        if !d.wait_modifiers_released(max_wait) {
            log::warn!("modifier keys held too long; not pasting (Alt+Shift+Z pastes it)");
            return false;
        }
        let token;
        {
            let mut p = self.lock.lock();
            if let Some(t) = target {
                if d.foreground_window() != t {
                    return false;
                }
            }
            p.token += 1;
            token = p.token;
            // back-to-back pastes: keep the user's original clipboard, not our previous dictation
            let previous = match p.snapshot.take() {
                Some(s) => Some(s),
                None => d.snapshot_clipboard(),
            };
            let Some(previous) = previous else {
                return false; // can't put the clipboard back if we have to cancel
            };
            if !d.set_clipboard_text(text) {
                log::error!("could not put the dictation on the clipboard");
                if !previous.is_empty() {
                    d.restore_clipboard(&previous); // don't leave the user's clipboard empty
                }
                p.snapshot = None;
                return false;
            }
            p.snapshot = Some(previous);
            d.sleep(0.03);
            // Focus can move to Start/Search even while we're preparing the clipboard.
            if let Some(t) = target {
                if d.foreground_window() != t {
                    restore_if_unchanged(d, &mut p, text);
                    return false;
                }
            }
            d.send_keys(&[
                (VK_LCONTROL, false),
                (VK_V, false),
                (VK_V, true),
                (VK_LCONTROL, true),
            ]);
        }
        if restore_after > 0.0 {
            let (dd, lock, text) = (self.d.clone(), self.lock.clone(), text.to_string());
            self.d.spawn(Box::new(move || {
                dd.sleep(restore_after);
                let mut p = lock.lock();
                if p.token != token {
                    return; // a newer paste took over and will restore
                }
                restore_if_unchanged(&*dd, &mut p, &text);
            }));
        } else {
            self.lock.lock().snapshot = None;
        }
        true
    }
}

fn paster() -> &'static Paster<RealDesktop> {
    static P: OnceLock<Paster<RealDesktop>> = OnceLock::new();
    P.get_or_init(|| Paster::new(RealDesktop))
}

/// Put text on the clipboard, press Ctrl+V in the focused window, then put the old clipboard back
/// after `restore_after` seconds (if the clipboard still holds our text).
///
/// Never pastes while Ctrl/Win/Alt/Shift are still held (that would turn Ctrl+V into another
/// shortcut); waits up to `max_wait` seconds, then gives up and leaves the result for Alt+Shift+Z.
/// Automatic pastes pass the original window as `target`; an explicit Paste Last passes None.
pub fn paste_text_with(
    text: &str,
    restore_after: f64,
    max_wait: f64,
    target: Option<isize>,
) -> bool {
    paster().paste_text(text, restore_after, max_wait, target)
}

/// `paste_text_with(text, 1.0, 30.0, target)`.
pub fn paste_text(text: &str, target: Option<isize>) -> bool {
    paste_text_with(text, 1.0, 30.0, target)
}

// ---------------------------------------------------------------- read the highlighted text

/// Fallback when the hotkey hook isn't available (tools/tests): uses the logical key state.
pub fn press_copy_locally(copy_vk: u16) {
    let lctrl_held = input::key_down(VK_LCONTROL);
    let mut keys = vec![(VK_LCONTROL, false)]; // before the releases: no Alt-menu / Start menu
    for vk in [VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN] {
        if input::key_down(vk) {
            keys.push((vk, true));
        }
    }
    keys.extend([(copy_vk, false), (copy_vk, true)]);
    if !lctrl_held {
        // holding Right Ctrl: still release the Left Ctrl we pressed
        keys.push((VK_LCONTROL, true));
    }
    input::send_keys(&keys);
}

fn wait_seq(seq: u32, timeout: f64) -> bool {
    let end = crate::monotonic() + timeout;
    while clipboard_sequence() == seq {
        if crate::monotonic() >= end {
            return false;
        }
        crate::sleep_s(0.01);
    }
    true
}

/// The app may copy after we gave up: put the user's clipboard back if that happens.
fn restore_if_late_copy(seq: u32, before: Option<ClipSnapshot>, wait: f64) {
    let lock = paster().lock.clone();
    let _ = std::thread::Builder::new()
        .name("clipboard-late-copy".into())
        .spawn(move || {
            if wait_seq(seq, wait) {
                if let Some(before) = before {
                    crate::sleep_s(0.05);
                    let _g = lock.lock();
                    restore_clipboard(&before);
                }
            }
        });
}

/// Copy the highlighted text in the focused window and return it (None if nothing was highlighted).
///
/// `press(vk)` presses Ctrl+<vk> for the app; Yappr passes its keyboard hook's `copy`, which knows
/// which keys the user is physically holding and restores them afterwards. Ctrl+Insert is tried
/// first because it only ever copies (Ctrl+C interrupts programs in terminals); Ctrl+C is the
/// fallback outside terminals. The user's clipboard is put back afterwards, even if the app copies late.
pub fn copy_selection_with(
    press: Option<&dyn Fn(u16)>,
    timeout: f64,
    insert_wait: f64,
) -> Option<String> {
    let press: &dyn Fn(u16) = press.unwrap_or(&press_copy_locally);
    let _g = paster().lock.lock();
    let before = snapshot_clipboard();
    let seq = clipboard_sequence();
    let class = input::foreground_class();
    let terminal = TERMINAL_CLASSES.contains(&class.as_str());
    press(VK_INSERT);
    let mut copied = wait_seq(seq, if terminal { timeout } else { insert_wait });
    if !copied && !terminal {
        press(VK_C);
        copied = wait_seq(seq, timeout);
    }
    if !copied {
        drop(_g);
        restore_if_late_copy(seq, before, 2.0);
        return None; // nothing highlighted (the app didn't copy anything)
    }
    let mut text = None;
    for _ in 0..10 {
        // some apps announce the copy before the text is readable
        text = get_clipboard_text();
        if text.is_some() {
            break;
        }
        crate::sleep_s(0.01);
    }
    if let Some(before) = &before {
        restore_clipboard(before);
    }
    text
}

/// `copy_selection_with(press, 0.6, 0.2)`.
pub fn copy_selection(press: Option<&dyn Fn(u16)>) -> Option<String> {
    copy_selection_with(press, 0.6, 0.2)
}

#[cfg(test)]
mod tests;
