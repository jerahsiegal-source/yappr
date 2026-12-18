//! WinVaultKeyring stores the most recent username at the service itself.
use std::{io, ptr, sync::Mutex};
use windows_sys::Win32::Security::Credentials::*;
static LOCK: Mutex<()> = Mutex::new(());
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn read(target: &str) -> io::Result<Option<(String, String)>> {
    // CredRead allocates a single block containing both strings and the counted blob.
    unsafe {
        let mut p = ptr::null_mut();
        if CredReadW(wide(target).as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 {
            let e = io::Error::last_os_error();
            return if e.raw_os_error() == Some(1168) {
                Ok(None)
            } else {
                Err(e)
            };
        }
        let c = &*p;
        let mut len = 0;
        let user = if c.UserName.is_null() {
            String::new()
        } else {
            while *c.UserName.add(len) != 0 {
                len += 1
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(c.UserName, len))
        };
        let bytes = if c.CredentialBlobSize == 0 {
            vec![]
        } else {
            std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
        };
        CredFree(p.cast());
        let units: Vec<_> = bytes
            .chunks_exact(2)
            .map(|x| u16::from_le_bytes([x[0], x[1]]))
            .collect();
        let val = if bytes.len() % 2 == 0 {
            String::from_utf16(&units).ok()
        } else {
            None
        }
        .or_else(|| String::from_utf8(bytes).ok())
        .ok_or(io::ErrorKind::InvalidData)?;
        Ok(Some((user, val)))
    }
}
fn write(target: &str, user: &str, value: &str) -> io::Result<()> {
    let (mut t, mut u, mut comment, mut blob) = (
        wide(target),
        wide(user),
        wide("Stored using python-keyring"),
        value.encode_utf16().collect::<Vec<_>>(),
    );
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: t.as_mut_ptr(),
        UserName: u.as_mut_ptr(),
        Comment: comment.as_mut_ptr(),
        CredentialBlob: blob.as_mut_ptr().cast(),
        CredentialBlobSize: (blob.len() * 2) as u32,
        Persist: CRED_PERSIST_ENTERPRISE,
        ..Default::default()
    };
    // All buffers live through the synchronous write.
    if unsafe { CredWriteW(&c, 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[derive(Clone)]
pub struct Vault(pub String);
impl Default for Vault {
    fn default() -> Self {
        Self("Yappr".into())
    }
}
impl Vault {
    pub fn get(&self, user: &str) -> io::Result<String> {
        let _guard = LOCK.lock().unwrap();
        if let Some((name, v)) = read(&self.0)? {
            if name == user {
                return Ok(v);
            }
        }
        Ok(read(&format!("{user}@{}", self.0))?
            .map(|r| r.1)
            .unwrap_or_default())
    }
    pub fn set(&self, user: &str, value: &str) -> io::Result<()> {
        let _guard = LOCK.lock().unwrap();
        if value.is_empty() {
            for t in [&self.0, &format!("{user}@{}", self.0)] {
                if read(t)?.is_some_and(|x| x.0 == user)
                    && unsafe { CredDeleteW(wide(t).as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
                {
                    return Err(io::Error::last_os_error());
                }
            }
            return Ok(());
        }
        if let Some((name, v)) = read(&self.0)? {
            write(&format!("{name}@{}", self.0), &name, &v)?
        }
        write(&self.0, user, value)
    }
    pub fn get_api_key(&self, provider: &str) -> String {
        crate::config::getenv(if provider == "claude" {
            "YAPPR_ANTHROPIC_API_KEY"
        } else {
            "YAPPR_API_KEY"
        })
        .map(|s| s.trim().into())
        .unwrap_or_else(|| self.get(account(provider)).unwrap_or_default())
    }
    pub fn set_api_key(&self, provider: &str, value: &str) -> io::Result<()> {
        self.set(account(provider), value)
    }
}
fn account(provider: &str) -> &'static str {
    if provider == "claude" {
        "anthropic-api-key"
    } else {
        "llm-api-key"
    }
}
