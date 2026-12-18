//! yappr-win: Yappr's Windows platform layer (see docs/rust-architecture.md, section "yappr-win").
//!
//! Each module is a behavioural port of the Python module named in its header.
#![cfg(windows)]

pub mod capture;
pub mod clipboard;
pub mod hotkeys;
pub mod input;
pub mod secrets;
pub mod system;
pub mod uia;

use std::sync::OnceLock;
use std::time::Instant;

/// Seconds on a process-wide monotonic clock (Python's `time.monotonic()`).
pub(crate) fn monotonic() -> f64 {
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_secs_f64()
}

pub(crate) fn sleep_s(s: f64) {
    if s > 0.0 {
        std::thread::sleep(std::time::Duration::from_secs_f64(s));
    }
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
pub(crate) mod testlock {
    //! Tests that touch the real desktop (clipboard, keyboard) run one at a time.
    pub static DESKTOP: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
}
