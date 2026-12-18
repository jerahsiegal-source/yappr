//! The local link between the app and its window process (port of the multiprocessing pipe in api.py).
//!
//! A named pipe with a random name, refused to remote clients. The window proves it was started by the
//! app by sending the random 32-byte key the app gave it; anything else is disconnected. Messages are
//! length-prefixed JSON: request `{"method": .., "args": [..]}`, reply `{"status": "ok"|"error", "value": ..}`.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::FromRawHandle;
use std::sync::Arc;
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

pub const PIPE_PREFIX: &str = r"\\.\pipe\yappr-window-";
const MAX_MSG: u32 = 64 * 1024 * 1024;

pub fn write_msg(w: &mut impl Write, v: &Value) -> Result<()> {
    let b = serde_json::to_vec(v)?;
    w.write_all(&(b.len() as u32).to_le_bytes())?;
    w.write_all(&b)?;
    w.flush()?;
    Ok(())
}

pub fn read_msg(r: &mut impl Read) -> Result<Value> {
    let mut n = [0u8; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n);
    if n > MAX_MSG {
        bail!("message too large");
    }
    let mut b = vec![0u8; n as usize];
    r.read_exact(&mut b)?;
    Ok(serde_json::from_slice(&b)?)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Answers the window's calls. `handler(method, args) -> Result<Value>`.
pub struct Server {
    pub address: String,
    pub key: [u8; 32],
}

impl Server {
    pub fn new() -> Server {
        let key: [u8; 32] = rand::random();
        let name: [u8; 8] = rand::random();
        Server { address: format!("{PIPE_PREFIX}{}", hex(&name)), key }
    }

    pub fn key_hex(&self) -> String {
        hex(&self.key)
    }

    pub fn start(&self, handler: Arc<dyn Fn(&str, Vec<Value>) -> Result<Value> + Send + Sync>) -> Result<()> {
        let address = self.address.clone();
        let key = self.key;
        let first = create_instance(&address, true)?.0 as usize;
        std::thread::Builder::new().name("window-api".into()).spawn(move || {
            let mut next = Some(first);
            loop {
                let h = match next.take() {
                    Some(h) => HANDLE(h as _),
                    None => match create_instance(&address, false) {
                        Ok(h) => h,
                        Err(e) => {
                            log::error!("window pipe: {e}");
                            std::thread::sleep(std::time::Duration::from_secs(1));
                            continue;
                        }
                    },
                };
                let connected = unsafe { ConnectNamedPipe(h, None) };
                if let Err(e) = connected {
                    if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                        unsafe {
                            let _ = CloseHandle(h);
                        }
                        continue;
                    }
                }
                let handler = handler.clone();
                let raw = h.0 as usize; // a HANDLE is just a number: safe to move to the connection's thread
                std::thread::spawn(move || {
                    let mut f = unsafe { File::from_raw_handle(raw as _) };
                    if let Err(e) = serve(&mut f, &key, &*handler) {
                        log::debug!("window connection ended: {e}");
                    }
                });
            }
        })?;
        Ok(())
    }
}

fn create_instance(address: &str, first: bool) -> Result<HANDLE> {
    let mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { Default::default() };
    let h = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(address),
            mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            1 << 16,
            1 << 16,
            0,
            None,
        )
    };
    if h.is_invalid() {
        return Err(anyhow!("CreateNamedPipe failed: {}", std::io::Error::last_os_error()));
    }
    Ok(h)
}

fn serve(f: &mut File, key: &[u8; 32], handler: &(dyn Fn(&str, Vec<Value>) -> Result<Value> + Send + Sync)) -> Result<()> {
    let hello = read_msg(f)?;
    let given = hello.get("key").and_then(Value::as_str).unwrap_or("");
    if !ct_eq(given.as_bytes(), hex(key).as_bytes()) {
        bail!("window connection refused (wrong key)");
    }
    write_msg(f, &json!({"status": "ok"}))?;
    loop {
        let req = read_msg(f)?;
        let method = req.get("method").and_then(Value::as_str).unwrap_or("").to_string();
        let args = match req.get("args") {
            Some(Value::Array(a)) => a.clone(),
            _ => vec![],
        };
        let reply = if method.starts_with('_') || method.is_empty() {
            json!({"status": "error", "value": format!("no method {method}")})
        } else {
            match handler(&method, args) {
                Ok(v) => json!({"status": "ok", "value": v}),
                Err(e) => {
                    log::warn!("window call {method} failed: {e:#}");
                    json!({"status": "error", "value": e.to_string()})
                }
            }
        };
        write_msg(f, &reply)?;
    }
}

/// The window's end of the link.
pub struct Client {
    f: File,
}

impl Client {
    pub fn connect(address: &str, key_hex: &str) -> Result<Client> {
        let mut last = None;
        for _ in 0..50 {
            match std::fs::OpenOptions::new().read(true).write(true).open(address) {
                Ok(mut f) => {
                    write_msg(&mut f, &json!({"key": key_hex}))?;
                    let ok = read_msg(&mut f)?;
                    if ok.get("status").and_then(Value::as_str) != Some("ok") {
                        bail!("the app refused the window");
                    }
                    return Ok(Client { f });
                }
                Err(e) => {
                    last = Some(e);
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
        Err(last.map(anyhow::Error::from).unwrap_or_else(|| anyhow!("no pipe"))).context("connecting to Yappr")
    }

    pub fn call(&mut self, method: &str, args: Vec<Value>) -> Result<Value> {
        write_msg(&mut self.f, &json!({"method": method, "args": args}))?;
        let r = read_msg(&mut self.f)?;
        let value = r.get("value").cloned().unwrap_or(Value::Null);
        if r.get("status").and_then(Value::as_str) == Some("ok") {
            Ok(value)
        } else {
            Err(anyhow!("{}", value.as_str().unwrap_or("error")))
        }
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_key_check() {
        let s = Server::new();
        s.start(Arc::new(|m: &str, a: Vec<Value>| match m {
            "echo" => Ok(Value::Array(a)),
            _ => Err(anyhow!("no method {m}")),
        }))
        .unwrap();
        let mut c = Client::connect(&s.address, &s.key_hex()).unwrap();
        assert_eq!(c.call("echo", vec![json!(1), json!("é")]).unwrap(), json!([1, "é"]));
        assert_eq!(c.call("nope", vec![]).unwrap_err().to_string(), "no method nope");
        assert!(c.call("_private", vec![]).is_err());
        // a second client with the wrong key is refused
        assert!(Client::connect(&s.address, "00").is_err());
        // the first one still works
        assert_eq!(c.call("echo", vec![]).unwrap(), json!([]));
    }
}
