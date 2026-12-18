//! Windows Credential Manager store, byte-compatible with Python keyring's WinVaultKeyring
//! (keyring/backends/Windows.py), so keys saved by the Python app keep working and vice versa.
//!
//! Layout: a generic credential with TargetName = service and UserName = user; if a different user
//! already owns `service`, the credential lives at `user@service`. Blob = UTF-16LE password (no NUL),
//! Persist = CRED_PERSIST_ENTERPRISE, Comment "Stored using python-keyring".
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_FLAGS, CRED_PERSIST_ENTERPRISE,
    CRED_TYPE_GENERIC,
};

const COMMENT: &str = "Stored using python-keyring";

/// `yappr_core::config::Secrets` over the Windows Credential Manager.
#[derive(Default, Clone, Copy)]
pub struct CredentialStore;

struct Cred {
    user: String,
    value: String,
}

fn compound(user: &str, service: &str) -> String {
    format!("{user}@{service}")
}

fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { String::from_utf16_lossy(p.as_wide()) }
    }
}

/// keyring's DecodingCredential.value: UTF-16 first (a BOM picks the byte order), else UTF-8.
fn decode_blob(b: &[u8]) -> anyhow::Result<String> {
    if b.len().is_multiple_of(2) {
        let (le, body) = match b {
            [0xFF, 0xFE, rest @ ..] => (true, rest),
            [0xFE, 0xFF, rest @ ..] => (false, rest),
            _ => (true, b),
        };
        let units: Vec<u16> = body
            .chunks_exact(2)
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        if let Ok(s) = String::from_utf16(&units) {
            return Ok(s);
        }
    }
    Ok(String::from_utf8(b.to_vec())?)
}

fn read(target: &str) -> anyhow::Result<Option<Cred>> {
    let t = crate::wide(target);
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    match unsafe { CredReadW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None, &mut p) } {
        Ok(()) => {}
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let out = unsafe {
        let c = &*p;
        let blob = if c.CredentialBlob.is_null() {
            &[][..]
        } else {
            std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)
        };
        let r = decode_blob(blob).map(|value| Cred {
            user: pwstr_to_string(c.UserName),
            value,
        });
        CredFree(p as *const _);
        r
    };
    out.map(Some)
}

fn write(target: &str, user: &str, password: &str) -> anyhow::Result<()> {
    let mut t = crate::wide(target);
    let mut u = crate::wide(user);
    let mut c = crate::wide(COMMENT);
    let mut blob: Vec<u8> = password
        .encode_utf16()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    let cred = CREDENTIALW {
        Flags: CRED_FLAGS(0),
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(t.as_mut_ptr()),
        Comment: PWSTR(c.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: if blob.is_empty() {
            std::ptr::null_mut()
        } else {
            blob.as_mut_ptr()
        },
        Persist: CRED_PERSIST_ENTERPRISE,
        UserName: PWSTR(u.as_mut_ptr()),
        ..Default::default()
    };
    unsafe { CredWriteW(&cred, 0) }?;
    Ok(())
}

fn remove(target: &str) -> anyhow::Result<()> {
    let t = crate::wide(target);
    match unsafe { CredDeleteW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None) } {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Test instances set YAPPR_TEST_CREDENTIALS=<prefix> so they keep their keys under "<prefix>-Yappr" and never
/// read or change the real "Yappr" credentials of the person's own Yappr.
fn namespaced(service: &str) -> String {
    match yappr_core::config::getenv("YAPPR_TEST_CREDENTIALS") {
        Some(p) => format!("{p}-{service}"),
        None => service.to_string(),
    }
}

impl yappr_core::config::Secrets for CredentialStore {
    fn get(&self, service: &str, user: &str) -> anyhow::Result<Option<String>> {
        let service = &namespaced(service);
        let mut res = read(service)?;
        if res.as_ref().is_none_or(|c| c.user != user) {
            res = read(&compound(user, service))?;
        }
        Ok(res.map(|c| c.value))
    }

    fn set(&self, service: &str, user: &str, secret: &str) -> anyhow::Result<()> {
        let service = &namespaced(service);
        if let Some(existing) = read(service)? {
            // resave the existing password using a compound target
            write(
                &compound(&existing.user, service),
                &existing.user,
                &existing.value,
            )?;
        }
        write(service, user, secret)
    }

    /// Deletes `service` and `user@service` where they belong to `user`. Missing is not an error
    /// (keyring raises PasswordDeleteError; the Python app ignored it).
    fn delete(&self, service: &str, user: &str) -> anyhow::Result<()> {
        let service = &namespaced(service);
        for target in [service.to_string(), compound(user, service)] {
            if let Some(c) = read(&target)? {
                if c.user == user {
                    remove(&target)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use yappr_core::config::Secrets;

    /// A Python with the `keyring` package, for the interop checks (YAPPR_TEST_PYTHON); skipped without it.
    fn test_python() -> String {
        std::env::var("YAPPR_TEST_PYTHON").unwrap_or_default()
    }

    fn service() -> String {
        format!(
            "YapprTest-{}-{}",
            std::process::id(),
            crate::monotonic().to_bits() % 1_000_000
        )
    }

    #[test]
    fn test_credentials_stay_out_of_the_real_service() {
        let svc = service();
        let prefix = format!("Ns{}", std::process::id());
        std::env::set_var("YAPPR_TEST_CREDENTIALS", &prefix);
        let st = CredentialStore;
        st.set(&svc, "llm-api-key", "sk-test").unwrap();
        assert_eq!(st.get(&svc, "llm-api-key").unwrap().as_deref(), Some("sk-test"));
        std::env::remove_var("YAPPR_TEST_CREDENTIALS");
        let real = read(&svc).unwrap();
        let ns = read(&format!("{prefix}-{svc}")).unwrap();
        let _ = remove(&svc);
        let _ = remove(&format!("{prefix}-{svc}"));
        assert!(real.is_none(), "wrote the real service");
        assert_eq!(ns.map(|c| c.value).as_deref(), Some("sk-test"));
    }

    fn py(code: &str) -> Option<String> {
        if !std::path::Path::new(&test_python()).is_file() {
            return None;
        }
        let out = Command::new(test_python())
            .args(["-c", code])
            .output()
            .expect("run python");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Some(
            String::from_utf8(out.stdout)
                .unwrap()
                .trim_end_matches(['\r', '\n'])
                .to_string(),
        )
    }

    #[test]
    fn roundtrip_and_collision_rule() {
        let s = CredentialStore;
        let svc = service();
        assert_eq!(s.get(&svc, "a").unwrap(), None);
        s.set(&svc, "a", "key-a ünïcode").unwrap();
        assert_eq!(s.get(&svc, "a").unwrap().as_deref(), Some("key-a ünïcode"));
        s.set(&svc, "b", "key-b").unwrap(); // a moves to a@svc, b owns svc
        assert_eq!(s.get(&svc, "a").unwrap().as_deref(), Some("key-a ünïcode"));
        assert_eq!(s.get(&svc, "b").unwrap().as_deref(), Some("key-b"));
        assert_eq!(read(&svc).unwrap().unwrap().user, "b");
        assert_eq!(
            read(&format!("a@{svc}")).unwrap().unwrap().value,
            "key-a ünïcode"
        );
        s.delete(&svc, "a").unwrap();
        assert_eq!(s.get(&svc, "a").unwrap(), None);
        assert_eq!(s.get(&svc, "b").unwrap().as_deref(), Some("key-b"));
        s.delete(&svc, "b").unwrap();
        s.delete(&svc, "b").unwrap(); // idempotent
        assert_eq!(s.get(&svc, "b").unwrap(), None);
        assert!(read(&svc).unwrap().is_none() && read(&format!("a@{svc}")).unwrap().is_none());
    }

    #[test]
    fn utf8_blob_is_read_too() {
        // odd length: not UTF-16. (Even-length UTF-8 decodes as UTF-16, exactly as keyring does.)
        assert_eq!(decode_blob("sk-ü".as_bytes()).unwrap(), "sk-ü");
        assert_eq!(decode_blob(&[0xFF, 0xFE, b'h', 0, b'i', 0]).unwrap(), "hi");
    }

    /// Interop with the Python app's keyring, both directions (skipped if the venv is absent).
    #[test]
    fn python_keyring_interop() {
        let s = CredentialStore;
        let svc = service();
        let set_py = format!("import keyring; keyring.set_password('{svc}', 'anthropic', 'sk-py-ä1'); keyring.set_password('{svc}', 'openai', 'sk-py-2')");
        if py(&set_py).is_none() {
            eprintln!("python venv not found; interop not checked");
            return;
        }
        assert_eq!(
            s.get(&svc, "anthropic").unwrap().as_deref(),
            Some("sk-py-ä1")
        );
        assert_eq!(s.get(&svc, "openai").unwrap().as_deref(), Some("sk-py-2"));
        s.set(&svc, "google", "tok-rust-ü3").unwrap();
        s.set(&svc, "anthropic", "sk-rust-4").unwrap();
        let got = py(&format!(
            "import keyring; print('|'.join(keyring.get_password('{svc}', u) or '-' for u in ('anthropic','openai','google')).encode('unicode_escape').decode())"
        ))
        .unwrap();
        assert_eq!(got, "sk-rust-4|sk-py-2|tok-rust-\\xfc3");
        // Python deletes what Rust wrote; Rust deletes what Python wrote
        py(&format!(
            "import keyring; keyring.delete_password('{svc}', 'google')"
        ))
        .unwrap();
        assert_eq!(s.get(&svc, "google").unwrap(), None);
        for u in ["anthropic", "openai", "google"] {
            s.delete(&svc, u).unwrap();
        }
        let left = py(&format!(
            "import keyring; print([keyring.get_password('{svc}', u) for u in ('anthropic','openai','google')])"
        ))
        .unwrap();
        assert_eq!(left, "[None, None, None]");
        for t in [
            svc.clone(),
            format!("anthropic@{svc}"),
            format!("openai@{svc}"),
            format!("google@{svc}"),
        ] {
            assert!(read(&t).unwrap().is_none(), "{t} left behind");
        }
    }
}
