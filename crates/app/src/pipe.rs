//! multiprocessing.connection AF_PIPE uses one Windows message per pickle, no length prefix.
use anyhow::{ensure, Result};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;
use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    os::windows::io::{AsRawHandle, FromRawHandle},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::Pipes::*};
const PREFIX: &str = r"\\.\pipe\yappr-window-";
const SHA: &[u8] = b"{sha256}";
const CHALLENGE: &[u8] = b"#CHALLENGE#";
const WELCOME: &[u8] = b"#WELCOME#";
const LIMIT: usize = 64 * 1024 * 1024;
fn mac(key: &[u8], payload: &[u8]) -> Hmac<Sha256> {
    let mut m = Hmac::new_from_slice(key).unwrap();
    m.update(payload);
    m
}
pub struct Client(File);
impl Client {
    fn send(&mut self, data: &[u8]) -> Result<()> {
        ensure!(self.0.write(data)? == data.len(), "short pipe write");
        Ok(())
    }
    fn receive(&self, limit: usize) -> Result<Vec<u8>> {
        let mut data = vec![];
        loop {
            let start = data.len();
            let size = (limit - start).min(65536);
            ensure!(size > 0, "message too large");
            data.resize(start + size, 0);
            let mut n = 0;
            let ok = unsafe {
                ReadFile(
                    self.0.as_raw_handle(),
                    data[start..].as_mut_ptr(),
                    size as _,
                    &mut n,
                    null_mut(),
                )
            };
            if ok == 0 && unsafe { GetLastError() } != ERROR_MORE_DATA {
                return Err(io::Error::last_os_error().into());
            }
            data.truncate(start + n as usize);
            if ok != 0 {
                return Ok(data);
            }
        }
    }
    fn challenge(&mut self, key: &[u8]) -> Result<()> {
        let mut payload = SHA.to_vec();
        payload.extend(rand::random::<[u8; 32]>());
        payload.extend(rand::random::<[u8; 8]>());
        self.send(&[CHALLENGE, &payload].concat())?;
        let response = self.receive(256)?;
        if !response
            .strip_prefix(SHA)
            .is_some_and(|d| mac(key, &payload).verify_slice(d).is_ok())
        {
            self.send(b"#FAILURE#")?;
            anyhow::bail!("pipe authentication failed")
        }
        self.send(WELCOME)
    }
    fn answer(&mut self, key: &[u8]) -> Result<()> {
        let msg = self.receive(256)?;
        let Some(payload) = msg.strip_prefix(CHALLENGE) else {
            anyhow::bail!("no challenge")
        };
        ensure!(
            payload.starts_with(SHA) && payload.len() >= 28,
            "bad challenge"
        );
        let d = mac(key, payload).finalize().into_bytes();
        self.send(&[SHA, &d].concat())?;
        ensure!(self.receive(256)? == WELCOME, "wrong key");
        Ok(())
    }
    pub fn connect(address: &str, key: &[u8]) -> Result<Self> {
        ensure!(
            address
                .strip_prefix(PREFIX)
                .is_some_and(|n| n.len() == 16 && n.bytes().all(|b| b.is_ascii_hexdigit())),
            "invalid pipe"
        );
        let name = wide(address);
        unsafe {
            WaitNamedPipeW(name.as_ptr(), 3000);
        }
        let mut c = Self(OpenOptions::new().read(true).write(true).open(address)?);
        if unsafe {
            SetNamedPipeHandleState(c.0.as_raw_handle(), &PIPE_READMODE_MESSAGE, null(), null())
        } == 0
        {
            return Err(io::Error::last_os_error().into());
        }
        c.answer(key)?;
        c.challenge(key)?;
        Ok(c)
    }
    pub fn call(&mut self, method: &str, args: Vec<Value>) -> Result<Value> {
        self.send(&serde_pickle::to_vec(&(method, args), Default::default())?)?;
        let (status, value): (String, Value) =
            serde_pickle::from_slice(&self.receive(LIMIT)?, Default::default())?;
        ensure!(
            status == "ok",
            "{}",
            value.as_str().unwrap_or("call failed")
        );
        Ok(value)
    }
    fn serve(&mut self, key: &[u8], dispatch: &Dispatch) -> Result<()> {
        self.challenge(key)?;
        self.answer(key)?;
        loop {
            let (method, args): (String, Vec<Value>) =
                serde_pickle::from_slice(&self.receive(LIMIT)?, Default::default())?;
            let result = if method.starts_with('_') {
                Err(format!("no method {method}"))
            } else {
                dispatch(&method, args)
            };
            let reply = match result {
                Ok(v) => ("ok", v),
                Err(e) => ("error", Value::String(e)),
            };
            self.send(&serde_pickle::to_vec(&reply, Default::default())?)?;
        }
    }
}
pub type Dispatch = dyn Fn(&str, Vec<Value>) -> Result<Value, String> + Send + Sync;
pub struct Server {
    pub address: String,
    pub key: [u8; 32],
    stop: Arc<AtomicBool>,
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn listener(address: &str, first: bool) -> io::Result<File> {
    unsafe {
        let f = CreateNamedPipeW(
            wide(address).as_ptr(),
            PIPE_ACCESS_DUPLEX
                | if first {
                    FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    0
                },
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            16,
            65536,
            65536,
            1000,
            null(),
        );
        if f == INVALID_HANDLE_VALUE {
            Err(io::Error::last_os_error())
        } else {
            Ok(File::from_raw_handle(f))
        }
    }
}
impl Server {
    pub fn start(
        dispatch: impl Fn(&str, Vec<Value>) -> Result<Value, String> + Send + Sync + 'static,
    ) -> Result<Self> {
        let address = format!("{PREFIX}{}", hex::encode(rand::random::<[u8; 8]>()));
        let key = rand::random();
        let stop = Arc::new(AtomicBool::new(false));
        let server = Self {
            address: address.clone(),
            key,
            stop: stop.clone(),
        };
        let mut file = listener(&address, true)?;
        let dispatch = Arc::new(dispatch);
        thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                let connected = unsafe {
                    ConnectNamedPipe(file.as_raw_handle(), null_mut()) != 0
                        || GetLastError() == ERROR_PIPE_CONNECTED
                };
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let Ok(next) = listener(&address, false) else {
                    break;
                };
                let current = std::mem::replace(&mut file, next);
                if connected {
                    let d = dispatch.clone();
                    thread::spawn(move || {
                        let _ = Client(current).serve(&key, &*d);
                    });
                }
            }
        });
        Ok(server)
    }
    pub fn spawn_window(&self, page: &str) -> io::Result<std::process::Child> {
        std::process::Command::new(std::env::current_exe()?)
            .args(["--window", page])
            .env("YAPPR_WINDOW_PIPE", &self.address)
            .env("YAPPR_WINDOW_KEY", hex::encode(self.key))
            .spawn()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.address);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn roundtrip() -> Result<()> {
        let s = Server::start(|m, args| {
            assert_eq!(m, "add_word");
            Ok(json!([{"word":args[0],"sounds_like":[]}]))
        })?;
        let mut c = Client::connect(&s.address, &s.key)?;
        assert_eq!(
            c.call("add_word", vec![json!("Yappr"), json!("")])?,
            json!([{"word":"Yappr","sounds_like":[]}])
        );
        assert!(c.call("_dir", vec![]).is_err());
        assert!(Client::connect(&s.address, b"wrong").is_err());
        Ok(())
    }
}
