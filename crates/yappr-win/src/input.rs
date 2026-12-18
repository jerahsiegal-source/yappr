//! Synthetic keystrokes and foreground-window queries (port of the input half of yappr/paste.py).
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

pub use crate::hotkeys::{
    VK_C, VK_CONTROL, VK_INSERT, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MASK, VK_MENU,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_V, VK_Z, YAPPR_TAG,
};

pub const HELD_MODIFIERS: [u16; 8] = [
    VK_LWIN,
    VK_RWIN,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LSHIFT,
    VK_RSHIFT,
];

fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: YAPPR_TAG,
            },
        },
    }
}

/// Inject key events, each `(vk, up)`, tagged with `YAPPR_TAG` so our own hook ignores them.
pub fn send_keys(seq: &[(u16, bool)]) {
    if seq.is_empty() {
        return;
    }
    let inputs: Vec<INPUT> = seq.iter().map(|&(vk, up)| key_input(vk, up)).collect();
    let n = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if n as usize != seq.len() {
        log::warn!(
            "SendInput sent {}/{} (err {:?})",
            n,
            seq.len(),
            windows::core::Error::from_win32().code()
        );
    }
}

pub fn tap_key(vk: u16) {
    send_keys(&[(vk, false), (vk, true)]);
}

/// True if the key is down according to `GetAsyncKeyState` (high bit).
pub fn key_down(vk: u16) -> bool {
    (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0
}

pub(crate) fn async_key_state(vk: i32) -> i16 {
    unsafe { GetAsyncKeyState(vk) }
}

/// Wait until no Ctrl/Win/Alt/Shift key is held; false after `timeout_s`.
pub fn wait_modifiers_released(timeout_s: f64) -> bool {
    let end = crate::monotonic() + timeout_s;
    while crate::monotonic() < end {
        if !HELD_MODIFIERS.iter().any(|&vk| key_down(vk)) {
            return true;
        }
        crate::sleep_s(0.02);
    }
    false
}

/// The active top-level window, or zero while Windows is changing focus.
pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

pub fn window_class(hwnd: isize, max: usize) -> String {
    let mut buf = vec![0u16; max];
    let n = unsafe { GetClassNameW(HWND(hwnd as *mut _), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn foreground_class() -> String {
    window_class(foreground_window(), 256)
}
