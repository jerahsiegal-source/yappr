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
pub fn send_keys(keys: &[(u8, bool)]) -> bool {
    let inputs: Vec<_> = keys
        .iter()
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
        .collect();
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
        crate::runtime::write_log(&root, "partial clipboard snapshot: time or size limit");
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
impl Clipboard {
    fn open() -> Option<Self> {
        for _ in 0..50 {
            if unsafe { OpenClipboard(null_mut()) } != 0 {
                return Some(Self);
            }
            sleep(Duration::from_millis(10))
        }
        None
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
    if !c.write(&private(text)) {
        c.write(&old);
        return false;
    }
    drop(c);
    // Closing publishes synthesized formats and can advance the sequence.
    // Only adopt the published sequence if our private payload is still there.
    let Some(c) = open() else {
        return false;
    };
    if c.text().as_deref() != Some(text)
        || !PRIVACY
            .iter()
            .all(|f| unsafe { IsClipboardFormatAvailable(*f) } != 0)
    {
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
pub fn copy_selection(hook: Option<&crate::hotkeys::Hook>) -> Option<String> {
    let mut guard = PENDING.lock().unwrap();
    let before = snapshot()?;
    let id = seq();
    let hwnd = foreground();
    let terminal = matches!(
        class(hwnd).as_str(),
        "ConsoleWindowClass"
            | "CASCADIA_HOSTING_WINDOW_CLASS"
            | "mintty"
            | "VirtualConsoleClass"
            | "PuTTY"
            | "Alacritty"
            | "org.wezfurlong.wezterm"
    );
    let press = |k| {
        if let Some(h) = hook {
            h.copy(k)
        } else {
            send_keys(&copy_keys(k, held).0);
        }
    };
    press(45);
    let mut copied = changed(id, if terminal { 600 } else { 200 });
    if !copied && !terminal && foreground() == hwnd {
        press(67);
        copied = changed(id, 600)
    }
    if !copied {
        thread::spawn(move || {
            if changed(id, 2000) {
                let late = seq();
                sleep(Duration::from_millis(50));
                let _lock = PENDING.lock().unwrap();
                if let Some(c) = Clipboard::open() {
                    if seq() == late
                        && unsafe { GetAncestor(GetClipboardOwner(), GA_ROOT) } as usize == hwnd
                    {
                        c.write(&before);
                    }
                }
            }
        });
        return None;
    }
    let mut result = None;
    for _ in 0..10 {
        result = get_text();
        if result.is_some() {
            break;
        }
        sleep(Duration::from_millis(10))
    }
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
            assert!(std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "paste::tests::roundtrip"])
                .env("YAPPR_CLIPBOARD_CHILD", "1")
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
        assert!(c.write(&s));
        let all = c.snapshot(MAX, Instant::now());
        let small = c.snapshot(1000, Instant::now());
        assert!(!small.iter().any(|p| p.0 == f));
        assert!(c.write(&private("words")));
        assert!(c.write(&all));
        assert_eq!(c.text().unwrap(), "keep me");
        assert!(c.read(f, MAX).unwrap().starts_with(&data));
        assert!(c.read(PRIVACY[0], MAX).is_some());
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
        assert!(restore(&old));
    }
}
