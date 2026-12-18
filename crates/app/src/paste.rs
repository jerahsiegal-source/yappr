use crate::hotkeys::{copy_keys, TAG};
use std::{
    ptr::null_mut,
    sync::{LazyLock, Mutex},
    thread::{self, sleep},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
fn key_inputs(keys: &[(u8, bool)]) -> Vec<INPUT> {
    keys.iter()
        .map(|&(k, up)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: k.into(),
                    dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                    dwExtraInfo: TAG,
                    ..Default::default()
                },
            },
        })
        .collect()
}
#[test]
fn injected_tag() {
    for input in key_inputs(&[(162, false), (86, false), (86, true), (162, true)]) {
        assert_eq!(unsafe { input.Anonymous.ki.dwExtraInfo }, 0x59415052);
    }
}
pub fn send_keys(keys: &[(u8, bool)]) -> bool {
    let inputs = key_inputs(keys);
    unsafe {
        SendInput(inputs.len() as _, inputs.as_ptr(), size_of::<INPUT>() as _)
            == inputs.len() as u32
    }
}
fn held(k: u8) -> bool {
    unsafe { GetAsyncKeyState(k.into()) < 0 }
}
pub fn foreground() -> usize {
    unsafe { GetForegroundWindow() as usize }
}
pub fn class(hwnd: usize) -> String {
    let mut b = [0; 256];
    let n = unsafe { GetClassNameW(hwnd as _, b.as_mut_ptr(), 256) };
    String::from_utf16_lossy(&b[..n as usize])
}
fn register(s: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(s.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr()) }
}
static PRIVACY: LazyLock<[u32; 3]> = LazyLock::new(|| {
    [
        "ExcludeClipboardContentFromMonitorProcessing",
        "CanIncludeInClipboardHistory",
        "CanUploadToCloudClipboard",
    ]
    .map(register)
});
pub type Snapshot = Vec<(u32, Vec<u8>)>;
fn partial_snapshot() {
    if let Ok(root) = yappr_core::config::data_dir() {
        crate::runtime::write_source(
            &root,
            "WARNING",
            "paste",
            "partial clipboard snapshot: time or size limit",
        );
    }
}
const MAX: usize = 32 * 1024 * 1024;
struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
fn retry<T>(
    attempts: usize,
    mut read: impl FnMut() -> Option<T>,
    mut wait: impl FnMut(Duration),
) -> Option<T> {
    for _ in 0..attempts {
        if let Some(value) = read() {
            return Some(value);
        }
        wait(Duration::from_millis(10));
    }
    None
}
fn open_with(open: impl FnMut() -> Option<()>, wait: impl FnMut(Duration)) -> Option<()> {
    retry(50, open, wait)
}
impl Clipboard {
    fn open() -> Option<Self> {
        open_with(
            || (unsafe { OpenClipboard(null_mut()) } != 0).then_some(()),
            sleep,
        )?;
        Some(Self)
    }
    fn read(&self, f: u32, max: usize) -> Option<Vec<u8>> {
        unsafe {
            if f == 0 || IsClipboardFormatAvailable(f) == 0 {
                return None;
            }
            let h = GetClipboardData(f);
            if h.is_null() {
                return None;
            }
            let n = GlobalSize(h);
            if n == 0 || n > max {
                return None;
            }
            let p = GlobalLock(h);
            if p.is_null() {
                return None;
            }
            let data = std::slice::from_raw_parts(p.cast(), n).to_vec();
            GlobalUnlock(h);
            Some(data)
        }
    }
    fn snapshot(&self, budget: usize, start: Instant) -> Snapshot {
        let mut out = vec![];
        let mut left = budget;
        for f in [13].into_iter().chain(*PRIVACY) {
            if let Some(b) = self.read(f, usize::MAX) {
                if f == 13 {
                    left = left.saturating_sub(b.len())
                }
                out.push((f, b));
            }
        }
        let mut f = 0;
        loop {
            f = unsafe { EnumClipboardFormats(f) };
            if f == 0 {
                break;
            }
            if start.elapsed() > Duration::from_millis(150) {
                partial_snapshot();
                break;
            }
            if matches!(f, 1 | 2 | 3 | 7 | 9 | 13 | 14 | 128 | 130 | 131 | 142)
                || PRIVACY.contains(&f)
            {
                continue;
            }
            if let Some(b) = self.read(f, left) {
                left -= b.len();
                out.push((f, b))
            } else if unsafe { GlobalSize(GetClipboardData(f)) } > left {
                partial_snapshot();
                break;
            }
        }
        out
    }
    fn write(&self, s: &Snapshot) -> bool {
        unsafe {
            if EmptyClipboard() == 0 {
                return false;
            }
            for (fmt, b) in s {
                let h = GlobalAlloc(GMEM_MOVEABLE, b.len().max(1));
                if h.is_null() {
                    return false;
                }
                let p = GlobalLock(h);
                if p.is_null() {
                    GlobalFree(h);
                    return false;
                }
                std::ptr::copy_nonoverlapping(b.as_ptr(), p.cast(), b.len());
                GlobalUnlock(h);
                if SetClipboardData(*fmt, h).is_null() {
                    GlobalFree(h);
                    return false;
                }
            }
            true
        }
    }
    fn text(&self) -> Option<String> {
        let data = self.read(13, usize::MAX)?;
        Some(String::from_utf16_lossy(
            &data
                .chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]]))
                .take_while(|&c| c != 0)
                .collect::<Vec<_>>(),
        ))
    }
}
fn private(text: &str) -> Snapshot {
    let mut formats: Snapshot = PRIVACY
        .iter()
        .filter(|&&f| f != 0)
        .map(|&f| (f, vec![0; 4]))
        .collect();
    formats.push((
        13,
        text.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect(),
    ));
    formats
}
pub fn get_text() -> Option<String> {
    Clipboard::open()?.text()
}
pub fn set_text(text: &str) -> bool {
    Clipboard::open().is_some_and(|c| c.write(&private(text)))
}
pub fn snapshot() -> Option<Snapshot> {
    let start = Instant::now();
    Some(Clipboard::open()?.snapshot(MAX, start))
}
pub fn restore(s: &Snapshot) -> bool {
    Clipboard::open().is_some_and(|c| c.write(s))
}
fn seq() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
static PENDING: Mutex<Option<(u32, Snapshot)>> = Mutex::new(None);
fn revert(pending: &mut Option<(u32, Snapshot)>, id: u32) {
    if pending.as_ref().is_some_and(|p| p.0 == id) {
        if let Some(c) = Clipboard::open() {
            if let Some((_, old)) = pending.take() {
                if seq() == id {
                    c.write(&old);
                }
            }
        }
    }
}
fn matches_window(target: Option<usize>, current: usize) -> bool {
    target.is_none_or(|t| t != 0 && current == t)
}
pub fn paste_text(text: &str, target: Option<usize>) -> bool {
    if text.is_empty() || target == Some(0) {
        return false;
    }
    let start = Instant::now();
    while [91, 92, 160, 161, 162, 163, 164, 165].into_iter().any(held) {
        if start.elapsed() >= Duration::from_secs(30) {
            return false;
        }
        sleep(Duration::from_millis(20))
    }
    deliver(text, target, foreground, Clipboard::open, send_keys, || {
        [91, 92, 160, 161, 162, 163, 164, 165].into_iter().any(held)
    })
}
fn deliver(
    text: &str,
    target: Option<usize>,
    mut foreground: impl FnMut() -> usize,
    open: impl Fn() -> Option<Clipboard>,
    send: impl FnOnce(&[(u8, bool)]) -> bool,
    modifiers: impl FnOnce() -> bool,
) -> bool {
    let mut pending = PENDING.lock().unwrap();
    if !matches_window(target, foreground()) {
        return false;
    }
    let start = Instant::now();
    let Some(c) = open() else {
        return false;
    };
    let old = pending
        .take()
        .filter(|p| p.0 == seq())
        .map(|p| p.1)
        .unwrap_or_else(|| c.snapshot(MAX, start));
    if !replace_or_restore(&private(text), &old, |s| c.write(s)) {
        return false;
    }
    drop(c);
    // Closing publishes synthesized formats and can advance the sequence.
    // Only adopt the published sequence if our private payload is still there.
    let published = seq();
    let ours = |c: &Clipboard, text: &str| {
        c.text().as_deref() == Some(text)
            && PRIVACY
                .iter()
                .all(|f| unsafe { IsClipboardFormatAvailable(*f) } != 0)
    };
    let Some(c) = open() else {
        // Closing published the private text. Retry restoration only while it
        // still belongs to this paste, including after a long clipboard lock.
        let text = text.to_owned();
        let recover = move || {
            if seq() != published {
                return true;
            }
            let Some(c) = Clipboard::open() else {
                return false;
            };
            seq() != published || !ours(&c, &text) || c.write(&old)
        };
        if !recover() {
            thread::spawn(move || {
                for _ in 0..4 {
                    sleep(Duration::from_millis(250));
                    let _guard = PENDING.lock().unwrap();
                    if recover() {
                        break;
                    }
                }
            });
        }
        return false;
    };
    if !ours(&c, text) {
        return false;
    }
    let id = seq();
    drop(c);
    *pending = Some((id, old));
    sleep(Duration::from_millis(30));
    if seq() != id
        || modifiers()
        || !matches_window(target, foreground())
        || !send(&[(162, false), (86, false), (86, true), (162, true)])
    {
        revert(&mut pending, id);
        return false;
    }
    thread::spawn(move || {
        sleep(Duration::from_secs(1));
        revert(&mut PENDING.lock().unwrap(), id)
    });
    true
}
fn replace_or_restore(
    new: &Snapshot,
    old: &Snapshot,
    mut write: impl FnMut(&Snapshot) -> bool,
) -> bool {
    if write(new) {
        return true;
    }
    write(old);
    false
}
fn changed(id: u32, ms: u64) -> bool {
    let start = Instant::now();
    while seq() == id {
        if start.elapsed() >= Duration::from_millis(ms) {
            return false;
        }
        sleep(Duration::from_millis(10))
    }
    true
}
fn request_copy(
    window: &str,
    mut press: impl FnMut(u8),
    mut changed: impl FnMut(u64) -> bool,
    focused: impl FnOnce() -> bool,
) -> bool {
    let terminal = matches!(
        window,
        "ConsoleWindowClass"
            | "CASCADIA_HOSTING_WINDOW_CLASS"
            | "mintty"
            | "VirtualConsoleClass"
            | "PuTTY"
            | "Alacritty"
            | "org.wezfurlong.wezterm"
    );
    press(45);
    if changed(if terminal { 600 } else { 200 }) {
        return true;
    }
    if terminal || !focused() {
        return false;
    }
    press(67);
    changed(600)
}
fn selection_text(
    read: impl FnMut() -> Option<String>,
    wait: impl FnMut(Duration),
) -> Option<String> {
    retry(10, read, wait)
}
pub fn copy_selection(hook: Option<&crate::hotkeys::Hook>) -> Option<String> {
    let mut guard = PENDING.lock().unwrap();
    let before = snapshot()?;
    let id = seq();
    let hwnd = foreground();
    let press = |k| {
        if let Some(h) = hook {
            h.copy(k)
        } else {
            send_keys(&copy_keys(k, held).0);
        }
    };
    if !request_copy(
        &class(hwnd),
        press,
        |ms| changed(id, ms),
        || foreground() == hwnd,
    ) {
        let last = last_input();
        let pid = window_pid(hwnd);
        thread::spawn(move || {
            restore_late(
                id,
                hwnd,
                pid,
                || last.is_none() || last_input() != last,
                &before,
            )
        });
        return None;
    }
    let result = selection_text(get_text, sleep);
    if let Some((token, old)) = guard.take() {
        if token == id {
            restore(&old);
        } else {
            restore(&before);
        }
    } else {
        restore(&before);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_failures() {
        let mut writes = vec![];
        let old = private("old");
        let new = private("new");
        assert!(!replace_or_restore(&new, &old, |s| {
            writes.push(s.clone());
            writes.len() > 1
        }));
        assert_eq!(writes, [new, old]);
        let mut waits = vec![];
        assert!(open_with(|| None, |d| waits.push(d)).is_none());
        assert_eq!(waits, [Duration::from_millis(10); 50]);
        let mut reads = 0;
        waits.clear();
        assert_eq!(
            selection_text(
                || {
                    reads += 1;
                    (reads == 10).then(|| "ready".to_owned())
                },
                |d| waits.push(d)
            )
            .as_deref(),
            Some("ready")
        );
        assert_eq!(waits, [Duration::from_millis(10); 9]);
        assert!(selection_text(
            || {
                reads += 1;
                None
            },
            |_| {}
        )
        .is_none());
        assert_eq!(reads, 20);
    }
    #[test]
    fn terminal_copy() {
        for name in [
            "ConsoleWindowClass",
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "mintty",
            "VirtualConsoleClass",
            "PuTTY",
            "Alacritty",
            "org.wezfurlong.wezterm",
            "Edit",
        ] {
            for success in [false, true] {
                for focused in [false, true] {
                    let mut keys = vec![];
                    let mut waits = vec![];
                    let copied = request_copy(
                        name,
                        |k| keys.push(k),
                        |ms| {
                            waits.push(ms);
                            success || waits.len() == 2
                        },
                        || focused,
                    );
                    if name != "Edit" {
                        assert_eq!(keys, [45]);
                        assert_eq!(waits, [600]);
                        assert_eq!(copied, success);
                    } else if success || !focused {
                        assert_eq!(keys, [45]);
                        assert_eq!(waits, [200]);
                        assert_eq!(copied, success);
                    } else {
                        assert_eq!(keys, [45, 67]);
                        assert_eq!(waits, [200, 600]);
                        assert!(copied);
                    }
                }
            }
        }
    }
    #[test]
    fn targets() {
        for (target, current, ok) in [
            (Some(0), 0, false),
            (Some(12), 0, false),
            (Some(12), 34, false),
            (Some(12), 12, true),
            (None, 34, true),
        ] {
            assert_eq!(matches_window(target, current), ok)
        }
    }
    #[test]
    fn roundtrip() {
        // Window stations have independent clipboards. Keep the change process-local
        // to a child running only this test, even when cargo tests run concurrently.
        if std::env::var_os("YAPPR_CLIPBOARD_CHILD").is_none() {
            let d = tempfile::tempdir().unwrap();
            assert!(std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "paste::tests::roundtrip"])
                .env("YAPPR_CLIPBOARD_CHILD", "1")
                .env("YAPPR_DATA_DIR", d.path())
                .env("YAPPR_TEST_VAULT", "YapprClipboardScratch")
                .status()
                .unwrap()
                .success());
            return;
        }
        unsafe {
            use std::ptr::null;
            use windows_sys::Win32::System::StationsAndDesktops::*;
            let name: Vec<_> = format!("YapprTest{}", std::process::id())
                .encode_utf16()
                .chain([0])
                .collect();
            let station = CreateWindowStationW(null(), 0, GENERIC_ALL, null());
            assert!(!station.is_null());
            let mut actual = [0u16; 256];
            assert_ne!(
                GetUserObjectInformationW(
                    station,
                    UOI_NAME,
                    actual.as_mut_ptr().cast(),
                    512,
                    null_mut()
                ),
                0
            );
            assert!(String::from_utf16_lossy(&actual).starts_with("Service-"));
            assert_ne!(SetProcessWindowStation(station), 0);
            let desktop = CreateDesktopW(name.as_ptr(), null(), null(), 0, GENERIC_ALL, null());
            assert!(!desktop.is_null());
            assert_ne!(SetThreadDesktop(desktop), 0);
        }
        let c = Clipboard::open().unwrap();
        let old = c.snapshot(MAX, Instant::now());
        let f = register("Yappr Test Binary");
        let data: Vec<_> = (0..=255).cycle().take(2560).collect();
        let mut s = private("keep me");
        s.push((f, data.clone()));
        // 1x1 24-bit DIB with padded BGR row, and a wide DROPFILES list.
        let mut dib = vec![0u8; 44];
        dib[0] = 40;
        dib[4] = 1;
        dib[8] = 1;
        dib[12] = 1;
        dib[14] = 24;
        dib[40..].copy_from_slice(&[33, 66, 99, 0]);
        let mut files = vec![0u8; 20];
        files[0] = 20;
        files[16] = 1;
        files.extend(
            "C:\\fixture.txt\0\0"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        let extra = [
            (8, dib),
            (15, files),
            (register("Rich Text Format"), b"{\\rtf1 test}\0".to_vec()),
            (register("HTML Format"), b"<b>test</b>\0".to_vec()),
        ];
        s.extend(extra.clone());
        assert!(c.write(&s));
        let all = c.snapshot(MAX, Instant::now());
        let timed = c.snapshot(MAX, Instant::now() - Duration::from_millis(151));
        assert!(!timed.iter().any(|p| p.0 == f));
        assert!(timed.iter().any(|p| p.0 == 13));
        assert!(
            std::fs::read_to_string(yappr_core::config::data_dir().unwrap().join("yappr.log"))
                .unwrap()
                .contains("partial clipboard snapshot")
        );
        let small = c.snapshot(1000, Instant::now());
        assert!(!small.iter().any(|p| p.0 == f));
        assert!(c.write(&private("words")));
        assert!(c.write(&all));
        assert_eq!(c.text().unwrap(), "keep me");
        assert!(c.read(f, MAX).unwrap().starts_with(&data));
        assert_eq!(all[0].0, 13);
        assert!(!all
            .iter()
            .any(|(id, _)| matches!(id, 1 | 2 | 3 | 7 | 9 | 14)));
        for (id, bytes) in extra {
            assert!(c.read(id, MAX).unwrap().starts_with(&bytes));
        }
        for format in *PRIVACY {
            assert!(c.read(format, MAX).unwrap().starts_with(&[0; 4]));
        }
        assert!(c.write(&old));
        drop(c);
        assert!(set_text("original"));
        let original = snapshot().unwrap();
        assert!(set_text("dictated"));
        let id = seq();
        let mut pending = Some((id, original.clone()));
        revert(&mut pending, id);
        assert_eq!(get_text().as_deref(), Some("original"));
        assert!(set_text("dictated"));
        let id = seq();
        pending = Some((id, original));
        assert!(set_text("new copy"));
        revert(&mut pending, id);
        assert_eq!(get_text().as_deref(), Some("new copy"));
        assert!(pending.is_none());
        assert!(!paste_text("words", Some(0)));
        assert!(!paste_text("words", Some(usize::MAX)));
        assert_eq!(get_text().as_deref(), Some("new copy"));
        assert!(!deliver(
            "words",
            Some(12),
            || 12,
            || None,
            |_| panic!(),
            || false
        ));
        assert_eq!(get_text().as_deref(), Some("new copy"));
        let first = std::cell::Cell::new(true);
        assert!(!deliver(
            "words",
            Some(12),
            || 12,
            || if first.replace(false) {
                Clipboard::open()
            } else {
                None
            },
            |_| panic!(),
            || false
        ));
        assert_eq!(get_text().as_deref(), Some("new copy"), "F12 failed reopen");
        let first = std::cell::Cell::new(true);
        assert!(!deliver(
            "words",
            Some(12),
            || 12,
            || if first.replace(false) {
                Clipboard::open()
            } else {
                assert!(set_text("newer"));
                None
            },
            |_| panic!(),
            || false
        ));
        assert_eq!(get_text().as_deref(), Some("newer"));
        assert!(set_text("new copy"));
        for external in [false, true] {
            let mut first = true;
            assert!(!deliver(
                "words",
                Some(12),
                || {
                    if std::mem::take(&mut first) {
                        12
                    } else {
                        if external {
                            assert!(set_text("external"))
                        }
                        34
                    }
                },
                Clipboard::open,
                |_| panic!(),
                || false
            ));
            assert!(PENDING.lock().unwrap().is_none());
            assert_eq!(
                get_text().as_deref(),
                Some(if external { "external" } else { "new copy" })
            );
        }
        for target in [Some(12), None] {
            assert!(deliver(
                "words",
                target,
                || 12,
                Clipboard::open,
                |keys| {
                    assert_eq!(keys, [(162, false), (86, false), (86, true), (162, true)]);
                    true
                },
                || false
            ));
        }
        revert(&mut PENDING.lock().unwrap(), seq());
        assert_eq!(get_text().as_deref(), Some("external"));
        // Two unrelated, hidden top-level windows on this isolated station.
        // The delayed owner is a sibling of the copy target, as with OLE.
        unsafe {
            let hidden = || {
                CreateWindowExW(
                    0,
                    windows_sys::w!("STATIC"),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    std::ptr::null(),
                )
            };
            let target = hidden();
            let owner = hidden();
            assert!(!target.is_null() && !owner.is_null() && owner != target);
            let before = snapshot().unwrap();
            let id = seq();
            assert_ne!(OpenClipboard(owner), 0);
            let c = Clipboard;
            assert!(c.write(&private("late")));
            drop(c);
            assert_eq!(GetClipboardOwner(), owner);
            assert_ne!(GetAncestor(owner, GA_ROOT), target);
            restore_late(
                id,
                target as usize,
                window_pid(target as usize),
                || false,
                &before,
            );
            assert_eq!(get_text().as_deref(), Some("external"));
            assert_ne!(DestroyWindow(owner), 0);
            assert_ne!(DestroyWindow(target), 0);
        }
        assert!(restore(&old));
    }
}

fn restore_late(
    id: u32,
    hwnd: usize,
    pid: u32,
    input_changed: impl FnOnce() -> bool,
    before: &Snapshot,
) {
    if changed(id, 2000) {
        let late = seq();
        sleep(Duration::from_millis(50));
        let _lock = PENDING.lock().unwrap();
        if let Some(c) = Clipboard::open() {
            if seq() == late
                && late_owner(
                    hwnd,
                    unsafe { GetAncestor(GetClipboardOwner(), GA_ROOT) } as usize,
                    pid,
                    window_pid(unsafe { GetClipboardOwner() } as usize),
                    input_changed(),
                )
            {
                c.write(before);
            }
        }
    }
}
fn window_pid(hwnd: usize) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd as _, &mut pid) };
    pid
}
fn last_input() -> Option<u32> {
    let mut input = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as _,
        dwTime: 0,
    };
    (unsafe { GetLastInputInfo(&mut input) } != 0).then_some(input.dwTime)
}
fn late_owner(hwnd: usize, root: usize, a: u32, b: u32, input: bool) -> bool {
    !input && hwnd != 0 && (hwnd == root || (a != 0 && a == b))
}
#[test]
fn fixes2_late() {
    assert!(late_owner(1, 2, 11, 11, false));
    assert!(!late_owner(1, 2, 11, 12, false));
    assert!(!late_owner(1, 1, 11, 11, true));
}
