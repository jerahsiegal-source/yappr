use sha1::{Digest, Sha1};
use std::{env, fs, io, path::PathBuf};
use windows_sys::Win32::{Foundation::*, System::Threading::CreateMutexW};
use winreg::{enums::*, RegKey};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn instance_name() -> String {
    let mut name = r"Local\YapprDictation".to_string();
    if let Some(p) = yappr_core::config::getenv("YAPPR_DATA_DIR").filter(|p| !p.is_empty()) {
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
fn run_file() -> Option<PathBuf> {
    yappr_core::config::getenv("YAPPR_RUN_FILE")
        .map(PathBuf::from)
        .or_else(|| {
            yappr_core::config::getenv("YAPPR_TEST_VAULT")?;
            yappr_core::config::getenv("YAPPR_DATA_DIR")
                .map(|d| PathBuf::from(d).join("startup.run"))
        })
}
pub fn enabled() -> bool {
    if let Some(file) = run_file() {
        return file.is_file();
    }
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|k| k.get_raw_value("Yappr"))
        .is_ok()
}
fn key() -> io::Result<RegKey> {
    run_key(&RegKey::predef(HKEY_CURRENT_USER))
}
fn run_key(parent: &RegKey) -> io::Result<RegKey> {
    parent
        .create_subkey_with_flags(RUN, KEY_QUERY_VALUE | KEY_SET_VALUE)
        .map(|(key, _)| key)
}
pub fn set(on: bool) -> io::Result<()> {
    if let Some(file) = run_file() {
        if on {
            return fs::write(
                file,
                format!("\"{}\"", crate::update::launcher()?.display()),
            );
        }
        return match fs::remove_file(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        };
    }
    set_in(&key()?, on)
}
fn set_in(k: &RegKey, on: bool) -> io::Result<()> {
    if on {
        k.set_value(
            "Yappr",
            &format!("\"{}\"", crate::update::launcher()?.display()),
        )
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
    let shortcut = env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("Microsoft/Windows/Start Menu/Programs/Startup/Murmur.lnk"));
    migrate_in(&key()?, shortcut)
}
fn migrate_in(k: &RegKey, shortcut: Option<PathBuf>) -> io::Result<bool> {
    let old = k.get_raw_value("Murmur").is_ok();
    let shortcut = shortcut.filter(|p| fs::read(p).is_ok_and(|v| legacy(&v)));
    let python = k
        .get_value::<String, _>("Yappr")
        .is_ok_and(|s| s.ends_with("\" -m yappr"));
    if !old && shortcut.is_none() && !python {
        return Ok(false);
    }
    set_in(k, true)?;
    if old {
        k.delete_value("Murmur")?
    }
    if let Some(p) = shortcut {
        fs::remove_file(p)?
    }
    Ok(true)
}
#[test]
fn startup_run_value_and_migration() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let name = format!(r"Software\YapprFixture-{}", rand::random::<u64>());
    let (k, _) = hkcu.create_subkey(&name)?;
    let command = format!("\"{}\"", crate::update::launcher()?.display());
    set_in(&k, true)?;
    assert_eq!(k.get_value::<String, _>("Yappr")?, command);
    set_in(&k, false)?;
    set_in(&k, false)?;
    assert!(k.get_raw_value("Yappr").is_err());
    k.set_value("Murmur", &"\"pythonw.exe\" -m murmur")?;
    assert!(migrate_in(&k, None)?);
    assert!(k.get_raw_value("Murmur").is_err());
    assert_eq!(k.get_value::<String, _>("Yappr")?, command);
    set_in(&k, false)?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Murmur.lnk");
    fs::write(&path, b"notepad.exe")?;
    assert!(!migrate_in(&k, Some(path.clone()))?);
    assert!(path.exists() && k.get_raw_value("Yappr").is_err());
    fs::write(
        &path,
        "pythonw.exe -m murmur"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    )?;
    assert!(migrate_in(&k, Some(path.clone()))?);
    assert!(!path.exists());
    assert!(!migrate_in(&k, Some(path))?);
    assert_eq!(k.get_value::<String, _>("Yappr")?, command);
    drop(k);
    hkcu.delete_subkey(name)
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

#[test]
fn fixes2_missing_run() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let name = format!(r"Software\YapprFixture-{}", rand::random::<u64>());
    let (parent, _) = hkcu.create_subkey(&name)?;
    let result = run_key(&parent).and_then(|k| set_in(&k, true));
    drop(parent);
    hkcu.delete_subkey_all(name)?;
    result
}

#[test]
fn fixes2_murmur_instance() {
    if let Ok(expected) = env::var("YAPPR_EXPECT_INSTANCE") {
        assert_eq!(instance_name(), expected);
        return;
    }
    let d = tempfile::tempdir().unwrap();
    // The temp folder can have a short name, such as RUNNER~1 on GitHub.
    let path = fs::canonicalize(d.path()).unwrap();
    let path = path.to_string_lossy().to_lowercase();
    let digest = hex::encode(Sha1::digest(path.trim_start_matches(r"\\?\")));
    assert!(std::process::Command::new(env::current_exe().unwrap())
        .args(["--exact", "startup::fixes2_murmur_instance"])
        .env_remove("YAPPR_DATA_DIR")
        .env("MURMUR_DATA_DIR", d.path())
        .env("YAPPR_TEST_VAULT", "YapprInstanceFixture")
        .env(
            "YAPPR_EXPECT_INSTANCE",
            format!(r"Local\YapprDictation-{}", &digest[..10])
        )
        .status()
        .unwrap()
        .success());
}
