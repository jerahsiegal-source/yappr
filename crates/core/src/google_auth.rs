use crate::{
    config::{getenv, load},
    Vault,
};
use anyhow::{anyhow, bail, ensure, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
const AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const REVOKE: &str = "https://oauth2.googleapis.com/revoke";
const EVENTS: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
const USER: &str = "google-refresh-token";
pub const CALENDAR_SCOPE: &str = "https://www.googleapis.com/auth/calendar.events.readonly";
const OFFLINE: &str = "Couldn't reach Google. Check your internet connection.";
const RECONNECT: &str = "Google stopped accepting Yappr's sign-in. Click Connect to sign in again.";
pub fn load_client(root: &Path) -> Option<(String, String)> {
    load_client_logged(root, |_, _| {})
}
fn load_client_logged(root: &Path, warn: fn(&Path, &str)) -> Option<(String, String)> {
    if let Some(id) = getenv("YAPPR_GOOGLE_CLIENT_ID") {
        return Some((
            id.trim().into(),
            getenv("YAPPR_GOOGLE_CLIENT_SECRET")
                .unwrap_or_default()
                .trim()
                .into(),
        ));
    }
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.join("assets/google-client.json")));
    [Some(root.join("google-client.json")), bundled]
        .into_iter()
        .flatten()
        .find_map(|p| {
            if !p.is_file() {
                return None;
            }
            let result = (|| {
                let raw = load(&p)?;
                let c = raw.get("installed").unwrap_or(&raw);
                Some((
                    c["client_id"].as_str().filter(|s| !s.is_empty())?.into(),
                    string(&c["client_secret"]),
                ))
            })();
            if result.is_none() {
                warn(root, "google-client.json isn't a valid Google client file");
            }
            result
        })
}
fn string(v: &Value) -> String {
    v.as_str().unwrap_or_default().into()
}
fn random<const N: usize>() -> Result<String> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| anyhow!("{e}"))?;
    Ok(B64.encode(b))
}
pub fn pkce_pair() -> Result<(String, String)> {
    let v = random::<64>()?;
    let challenge = B64.encode(Sha256::digest(v.as_bytes()));
    Ok((v, challenge))
}
fn email(token: &str) -> Option<String> {
    let b = B64
        .decode(token.split('.').nth(1)?.trim_end_matches('='))
        .ok()?;
    Some(string(&serde_json::from_slice::<Value>(&b).ok()?["email"]))
}
#[derive(Default)]
struct State {
    access: Option<(String, Instant)>,
    problem: String,
}
pub struct GoogleAccount {
    root: PathBuf,
    vault: Vault,
    state: Mutex<State>,
    cancelled: AtomicBool,
    agent: ureq::Agent,
    token: String,
    warning: fn(&Path, &str),
    revoke: String,
    events: String,
}
impl GoogleAccount {
    pub fn new(root: PathBuf, vault: Vault) -> Self {
        Self {
            root,
            vault,
            state: Mutex::default(),
            cancelled: AtomicBool::new(false),
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(20))
                .redirects(0)
                .build(),
            token: TOKEN.into(),
            warning: |_, _| {},
            revoke: REVOKE.into(),
            events: EVENTS.into(),
        }
    }
    pub fn with_warning(mut self, warn: fn(&Path, &str)) -> Self {
        self.warning = warn;
        self
    }
    pub fn configured(&self) -> bool {
        load_client_logged(&self.root, self.warning).is_some()
    }
    pub fn connected(&self) -> bool {
        !self.refresh_token().is_empty()
    }
    fn refresh_token(&self) -> String {
        self.vault.get(USER).unwrap_or_default()
    }
    pub fn problem(&self) -> String {
        self.state.lock().unwrap().problem.clone()
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release)
    }
    fn post(&self, url: &str, data: &[(&str, &str)]) -> Value {
        match self.agent.post(url).send_form(data) {
            Ok(r) if r.status() < 300 => r.into_json().unwrap_or(json!({})),
            Err(ureq::Error::Status(n, r)) => r
                .into_json()
                .unwrap_or(json!({"error":format!("http_{n}")})),
            _ => json!({"error":"network"}),
        }
    }
    pub fn connect(&self) -> Result<String> {
        self.connect_with(Duration::from_secs(300), |url| {
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
            // The URL always starts with Google's constant HTTPS authorization endpoint.
            let result = unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    wide.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                )
            };
            ensure!(result as isize > 32, "Couldn't open the sign-in page.");
            Ok(())
        })
    }
    pub fn connect_with(
        &self,
        timeout: Duration,
        open: impl FnOnce(&str) -> Result<()>,
    ) -> Result<String> {
        let (id, secret) = load_client_logged(&self.root,self.warning).ok_or_else(|| {
            anyhow!("Google sign-in isn't set up in this copy of Yappr yet. See the README, under Google Calendar.")
        })?;
        let (verifier, challenge) = pkce_pair()?;
        let state = random::<24>()?;
        self.cancelled.store(false, Ordering::Release);
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let redirect = format!("http://{}", listener.local_addr()?);
        let url = url::Url::parse_with_params(
            AUTH,
            [
                ("client_id", id.as_str()),
                ("redirect_uri", &redirect),
                ("response_type", "code"),
                ("scope", &format!("openid email {CALENDAR_SCOPE}")),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
                ("state", &state),
                ("access_type", "offline"),
                ("prompt", "consent"),
            ],
        )?;
        open(url.as_str())?;
        let start = Instant::now();
        let code = loop {
            ensure!(
                !self.cancelled.load(Ordering::Acquire),
                "Connecting was cancelled."
            );
            ensure!(
                start.elapsed() < timeout,
                "Google didn't answer in time. Click Connect to try again."
            );
            let mut socket = match listener.accept() {
                Ok((s, _)) => s,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            socket.set_nonblocking(false)?;
            socket.set_read_timeout(Some(Duration::from_millis(750)))?;
            let mut reader = BufReader::new((&socket).take(16384));
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let mut header = String::new();
            while let Ok(n) = reader.read_line(&mut header) {
                if n <= 2 {
                    break;
                }
                header.clear()
            }
            let path = line
                .strip_prefix("GET ")
                .and_then(|s| s.split_whitespace().next())
                .unwrap_or("");
            let q = url::form_urlencoded::parse(path.strip_prefix("/?").unwrap_or("").as_bytes())
                .collect::<std::collections::HashMap<_, _>>();
            let Some(got) = q.get("state") else {
                let _ = socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                continue;
            };
            let valid = got == &state;
            let code = q.get("code").map(|v| v.to_string()).unwrap_or_default();
            let (title, text) = if !valid {
                (
                    "That sign-in link is out of date",
                    "Go back to Yappr and click Connect again.",
                )
            } else if !code.is_empty() {
                (
                    "Yappr is connected to Google",
                    "You can close this tab and go back to Yappr.",
                )
            } else {
                (
                    "Not connected",
                    "Nothing was shared with Yappr. You can close this tab.",
                )
            };
            let body = format!(
                r#"<!doctype html><meta charset="utf-8"><title>Yappr</title>
<body style="font:16px 'Segoe UI',sans-serif;background:#fffaf0;color:#3a2418;display:grid;place-items:center;height:90vh">
<div style="text-align:center"><h2 style="margin:0 0 8px">{title}</h2><p style="margin:0">{text}</p></div></body>"#
            );
            let _=write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
            if !valid {
                continue;
            }
            if code.is_empty() {
                if q.get("error").is_some_and(|v| v == "access_denied") {
                    bail!("Not connected: Google sign-in was cancelled.")
                }
                bail!("Google didn't let Yappr connect. Try again.")
            }
            break code;
        };
        drop(listener);
        let tok = self.post(
            &self.token,
            &[
                ("code", &code),
                ("client_id", &id),
                ("client_secret", &secret),
                ("redirect_uri", &redirect),
                ("grant_type", "authorization_code"),
                ("code_verifier", &verifier),
            ],
        );
        ensure!(
            tok["error"] != "network",
            "Couldn't reach Google. Check your internet connection and try again."
        );
        let rt = string(&tok["refresh_token"]);
        ensure!(
            tok["error"].is_null() && !rt.is_empty(),
            "Google didn't finish connecting. Click Connect to try again."
        );
        if !string(&tok["scope"])
            .split_whitespace()
            .any(|s| s == CALENDAR_SCOPE)
        {
            self.post(&self.revoke, &[("token", &rt)]);
            bail!("Yappr needs the box that lets it see your calendar ticked. Click Connect and tick it.")
        }
        let mut state = self.state.lock().unwrap();
        self.vault.set(USER, &rt).map_err(|_| {
            anyhow!("Windows wouldn't let Yappr save the sign-in in Credential Manager.")
        })?;
        cache(&mut state, &tok);
        Ok(email(&string(&tok["id_token"])).unwrap_or_default())
    }
    pub fn access_token(&self) -> Result<String> {
        let rt = {
            let state = self.state.lock().unwrap();
            if let Some((v, end)) = &state.access {
                if Instant::now() < *end {
                    return Ok(v.clone());
                }
            }
            self.refresh_token()
        };
        ensure!(!rt.is_empty(), "Not connected to Google.");
        let (id, secret) = load_client_logged(&self.root, self.warning)
            .ok_or_else(|| anyhow!("Google sign-in isn't set up in this copy of Yappr."))?;
        // Google can take seconds to answer. The window reads this state meanwhile.
        let tok = self.post(
            &self.token,
            &[
                ("refresh_token", &rt),
                ("client_id", &id),
                ("client_secret", &secret),
                ("grant_type", "refresh_token"),
            ],
        );
        let mut state = self.state.lock().unwrap();
        // Disconnected or signed in again during the request: drop the answer.
        ensure!(self.refresh_token() == rt, "Not connected to Google.");
        if tok["error"] == "invalid_grant" {
            state.problem = RECONNECT.into();
            bail!(RECONNECT)
        }
        ensure!(
            tok["error"].is_null() && !string(&tok["access_token"]).is_empty(),
            OFFLINE
        );
        Ok(cache(&mut state, &tok))
    }
    pub(crate) fn events(
        &self,
        start: chrono::DateTime<chrono::Utc>,
        end: chrono::DateTime<chrono::Utc>,
    ) -> Result<Value> {
        for attempt in 0..2 {
            let fmt = |d: chrono::DateTime<chrono::Utc>| {
                d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
            };
            let res = self
                .agent
                .get(&self.events)
                .query("timeMin", &fmt(start))
                .query("timeMax", &fmt(end))
                .query("singleEvents", "true")
                .query("orderBy", "startTime")
                .query("maxResults", "50")
                .set("Authorization", &format!("Bearer {}", self.access_token()?))
                .call();
            match res {
                Ok(r) if r.status()<300 => return Ok(r.into_json()?),
                Err(ureq::Error::Status(401,_)) if attempt==0 => self.state.lock().unwrap().access=None,
                Err(ureq::Error::Status(403,_)) => bail!("Google says Yappr can't read this calendar. Click Connect and allow calendar access."),
                Err(ureq::Error::Status(n,_)) => bail!("Google Calendar answered with an error (HTTP {n})."),
                _ => bail!(OFFLINE),
            }
        }
        bail!("Google didn't accept Yappr's sign-in.")
    }
    pub fn disconnect(&self) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        let rt = self.refresh_token();
        self.vault.set(USER, "")?;
        *state = State::default();
        drop(state);
        if !rt.is_empty() {
            self.post(&self.revoke, &[("token", &rt)]);
        }
        Ok(())
    }
}
fn cache(state: &mut State, tok: &Value) -> String {
    let token = string(&tok["access_token"]);
    let secs = tok["expires_in"]
        .as_u64()
        .unwrap_or(3600)
        .saturating_sub(60);
    state.access =
        (!token.is_empty()).then(|| (token.clone(), Instant::now() + Duration::from_secs(secs)));
    state.problem.clear();
    token
}
#[cfg(test)]
#[path = "google_tests.rs"]
mod tests;
