//! A stand-in for yappr.exe in the update helper's tests (update_helper.rs). Not part of the app.
//!
//! It reads what to do from `mode.txt` next to it (swapped in and out by the helper like any app file) and where
//! the update state lives from `stub-state.txt`:
//!
//! - `--selfcheck`: exits 1 for `badcheck`, else 0. For `starts-yappr:<mutex>` it first starts a copy of itself that
//!   holds that mutex, like a Yappr opened from the Start Menu while the helper installs.
//! - started normally: `crash` exits at once, `hang` never says it's running, anything else writes its mode to
//!   ran.txt and the healthy-<nonce> marker the helper waits for.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attributes: *const std::ffi::c_void, initial_owner: i32, name: *const u16) -> *mut std::ffi::c_void;
}

// the mutex holder must outlive this process, so nothing waits for it
#[allow(clippy::zombie_processes)]
fn main() {
    let exe = std::env::current_exe().expect("exe path");
    let dir = exe.parent().expect("exe folder").to_path_buf();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--hold-mutex") {
        hold_mutex(&args[1], Path::new(&args[2]));
        return;
    }
    let mode = std::fs::read_to_string(dir.join("mode.txt")).unwrap_or_default().trim().to_string();
    let state = PathBuf::from(std::fs::read_to_string(dir.join("stub-state.txt")).expect("stub-state.txt").trim());
    if args.iter().any(|a| a == "--selfcheck") {
        if mode == "badcheck" {
            std::process::exit(1);
        }
        if let Some(name) = mode.strip_prefix("starts-yappr:") {
            let held = state.join("held.pid");
            std::process::Command::new(&exe)
                .args(["--hold-mutex", name, &held.to_string_lossy()])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("start the mutex holder");
            let t0 = Instant::now();
            while !held.exists() && t0.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        std::process::exit(0);
    }
    match mode.as_str() {
        "crash" => std::process::exit(3),
        "hang" => {
            std::fs::write(state.join("hang.pid"), std::process::id().to_string()).ok();
            std::thread::sleep(Duration::from_secs(600));
            return;
        }
        _ => {}
    }
    use std::io::Write;
    let mut ran = std::fs::OpenOptions::new().create(true).append(true).open(state.join("ran.txt")).expect("ran.txt");
    writeln!(ran, "{mode}").ok();
    let nonce = std::env::var("YAPPR_UPDATE_NONCE").unwrap_or_default();
    std::fs::write(state.join(format!("healthy-{nonce}")), "ok").ok();
}

/// Hold a named mutex for a while, as a running Yappr holds its single-instance mutex.
fn hold_mutex(name: &str, pid_file: &Path) {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
    assert!(!h.is_null(), "CreateMutexW failed");
    std::fs::write(pid_file, std::process::id().to_string()).ok();
    std::thread::sleep(Duration::from_secs(60));
}
