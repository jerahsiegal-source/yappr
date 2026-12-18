//! Process-level Windows glue: single instance, start with Windows (+ Murmur migration), priority,
//! DPI awareness, AppUserModelID, opening files/URLs and focusing another process's window.
//! Ports of yappr/app.py (instance_name, single_instance, focus_process_window, DPI + AppUserModelID),
//! yappr/settings_ui.py (Run key, migrate_startup) and yappr/stt.py (_set_background).
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use sha1::{Digest, Sha1};
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, HWND, LPARAM,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS,
    NORMAL_PRIORITY_CLASS,
};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwareness, PROCESS_PER_MONITOR_DPI_AWARE};
use windows::Win32::UI::Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOWNORMAL,
};

/// Groups windows under the Yappr icon on the taskbar.
pub const APP_ID: &str = "Yappr.Dictation";
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const STARTUP_VALUE: &str = "Yappr";
/// The app's old name.
pub const LEGACY_STARTUP_VALUE: &str = "Murmur";

// ---------------------------------------------------------------- single instance

/// Python's `str(Path(p).resolve())` on Windows: absolute, symlinks/junctions resolved as far as
/// the path exists, no `\\?\` prefix.
fn resolve(p: &Path) -> PathBuf {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut norm = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                norm.pop();
            }
            Component::CurDir => {}
            c => norm.push(c),
        }
    }
    // canonicalize the longest existing prefix, keep the rest as written
    let mut head = norm.clone();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(c) = std::fs::canonicalize(&head) {
            let mut out = strip_verbatim(&c);
            for t in tail.iter().rev() {
                out.push(t);
            }
            return out;
        }
        match (
            head.file_name().map(|f| f.to_os_string()),
            head.parent().map(Path::to_path_buf),
        ) {
            (Some(f), Some(parent)) => {
                tail.push(f);
                head = parent;
            }
            _ => return norm,
        }
    }
}

pub fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

/// The single-instance lock name. Also handed to the update helper, so it can tell Yappr is running.
/// Same rule as the Python app, so a Python and a Rust Yappr on the same data folder exclude each other.
pub fn instance_name() -> String {
    instance_name_for(yappr_core::config::getenv("YAPPR_DATA_DIR").as_deref())
}

pub fn instance_name_for(data_dir: Option<&str>) -> String {
    let mut name = String::from(r"Local\YapprDictation");
    if let Some(custom) = data_dir.filter(|s| !s.is_empty()) {
        // tests and scripts with their own data folder run alongside the real app
        let resolved = resolve(Path::new(custom)).to_string_lossy().to_lowercase();
        let digest = Sha1::digest(resolved.as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        name.push('-');
        name.push_str(&hex[..10]);
    }
    name
}

/// Create the named mutex `name`; false if it already existed. The handle is kept for the
/// process lifetime (released by Windows at exit).
pub fn acquire_mutex(name: &str) -> bool {
    let w = crate::wide(name);
    let h = unsafe { CreateMutexW(None, false, PCWSTR(w.as_ptr())) };
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    match h {
        Ok(h) => {
            static HANDLES: parking_lot::Mutex<Vec<usize>> = parking_lot::Mutex::new(Vec::new());
            HANDLES.lock().push(h.0 as usize); // never closed: held until the process exits
            !existed
        }
        Err(e) => {
            log::warn!("CreateMutex failed: {e}");
            !existed
        }
    }
}

/// True if this is the only Yappr (for this data folder).
pub fn single_instance() -> bool {
    static FIRST: OnceLock<bool> = OnceLock::new();
    *FIRST.get_or_init(|| acquire_mutex(&instance_name()))
}

// ---------------------------------------------------------------- start with Windows

/// The Run key, abstracted so tests never touch the real registry.
pub trait RunKey {
    fn get(&self, name: &str) -> Option<String>;
    fn set(&self, name: &str, value: &str) -> anyhow::Result<()>;
    /// Ok(false) if the value didn't exist.
    fn delete(&self, name: &str) -> anyhow::Result<bool>;
}

/// HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
pub struct HkcuRun;

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open_run(write: bool) -> Option<Key> {
    let path = crate::wide(RUN_KEY);
    let mut k = HKEY::default();
    let r = unsafe {
        if write {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE | KEY_QUERY_VALUE,
                None,
                &mut k,
                None,
            )
        } else {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                None,
                KEY_QUERY_VALUE,
                &mut k,
            )
        }
    };
    r.is_ok().then_some(Key(k))
}

impl RunKey for HkcuRun {
    fn get(&self, name: &str) -> Option<String> {
        let k = open_run(false)?;
        let n = crate::wide(name);
        let mut size = 0u32;
        unsafe { RegQueryValueExW(k.0, PCWSTR(n.as_ptr()), None, None, None, Some(&mut size)) }
            .ok()
            .ok()?;
        let mut buf = vec![0u8; size as usize + 2];
        let mut size2 = buf.len() as u32;
        unsafe {
            RegQueryValueExW(
                k.0,
                PCWSTR(n.as_ptr()),
                None,
                None,
                Some(buf.as_mut_ptr()),
                Some(&mut size2),
            )
        }
        .ok()
        .ok()?;
        let units: Vec<u16> = buf[..size2 as usize]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        Some(String::from_utf16_lossy(&units[..end]))
    }

    fn set(&self, name: &str, value: &str) -> anyhow::Result<()> {
        let k = open_run(true).ok_or_else(|| anyhow::anyhow!("can't open the Run key"))?;
        let n = crate::wide(name);
        let data: Vec<u8> = crate::wide(value)
            .iter()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        unsafe { RegSetValueExW(k.0, PCWSTR(n.as_ptr()), None, REG_SZ, Some(&data)) }.ok()?;
        Ok(())
    }

    fn delete(&self, name: &str) -> anyhow::Result<bool> {
        let k = open_run(true).ok_or_else(|| anyhow::anyhow!("can't open the Run key"))?;
        let n = crate::wide(name);
        let r = unsafe { RegDeleteValueW(k.0, PCWSTR(n.as_ptr())) };
        if r == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        r.ok()?;
        Ok(true)
    }
}

/// The command the Run value holds: the running yappr.exe, quoted.
pub fn startup_command() -> String {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("yappr.exe"));
    format!("\"{}\"", exe.display())
}

pub fn startup_enabled() -> bool {
    startup_enabled_in(&HkcuRun)
}

pub fn set_startup(on: bool, command: &str) -> anyhow::Result<()> {
    set_startup_in(&HkcuRun, on, command)
}

pub fn startup_enabled_in(k: &dyn RunKey) -> bool {
    k.get(STARTUP_VALUE).is_some()
}

pub fn set_startup_in(k: &dyn RunKey, on: bool, command: &str) -> anyhow::Result<()> {
    if on {
        k.set(STARTUP_VALUE, command)
    } else {
        let _ = k.delete(STARTUP_VALUE);
        Ok(())
    }
}

/// Murmur could also start with Windows through a shortcut in the Startup folder.
pub fn legacy_startup_shortcut() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup\Murmur.lnk")
}

fn starts_murmur(lnk: &Path) -> bool {
    let Ok(data) = std::fs::read(lnk) else {
        return false;
    };
    let needle = "-m murmur";
    let utf16: Vec<u8> = needle
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    let ascii = needle.as_bytes();
    let has = |n: &[u8]| data.windows(n.len()).any(|w| w == n);
    has(&utf16) || has(ascii)
}

/// If Murmur was set to start with Windows, start Yappr instead (with `command`).
/// Returns true if it changed anything.
pub fn migrate_startup(command: &str) -> bool {
    migrate_startup_in(&HkcuRun, &legacy_startup_shortcut(), command)
}

pub fn migrate_startup_in(k: &dyn RunKey, lnk: &Path, command: &str) -> bool {
    let mut changed = false;
    if k.get(LEGACY_STARTUP_VALUE).is_some()
        && k.set(STARTUP_VALUE, command).is_ok()
        && k.delete(LEGACY_STARTUP_VALUE).is_ok()
    {
        // its command (-m murmur) no longer exists
        changed = true;
    }
    if starts_murmur(lnk) {
        // before removing the shortcut, so a failure never leaves nothing starting
        if set_startup_in(k, true, command).is_ok() && std::fs::remove_file(lnk).is_ok() {
            changed = true;
        }
    }
    changed
}

/// After an upgrade from the Python Yappr, its start-with-Windows entry still runs `pythonw -m yappr` from this
/// install's .venv (the upgrade bridge). Point it at the exe, so Windows starts Yappr directly and the old .venv
/// can be deleted. Only an entry that starts *this* install folder is changed; an absent entry stays absent.
pub fn adopt_python_startup(root: &Path, command: &str) -> bool {
    adopt_python_startup_in(&HkcuRun, root, command)
}

pub fn adopt_python_startup_in(k: &dyn RunKey, root: &Path, command: &str) -> bool {
    let Some(cur) = k.get(STARTUP_VALUE) else { return false };
    if cur == command {
        return false;
    }
    // the program is the first (usually quoted) token
    let t = cur.trim();
    let prog = match t.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(""),
        None => t.split_whitespace().next().unwrap_or(""),
    };
    let norm = |p: &str| p.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (prog, root) = (norm(prog), norm(&root.to_string_lossy()));
    let is_python = prog.ends_with("\\pythonw.exe") || prog.ends_with("\\python.exe");
    if root.is_empty() || !is_python || !prog.starts_with(&format!("{root}\\")) {
        return false;
    }
    k.set(STARTUP_VALUE, command).is_ok()
}

// ---------------------------------------------------------------- process

/// Below-normal priority: other apps get the CPU first; when the PC is idle it costs nothing.
/// (Windows "efficiency mode" / EcoQoS was tried in the Python app and removed: it pinned the work to
/// slow cores and made meeting chunks take ~7x longer.)
pub fn set_background_priority(on: bool) {
    let class = if on {
        BELOW_NORMAL_PRIORITY_CLASS
    } else {
        NORMAL_PRIORITY_CLASS
    };
    if let Err(e) = unsafe { SetPriorityClass(GetCurrentProcess(), class) } {
        log::warn!("SetPriorityClass failed: {e}");
    }
}

/// Per-monitor DPI awareness (errors ignored, as in Python: it may already be set by the manifest).
pub fn set_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwareness(PROCESS_PER_MONITOR_DPI_AWARE);
    }
}

pub fn set_app_user_model_id() {
    let w = crate::wide(APP_ID);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(w.as_ptr()));
    }
}

fn shell_open(target: &str) -> anyhow::Result<()> {
    let op = crate::wide("open");
    let t = crate::wide(target);
    let r = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(t.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize <= 32 {
        anyhow::bail!("could not open {target:?} (ShellExecute {})", r.0 as isize);
    }
    Ok(())
}

/// Open a file or folder with its default app (Python's `os.startfile`).
pub fn open_path(p: &Path) -> anyhow::Result<()> {
    shell_open(&p.to_string_lossy())
}

/// Open a web link in the default browser. Only http(s) links are opened.
pub fn open_url(url: &str) -> anyhow::Result<()> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        anyhow::bail!("not a web link");
    }
    shell_open(url)
}

struct Find {
    pid: u32,
    found: Vec<HWND>,
}

unsafe extern "system" fn each_window(hwnd: HWND, l: LPARAM) -> BOOL {
    let f = &mut *(l.0 as *mut Find);
    let mut owner = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut owner));
    if owner == f.pid && IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 {
        f.found.push(hwnd);
    }
    BOOL(1)
}

/// Bring the visible top-level window of process `pid` to the front (restoring it if minimised).
pub fn focus_process_window(pid: u32) {
    let mut f = Find {
        pid,
        found: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(each_window), LPARAM(&mut f as *mut Find as isize));
        if let Some(&hwnd) = f.found.first() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(test)]
mod tests;
