use sha1::{Digest, Sha1};
use std::{env, fs, io, path::PathBuf};
use windows_sys::Win32::{Foundation::*, System::Threading::CreateMutexW};
use winreg::{enums::*, RegKey};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn instance_name() -> String {
    let mut name = r"Local\YapprDictation".to_string();
    if let Some(p) = env::var_os("YAPPR_DATA_DIR").filter(|p| !p.is_empty()) {
        let p = PathBuf::from(p);
        let path = fs::canonicalize(&p)
            .or_else(|_| std::path::absolute(&p))
            .unwrap_or(p);
        let path = path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_lowercase();
        name.push('-');
        name.push_str(&hex::encode(Sha1::digest(path.as_bytes()))[..10]);
    }
    name
}
pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> io::Result<Option<Self>> {
        unsafe {
            let h = CreateMutexW(
                std::ptr::null(),
                0,
                instance_name()
                    .encode_utf16()
                    .chain([0])
                    .collect::<Vec<_>>()
                    .as_ptr(),
            );
            if h.is_null() {
                return Err(io::Error::last_os_error());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                Ok(None)
            } else {
                Ok(Some(Self(h)))
            }
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub fn enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|k| k.get_raw_value("Yappr"))
        .is_ok()
}
fn key() -> io::Result<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_QUERY_VALUE | KEY_SET_VALUE)
}
pub fn set(on: bool) -> io::Result<()> {
    let k = key()?;
    if on {
        k.set_value("Yappr", &format!("\"{}\"", env::current_exe()?.display()))
    } else {
        match k.delete_value("Yappr") {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}
fn legacy(bytes: &[u8]) -> bool {
    let wide: Vec<_> = "-m murmur"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.windows(9).any(|s| s == b"-m murmur") || bytes.windows(wide.len()).any(|s| s == wide)
}
pub fn migrate() -> io::Result<bool> {
    let k = key()?;
    let old = k.get_raw_value("Murmur").is_ok();
    let shortcut = env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("Microsoft/Windows/Start Menu/Programs/Startup/Murmur.lnk"))
        .filter(|p| fs::read(p).is_ok_and(|v| legacy(&v)));
    let python = k
        .get_value::<String, _>("Yappr")
        .is_ok_and(|s| s.ends_with("\" -m yappr"));
    if !old && shortcut.is_none() && !python {
        return Ok(false);
    }
    set(true)?;
    if old {
        k.delete_value("Murmur")?
    }
    if let Some(p) = shortcut {
        fs::remove_file(p)?
    }
    Ok(true)
}
#[test]
fn shortcut() {
    assert!(legacy(b"pythonw.exe -m murmur"));
    assert!(legacy(
        &"pythonw.exe -m murmur"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>()
    ));
    assert!(!legacy(b"notepad.exe"))
}
