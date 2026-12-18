//! Small Windows helpers used by the app crate itself (the bulk of the platform layer is yappr-win).
use std::path::PathBuf;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, SetCurrentProcessExplicitAppUserModelID, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS,
    SIGDN_FILESYSPATH,
};

/// Groups Yappr's windows under one taskbar icon.
pub const APP_ID: &str = "Yappr.Dictation";

pub fn set_app_id() {
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID));
    }
}

pub fn env_nonempty(name: &str) -> Option<String> {
    yappr_core::config::getenv(name)
}

/// The Windows folder picker, owned by `owner` (0 = none). None if cancelled.
pub fn pick_folder(owner: isize) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dlg.GetOptions().ok()?;
        dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let parent = if owner != 0 { Some(HWND(owner as _)) } else { None };
        dlg.Show(parent).ok()?;
        let item = dlg.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = PCWSTR(p.0).to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

/// DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: the child outlives us and has no console.
pub const DETACHED: u32 = 0x0000_0008 | 0x0000_0200;

/// Start `exe args` on its own (no console, not tied to this process).
pub fn spawn_detached(exe: &std::path::Path, args: &[String], cwd: &std::path::Path, env: &[(&str, &str)]) -> anyhow::Result<u32> {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(exe);
    c.args(args).current_dir(cwd).creation_flags(DETACHED);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    for (k, v) in env {
        c.env(k, v);
    }
    Ok(c.spawn()?.id())
}

/// Wait up to `ms` for process `pid` to exit. True if it exited (or was already gone).
pub fn wait_process(pid: u32, ms: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let r = WaitForSingleObject(h, ms);
        let _ = CloseHandle(h);
        r == WAIT_OBJECT_0
    }
}

/// Is a named mutex held by some process (a Yappr is running)?
pub fn mutex_exists(name: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(name)) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(_) => false,
        }
    }
}

/// For command-line modes of this windowed exe: print into the console that started it, if any.
pub fn attach_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
