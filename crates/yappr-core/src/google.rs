//! Sign in with Google, read-only, so Yappr can see your calendar (port of yappr/google_auth.py).
//!
//! This is Google's standard flow for desktop apps ("installed apps"):
//! 1. Yappr opens Google's sign-in page in your normal browser (never inside the Yappr window).
//! 2. You approve. Google sends the browser back to http://127.0.0.1:<random port>, where Yappr is
//!    listening for that one request. A random `state` and PKCE stop anyone else from finishing it.
//! 3. Yappr swaps the one-time code for a refresh token, which goes to Windows Credential Manager
//!    (`Yappr / google-refresh-token`). Short-lived access tokens are kept in memory only.
//!
//! Access asked for: your email address (to show "Connected as ...") and read-only calendar events.
//! Addresses contacted: accounts.google.com (in your browser), oauth2.googleapis.com and
//! www.googleapis.com. Nothing is contacted unless you have connected.
//!
//! The client ID comes from (first found): the YAPPR_GOOGLE_CLIENT_ID / YAPPR_GOOGLE_CLIENT_SECRET
//! environment variables, `google-client.json` in the Yappr data folder (the file Google Cloud lets you
//! download for a "Desktop app" client), or one shipped with Yappr. For desktop apps Google says the
//! "client secret" is not actually secret; your refresh token is what must be protected.

use crate::config::{getenv, Secrets, KEYRING_SERVICE};
use base64::Engine;
use parking_lot::Mutex;
use rand::RngCore;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
pub const CALENDAR_SCOPE: &str = "https://www.googleapis.com/auth/calendar.events.readonly";
pub const SCOPES: [&str; 3] = ["openid", "email", CALENDAR_SCOPE];
pub const KEYRING_USER: &str = "google-refresh-token";
pub const CLIENT_FILE: &str = "google-client.json";

/// `{title}` and `{text}` are filled in by `done_page`.
pub const DONE_PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>Yappr</title>
<body style="font:16px 'Segoe UI',sans-serif;background:#fffaf0;color:#3a2418;display:grid;place-items:center;height:90vh">
<div style="text-align:center"><h2 style="margin:0 0 8px">{title}</h2><p style="margin:0">{text}</p></div></body>"#;

pub fn done_page(title: &str, text: &str) -> String {
    DONE_PAGE.replace("{title}", title).replace("{text}", text)
}

/// Something went wrong, said in words people can act on (the message is shown in the window).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleError(pub String);

impl std::fmt::Display for GoogleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for GoogleError {}

/// Google no longer accepts the saved sign-in (revoked, expired or changed password).
/// Python's `NeedsReconnect(GoogleError)`: check with `is_google_error` to match both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedsReconnect(pub String);

impl std::fmt::Display for NeedsReconnect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for NeedsReconnect {}

/// True for a `GoogleError` or a `NeedsReconnect` (Python: `isinstance(e, GoogleError)`).
pub fn is_google_error(e: &anyhow::Error) -> bool {
    e.downcast_ref::<GoogleError>().is_some() || e.downcast_ref::<NeedsReconnect>().is_some()
}

fn gerr(msg: &str) -> anyhow::Error {
    anyhow::Error::new(GoogleError(msg.to_string()))
}

/// Python's `str(value)` for JSON values.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        other => other.to_string(),
    }
}

/// Python truthiness of `d.get(key)`.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn get<'a>(d: &'a Value, key: &str) -> Option<&'a Value> {
    d.as_object().and_then(|o| o.get(key))
}

/// `float(tok.get("expires_in", 3600))`
fn expires_in(tok: &Value) -> f64 {
    match get(tok, "expires_in") {
        None => 3600.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(3600.0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(3600.0),
        Some(_) => 3600.0,
    }
}

/// (client_id, client_secret) or None when Yappr has no Google client set up.
/// Looks at the environment, then `<root>/google-client.json`, then the bundled client file.
pub fn load_client(root: Option<&Path>, bundled: Option<&Path>) -> Option<(String, String)> {
    if let Some(cid) = getenv("YAPPR_GOOGLE_CLIENT_ID") {
        return Some((cid.trim().to_string(), getenv("YAPPR_GOOGLE_CLIENT_SECRET").unwrap_or_default().trim().to_string()));
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Some(r) = root {
        paths.push(r.join(CLIENT_FILE));
    }
    if let Some(b) = bundled {
        paths.push(b.to_path_buf());
    }
    for p in paths {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = match std::fs::read(&p) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                log::warn!("{name} isn't a valid Google client file");
                continue;
            }
        };
        let raw = match std::str::from_utf8(&bytes).ok().and_then(|s| serde_json::from_str::<Value>(s).ok()) {
            Some(Value::Object(o)) => o,
            _ => {
                log::warn!("{name} isn't a valid Google client file");
                continue;
            }
        };
        // the downloaded file wraps it in {"installed": {...}}
        let c: &Map<String, Value> = match raw.get("installed") {
            Some(v) if truthy(Some(v)) => match v.as_object() {
                Some(o) => o,
                None => {
                    log::warn!("{name} isn't a valid Google client file");
                    continue;
                }
            },
            _ => &raw,
        };
        if truthy(c.get("client_id")) {
            let secret = c.get("client_secret").map(py_str).unwrap_or_default();
            return Some((py_str(&c["client_id"]), secret));
        }
    }
    None
}

fn token_urlsafe(nbytes: usize) -> String {
    let mut buf = vec![0u8; nbytes];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf)
}

/// (verifier, challenge) for PKCE with S256.
pub fn pkce_pair() -> (String, String) {
    let verifier: String = token_urlsafe(64).chars().take(96).collect();
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

/// The id_token came straight from Google's token endpoint over HTTPS, so reading it is enough.
fn email_from_id_token(id_token: &str) -> String {
    let Some(payload) = id_token.split('.').nth(1) else { return String::new() };
    // urlsafe_b64decode ignores characters outside the alphabet
    let clean: String = payload.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(clean.as_bytes()) else { return String::new() };
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(o)) => o.get("email").map(py_str).unwrap_or_default(),
        _ => String::new(),
    }
}

/// `urllib.parse.quote_plus`
fn quote_plus(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `urllib.parse.urlencode` over ordered pairs.
pub fn urlencode<K: AsRef<str>, V: AsRef<str>>(pairs: &[(K, V)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", quote_plus(k.as_ref()), quote_plus(v.as_ref()))).collect::<Vec<_>>().join("&")
}

/// `urllib.parse.unquote_plus` (invalid UTF-8 replaced).
fn unquote_plus(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match h {
                    Some(v) => {
                        out.push(v);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `urllib.parse.parse_qs` (blank values dropped), first value per key, keys in first-seen order.
fn parse_qs_first(q: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let Some((k, v)) = pair.split_once('=') else { continue };
        if v.is_empty() {
            continue;
        }
        let (k, v) = (unquote_plus(k), unquote_plus(v));
        if !out.iter().any(|(ek, _)| *ek == k) {
            out.push((k, v));
        }
    }
    out
}

fn agent(url: &str, timeout_s: f64) -> ureq::Agent {
    crate::net::builder(url)
        .max_redirects(0) // never carry a token elsewhere
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs_f64(timeout_s)))
        .build()
        .into()
}

/// POST a form; returns Google's JSON answer, `{"error": "http_<code>", ...}` on an HTTP error, or
/// `{"error": "network", ...}` when Google couldn't be reached (offline, DNS, TLS, a redirect).
pub fn post_form(url: &str, data: &[(&str, &str)], timeout_s: f64) -> anyhow::Result<Value> {
    let resp = agent(url, timeout_s)
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(urlencode(data));
    let mut resp = match resp {
        Ok(r) => r,
        Err(e) => return Ok(network_error(&e)),
    };
    let status = resp.status().as_u16();
    if (300..400).contains(&status) {
        return Ok(serde_json::json!({"error": "network", "detail": "URLError"}));
    }
    let body = match resp.body_mut().read_to_vec() {
        Ok(b) => b,
        Err(e) => return Ok(network_error(&e)),
    };
    if status >= 400 {
        let mut obj = match serde_json::from_slice::<Value>(if body.is_empty() { b"{}" } else { &body }) {
            Ok(Value::Object(o)) => o,
            _ => Map::new(),
        };
        obj.entry("error").or_insert_with(|| Value::String(format!("http_{status}")));
        return Ok(Value::Object(obj));
    }
    Ok(serde_json::from_slice(if body.is_empty() { b"{}" } else { &body })?)
}

fn network_error(e: &ureq::Error) -> Value {
    let detail = match e {
        ureq::Error::Timeout(_) => "TimeoutError",
        ureq::Error::Io(_) => "OSError",
        _ => "URLError",
    };
    serde_json::json!({"error": "network", "detail": detail})
}

/// `post(url, form) -> Google's JSON answer` (see `post_form`). Replaceable for tests.
pub type PostFn = Box<dyn Fn(&str, &[(&str, &str)]) -> anyhow::Result<Value> + Send + Sync>;
/// Opens a URL in the user's normal browser.
pub type OpenBrowserFn = Box<dyn Fn(&str) -> bool + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Caught {
    code: String,
    error: String,
}

fn send_page(stream: &mut TcpStream, title: &str, text: &str) {
    let body = done_page(title, text);
    let head = format!(
        "HTTP/1.0 200 OK\r\nServer: Yappr\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn send_error(stream: &mut TcpStream, code: u16, reason: &str, explain: &str) {
    let body = format!(
        "<!DOCTYPE HTML>\n<html lang=\"en\">\n    <head>\n        <meta charset=\"utf-8\">\n        <title>Error response</title>\n    </head>\n    <body>\n        <h1>Error response</h1>\n        <p>Error code: {code}</p>\n        <p>Message: {reason}.</p>\n        <p>Error code explanation: {code} - {explain}.</p>\n    </body>\n</html>\n"
    );
    let head = format!(
        "HTTP/1.0 {code} {reason}\r\nServer: Yappr\r\nConnection: close\r\nContent-Type: text/html;charset=utf-8\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

/// Takes the one redirect from Google's sign-in page. Returns the result once the request with the
/// right state arrived; anything else is answered and ignored. The query holds the one-time code:
/// it is never logged.
fn catch_one(mut stream: TcpStream, expected_state: &str) -> Option<Caught> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") && !buf.windows(2).any(|w| w == b"\n\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
        if buf.len() > 65536 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let line = text.lines().next().unwrap_or("");
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 2 {
        if !parts.is_empty() {
            send_error(&mut stream, 400, "Bad request", "Bad request syntax or unsupported method");
        }
        return None;
    }
    if parts[0] != "GET" {
        send_error(&mut stream, 501, "Unsupported method", "Server does not support this operation");
        return None;
    }
    let target = parts[1];
    let no_frag = target.split('#').next().unwrap_or("");
    let (path, query) = match no_frag.split_once('?') {
        Some((p, q)) => (p, q),
        None => (no_frag, ""),
    };
    let q = parse_qs_first(query);
    let qget = |k: &str| q.iter().find(|(qk, _)| qk == k).map(|(_, v)| v.clone());
    let state = qget("state");
    if path != "/" || state.is_none() {
        send_error(&mut stream, 404, "Not Found", "Nothing matches the given URI"); // favicon and anything else
        return None;
    }
    if state.as_deref() != Some(expected_state) {
        send_page(&mut stream, "That sign-in link is out of date", "Go back to Yappr and click Connect again.");
        return None; // keep waiting for the real one
    }
    let result = Caught { code: qget("code").unwrap_or_default(), error: qget("error").unwrap_or_default() };
    if !result.code.is_empty() {
        send_page(&mut stream, "Yappr is connected to Google", "You can close this tab and go back to Yappr.");
    } else {
        send_page(&mut stream, "Not connected", "Nothing was shared with Yappr. You can close this tab.");
    }
    Some(result)
}

/// The signed-in Google account, if any. Thread-safe.
pub struct GoogleAccount {
    pub root: Option<PathBuf>,
    /// The client file shipped with Yappr (Python's BUNDLED_CLIENT).
    pub bundled: Option<PathBuf>,
    kr: Arc<dyn Secrets>,
    pub open_browser: OpenBrowserFn,
    pub post: PostFn,
    pub auth_url: String,
    access: Mutex<Option<(String, Instant)>>, // (token, expires at)
    cancel: AtomicBool,
    problem: Mutex<String>, // set when Google stopped accepting the saved sign-in
}

impl GoogleAccount {
    /// Real browser opener and real Google endpoints are supplied by the app; tests pass fakes.
    pub fn new(root: Option<PathBuf>, bundled: Option<PathBuf>, secrets: Arc<dyn Secrets>, open_browser: OpenBrowserFn) -> GoogleAccount {
        GoogleAccount {
            root,
            bundled,
            kr: secrets,
            open_browser,
            post: Box::new(|url, data| post_form(url, data, 20.0)),
            auth_url: AUTH_URL.to_string(),
            access: Mutex::new(None),
            cancel: AtomicBool::new(false),
            problem: Mutex::new(String::new()),
        }
    }

    fn client(&self) -> Option<(String, String)> {
        load_client(self.root.as_deref(), self.bundled.as_deref())
    }

    fn refresh_token(&self) -> String {
        self.kr.get(KEYRING_SERVICE, KEYRING_USER).ok().flatten().unwrap_or_default()
    }

    pub fn configured(&self) -> bool {
        self.client().is_some()
    }

    pub fn connected(&self) -> bool {
        !self.refresh_token().is_empty()
    }

    /// Set when Google stopped accepting the saved sign-in; "" otherwise.
    pub fn problem(&self) -> String {
        self.problem.lock().clone()
    }

    /// Drop the cached access token (the next call refreshes it).
    pub fn forget_access_token(&self) {
        *self.access.lock() = None;
    }

    /// Run the sign-in; returns the account's email. Errors are `GoogleError` with a plain message.
    pub fn connect(&self, timeout_s: f64) -> anyhow::Result<String> {
        let Some((cid, csecret)) = self.client() else {
            return Err(gerr("Google sign-in isn't set up in this copy of Yappr yet. See the README, under Google Calendar."));
        };
        let (verifier, challenge) = pkce_pair();
        let state = token_urlsafe(24);
        self.cancel.store(false, Ordering::SeqCst);
        let srv = TcpListener::bind(("127.0.0.1", 0))?;
        srv.set_nonblocking(true)?;
        let redirect = format!("http://127.0.0.1:{}", srv.local_addr()?.port());
        let scope = SCOPES.join(" ");
        let url = format!(
            "{}?{}",
            self.auth_url,
            urlencode(&[
                ("client_id", cid.as_str()),
                ("redirect_uri", redirect.as_str()),
                ("response_type", "code"),
                ("scope", scope.as_str()),
                ("code_challenge", challenge.as_str()),
                ("code_challenge_method", "S256"),
                ("state", state.as_str()),
                ("access_type", "offline"),
                ("prompt", "consent"),
            ])
        );
        (self.open_browser)(&url);
        let end = Instant::now() + Duration::from_secs_f64(timeout_s.max(0.0));
        let result = loop {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(gerr("Connecting was cancelled."));
            }
            if Instant::now() > end {
                return Err(gerr("Google didn't answer in time. Click Connect to try again."));
            }
            // handle_request with a 0.5 s timeout: wait up to 0.5 s for one connection
            let wait_end = Instant::now() + Duration::from_millis(500);
            let mut got = None;
            while Instant::now() < wait_end {
                match srv.accept() {
                    Ok((stream, _)) => {
                        got = Some(catch_one(stream, &state));
                        break;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(20)),
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
            if let Some(Some(r)) = got {
                break r;
            }
        };
        drop(srv);
        if result.code.is_empty() {
            if result.error == "access_denied" {
                return Err(gerr("Not connected: Google sign-in was cancelled."));
            }
            return Err(gerr("Google didn't let Yappr connect. Try again."));
        }
        let tok = (self.post)(
            TOKEN_URL,
            &[
                ("code", result.code.as_str()),
                ("client_id", cid.as_str()),
                ("client_secret", csecret.as_str()),
                ("redirect_uri", redirect.as_str()),
                ("grant_type", "authorization_code"),
                ("code_verifier", verifier.as_str()),
            ],
        )?;
        if get(&tok, "error").and_then(Value::as_str) == Some("network") {
            return Err(gerr("Couldn't reach Google. Check your internet connection and try again."));
        }
        if truthy(get(&tok, "error")) || !truthy(get(&tok, "refresh_token")) {
            log::warn!("google token exchange failed: {}", get(&tok, "error").map(py_str).unwrap_or_else(|| "None".into()));
            return Err(gerr("Google didn't finish connecting. Click Connect to try again."));
        }
        let refresh = py_str(&tok["refresh_token"]);
        let scope = get(&tok, "scope").map(py_str).unwrap_or_default();
        if !scope.split_whitespace().any(|s| s == CALENDAR_SCOPE) {
            self.revoke(&refresh); // partial grant: don't keep something that can't do the job
            return Err(gerr("Yappr needs the box that lets it see your calendar ticked. Click Connect and tick it."));
        }
        if self.kr.set(KEYRING_SERVICE, KEYRING_USER, &refresh).is_err() {
            return Err(gerr("Windows wouldn't let Yappr save the sign-in in Credential Manager."));
        }
        {
            let mut access = self.access.lock();
            *access = if truthy(get(&tok, "access_token")) {
                Some((py_str(&tok["access_token"]), deadline(expires_in(&tok) - 60.0)))
            } else {
                None
            };
            self.problem.lock().clear();
        }
        Ok(email_from_id_token(&get(&tok, "id_token").map(py_str).unwrap_or_default()))
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// A valid access token, refreshed when needed. `NeedsReconnect` when Google revoked the sign-in.
    pub fn access_token(&self) -> anyhow::Result<String> {
        {
            let access = self.access.lock();
            if let Some((tok, until)) = access.as_ref() {
                if Instant::now() < *until {
                    return Ok(tok.clone());
                }
            }
        }
        let rt = self.refresh_token();
        if rt.is_empty() {
            return Err(gerr("Not connected to Google."));
        }
        let Some((cid, csecret)) = self.client() else {
            return Err(gerr("Google sign-in isn't set up in this copy of Yappr."));
        };
        let tok = (self.post)(
            TOKEN_URL,
            &[("refresh_token", rt.as_str()), ("client_id", cid.as_str()), ("client_secret", csecret.as_str()), ("grant_type", "refresh_token")],
        )?;
        if get(&tok, "error").and_then(Value::as_str) == Some("invalid_grant") {
            let msg = "Google stopped accepting Yappr's sign-in. Click Connect to sign in again.";
            *self.problem.lock() = msg.to_string();
            return Err(anyhow::Error::new(NeedsReconnect(msg.to_string())));
        }
        if truthy(get(&tok, "error")) || !truthy(get(&tok, "access_token")) {
            return Err(gerr("Couldn't reach Google. Check your internet connection."));
        }
        let mut access = self.access.lock();
        let token = py_str(&tok["access_token"]);
        *access = Some((token.clone(), deadline(expires_in(&tok) - 60.0)));
        self.problem.lock().clear();
        Ok(token)
    }

    /// GET a Google API URL with the access token (timeout 20 s); refreshes once on a 401.
    pub fn get_json(&self, url: &str, params: &[(String, String)]) -> anyhow::Result<Value> {
        self.get_json_timeout(url, params, 20.0)
    }

    pub fn get_json_timeout(&self, url: &str, params: &[(String, String)], timeout_s: f64) -> anyhow::Result<Value> {
        let full = format!("{url}?{}", urlencode(params));
        let agent = agent(&full, timeout_s);
        for attempt in 0..2 {
            let token = self.access_token()?;
            let resp = agent.get(&full).header("Authorization", &format!("Bearer {token}")).call();
            let mut resp = match resp {
                Ok(r) => r,
                Err(_) => return Err(gerr("Couldn't reach Google. Check your internet connection.")),
            };
            let code = resp.status().as_u16();
            if (300..400).contains(&code) {
                return Err(gerr("Couldn't reach Google. Check your internet connection."));
            }
            if code >= 400 {
                if code == 401 && attempt == 0 {
                    self.forget_access_token(); // expired early: refresh once and retry
                    continue;
                }
                if code == 403 {
                    return Err(gerr("Google says Yappr can't read this calendar. Click Connect and allow calendar access."));
                }
                return Err(gerr(&format!("Google Calendar answered with an error (HTTP {code}).")));
            }
            let body = match resp.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec() {
                Ok(b) => b,
                Err(_) => return Err(gerr("Couldn't reach Google. Check your internet connection.")),
            };
            return Ok(serde_json::from_slice(&body)?);
        }
        Err(gerr("Google didn't accept Yappr's sign-in."))
    }

    fn revoke(&self, token: &str) {
        if let Err(e) = (self.post)(REVOKE_URL, &[("token", token)]) {
            // offline: still forget it locally
            log::warn!("google revoke failed: {}", e.root_cause().to_string().split(':').next().unwrap_or("error"));
        }
    }

    pub fn disconnect(&self) {
        let rt = self.refresh_token();
        if !rt.is_empty() {
            self.revoke(&rt); // revoking the refresh token also ends its access tokens
        }
        let _ = self.kr.delete(KEYRING_SERVICE, KEYRING_USER);
        *self.access.lock() = None;
        self.problem.lock().clear();
    }
}

fn deadline(secs: f64) -> Instant {
    let now = Instant::now();
    if secs >= 0.0 {
        now + Duration::from_secs_f64(secs.min(1e9))
    } else {
        now.checked_sub(Duration::from_secs_f64((-secs).min(1e9))).unwrap_or(now)
    }
}

/// The calendar watcher reads Google Calendar through the signed-in account.
impl crate::calendar::JsonGetter for GoogleAccount {
    fn get_json(&self, url: &str, params: &[(String, String)]) -> anyhow::Result<Value> {
        GoogleAccount::get_json(self, url, params)
    }
    fn connected(&self) -> bool {
        GoogleAccount::connected(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MemorySecrets;
    use std::collections::HashMap;

    /// The tests change YAPPR_GOOGLE_CLIENT_* in the (shared) process environment: one at a time.
    static ENV: Mutex<()> = Mutex::new(());

    fn client_env() -> parking_lot::MutexGuard<'static, ()> {
        let g = ENV.lock();
        std::env::set_var("YAPPR_GOOGLE_CLIENT_ID", "cid.apps.googleusercontent.com");
        std::env::set_var("YAPPR_GOOGLE_CLIENT_SECRET", "not-really-secret");
        g
    }

    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("yappr-goog-{}-{}", std::process::id(), rand::random::<u32>()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn id_token(email: &str) -> String {
        let body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(serde_json::json!({"email": email}).to_string());
        format!("x.{body}.y")
    }

    type Form = HashMap<String, String>;
    type ComeBack = Box<dyn Fn(&Form) -> Vec<(String, String)> + Send + Sync>;

    fn query_map(url: &str) -> Form {
        parse_qs_first(url.split_once('?').map(|x| x.1).unwrap_or("")).into_iter().collect()
    }

    /// Stands in for the browser + Google's token endpoint.
    #[derive(Default)]
    struct FakeGoogle {
        scope: String,
        wrong_state_first: bool,
        come_back: Option<ComeBack>,
        auth: Mutex<Option<Form>>,
        posts: Mutex<Vec<(String, Form)>>,
        pages: Mutex<Vec<String>>,
        thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    }

    impl FakeGoogle {
        fn new() -> Arc<FakeGoogle> {
            Arc::new(FakeGoogle { scope: format!("openid email {CALENDAR_SCOPE}"), ..Default::default() })
        }

        fn get(&self, auth: &Form, params: &[(String, String)]) {
            let url = format!("{}/?{}", auth["redirect_uri"], urlencode(params));
            let mut r = ureq::get(&url).call().unwrap();
            self.pages.lock().push(r.body_mut().read_to_string().unwrap());
        }

        fn open_browser(self: &Arc<Self>, url: &str) -> bool {
            let auth = query_map(url);
            *self.auth.lock() = Some(auth.clone());
            let me = self.clone();
            let h = std::thread::spawn(move || {
                if me.wrong_state_first {
                    me.get(&auth, &[("code".into(), "evil".into()), ("state".into(), "not-the-state".into())]);
                }
                let params = match &me.come_back {
                    Some(f) => f(&auth),
                    None => vec![("code".into(), "the-code".into()), ("state".into(), auth["state"].clone())],
                };
                me.get(&auth, &params);
            });
            *self.thread.lock() = Some(h);
            true
        }

        fn post(&self, url: &str, data: &[(&str, &str)]) -> anyhow::Result<Value> {
            let form: Form = data.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            self.posts.lock().push((url.to_string(), form.clone()));
            if url == TOKEN_URL && form["grant_type"] == "authorization_code" {
                return Ok(serde_json::json!({"access_token": "at1", "expires_in": 3600, "refresh_token": "rt1",
                    "scope": self.scope, "id_token": id_token("me@example.com")}));
            }
            if url == TOKEN_URL {
                return Ok(serde_json::json!({"access_token": "at2", "expires_in": 3600}));
            }
            Ok(serde_json::json!({}))
        }
    }

    fn account(fake: &Arc<FakeGoogle>, kr: Arc<MemorySecrets>) -> GoogleAccount {
        let (f1, f2) = (fake.clone(), fake.clone());
        let mut g = GoogleAccount::new(None, None, kr, Box::new(move |u| f1.open_browser(u)));
        g.post = Box::new(move |u, d| f2.post(u, d));
        g
    }

    fn rt_store(kr: &MemorySecrets) -> HashMap<(String, String), String> {
        kr.0.lock().clone()
    }

    fn form(pairs: &[(&str, &str)]) -> Form {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn msg(e: &anyhow::Error) -> String {
        assert!(is_google_error(e), "not a GoogleError: {e}");
        e.to_string()
    }

    // ---------------------------------------------------------------- sign-in
    #[test]
    fn connect_saves_refresh_token_and_uses_pkce() {
        let _env = client_env();
        let fake = FakeGoogle::new();
        let kr = Arc::new(MemorySecrets::default());
        let g = account(&fake, kr.clone());
        assert_eq!(g.connect(10.0).unwrap(), "me@example.com");
        let a = fake.auth.lock().clone().unwrap();
        assert!(a["redirect_uri"].starts_with("http://127.0.0.1:") && a["code_challenge_method"] == "S256");
        let scopes: std::collections::HashSet<&str> = a["scope"].split_whitespace().collect();
        assert_eq!(scopes, ["openid", "email", CALENDAR_SCOPE].into_iter().collect()); // read-only, nothing more
        assert_eq!(a["access_type"], "offline");
        let data = fake.posts.lock()[0].1.clone();
        let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(data["code_verifier"].as_bytes()));
        assert!(challenge == a["code_challenge"] && data["code"] == "the-code" && data["redirect_uri"] == a["redirect_uri"]);
        assert_eq!(rt_store(&kr), [(("Yappr".to_string(), "google-refresh-token".to_string()), "rt1".to_string())].into_iter().collect());
        assert!(g.connected() && g.access_token().unwrap() == "at1"); // cached; no refresh call
        assert_eq!(fake.posts.lock().len(), 1);
        fake.thread.lock().take().unwrap().join().unwrap();
        assert!(fake.pages.lock().last().unwrap().contains("connected"));
    }

    #[test]
    fn wrong_state_is_ignored() {
        let _env = client_env();
        let fake = Arc::new(FakeGoogle { scope: format!("openid email {CALENDAR_SCOPE}"), wrong_state_first: true, ..Default::default() });
        let g = account(&fake, Arc::new(MemorySecrets::default()));
        g.connect(10.0).unwrap();
        assert!(fake.posts.lock().iter().all(|(_, d)| d.get("code").map(String::as_str) != Some("evil")));
        assert!(fake.pages.lock()[0].contains("out of date"));
    }

    #[test]
    fn cancelled_on_google() {
        let _env = client_env();
        let fake = Arc::new(FakeGoogle {
            scope: format!("openid email {CALENDAR_SCOPE}"),
            come_back: Some(Box::new(|auth| vec![("error".into(), "access_denied".into()), ("state".into(), auth["state"].clone())])),
            ..Default::default()
        });
        let g = account(&fake, Arc::new(MemorySecrets::default()));
        let e = g.connect(10.0).unwrap_err();
        assert!(msg(&e).contains("cancelled"));
        assert!(!g.connected() && fake.posts.lock().is_empty());
    }

    #[test]
    fn calendar_box_unticked_is_not_kept() {
        let _env = client_env();
        let fake = Arc::new(FakeGoogle { scope: "openid email".into(), ..Default::default() });
        let g = account(&fake, Arc::new(MemorySecrets::default()));
        let e = g.connect(10.0).unwrap_err();
        assert!(msg(&e).contains("calendar"));
        assert!(!g.connected());
        assert_eq!(fake.posts.lock().last().unwrap(), &(REVOKE_URL.to_string(), form(&[("token", "rt1")])));
    }

    #[test]
    fn no_client_id_says_so() {
        let _env = client_env();
        std::env::remove_var("YAPPR_GOOGLE_CLIENT_ID");
        let d = tmp();
        let g = GoogleAccount::new(Some(d.clone()), Some(d.join("none.json")), Arc::new(MemorySecrets::default()), Box::new(|_| true));
        assert!(!g.configured());
        let e = g.connect(300.0).unwrap_err();
        assert!(msg(&e).contains("isn't set up"));
    }

    #[test]
    fn client_file_from_google_cloud() {
        let _env = client_env();
        std::env::remove_var("YAPPR_GOOGLE_CLIENT_ID");
        let d = tmp();
        std::fs::write(d.join("google-client.json"), r#"{"installed": {"client_id": "abc", "client_secret": "s"}}"#).unwrap();
        assert_eq!(load_client(Some(&d), None), Some(("abc".into(), "s".into())));
    }

    #[test]
    fn refresh_and_revoked() {
        let _env = client_env();
        let fake = FakeGoogle::new();
        let kr = Arc::new(MemorySecrets::default());
        kr.set("Yappr", "google-refresh-token", "rt1").unwrap();
        let mut g = account(&fake, kr);
        assert_eq!(g.access_token().unwrap(), "at2");
        g.forget_access_token();
        g.post = Box::new(|_, _| Ok(serde_json::json!({"error": "invalid_grant"})));
        let e = g.access_token().unwrap_err();
        assert!(e.downcast_ref::<NeedsReconnect>().is_some());
        assert!(g.problem().contains("sign in again"));
    }

    #[test]
    fn offline_is_a_plain_message() {
        let _env = client_env();
        let fake = FakeGoogle::new();
        let kr = Arc::new(MemorySecrets::default());
        kr.set("Yappr", "google-refresh-token", "rt1").unwrap();
        let mut g = account(&fake, kr);
        g.post = Box::new(|_, _| Ok(serde_json::json!({"error": "network"})));
        let e = g.access_token().unwrap_err();
        assert!(msg(&e).contains("internet"));
    }

    #[test]
    fn disconnect_revokes_and_forgets() {
        let _env = client_env();
        let fake = FakeGoogle::new();
        let kr = Arc::new(MemorySecrets::default());
        kr.set("Yappr", "google-refresh-token", "rt1").unwrap();
        let g = account(&fake, kr.clone());
        g.disconnect();
        assert_eq!(*fake.posts.lock(), vec![(REVOKE_URL.to_string(), form(&[("token", "rt1")]))]);
        assert!(!g.connected() && rt_store(&kr).is_empty());
    }

    // ---------------------------------------------------------------- extra: HTTP behaviour against a local stub
    /// Serves `responses` in order (status, extra headers, body) and records each request's head.
    fn stub(responses: Vec<(u16, &'static str, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        std::thread::spawn(move || {
            for (status, headers, body) in responses {
                let Ok((mut s, _)) = l.accept() else { return };
                let mut buf = Vec::new();
                let mut c = [0u8; 4096];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut c) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&c[..n]),
                    }
                }
                // read the body too: closing with unread data makes Windows reset the connection
                let head = String::from_utf8_lossy(&buf).into_owned();
                let head_len = head.find("\r\n\r\n").map(|i| i + 4).unwrap_or(buf.len());
                let want = head
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                    .unwrap_or(0);
                while buf.len() < head_len + want {
                    match s.read(&mut c) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&c[..n]),
                    }
                }
                s2.lock().push(String::from_utf8_lossy(&buf).into_owned());
                let resp = format!("HTTP/1.1 {status} X\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = s.write_all(resp.as_bytes());
            }
        });
        (base, seen)
    }

    fn connected_account() -> (GoogleAccount, Arc<std::sync::atomic::AtomicUsize>) {
        let kr = Arc::new(MemorySecrets::default());
        kr.set("Yappr", "google-refresh-token", "rt1").unwrap();
        let mut g = GoogleAccount::new(None, None, kr, Box::new(|_| true));
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n2 = n.clone();
        g.post = Box::new(move |_, _| {
            let i = n2.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::json!({"access_token": format!("at{i}"), "expires_in": 3600}))
        });
        (g, n)
    }

    #[test]
    fn get_json_refreshes_once_on_401() {
        let _env = client_env();
        let (base, seen) = stub(vec![(401, "", ""), (200, "Content-Type: application/json\r\n", r#"{"items": [1]}"#)]);
        let (g, n) = connected_account();
        let v = g.get_json(&format!("{base}/cal"), &[("timeMin".into(), "a b".into())]).unwrap();
        assert_eq!(v, serde_json::json!({"items": [1]}));
        assert_eq!(n.load(Ordering::SeqCst), 2);
        let seen = seen.lock();
        assert!(seen[0].starts_with("GET /cal?timeMin=a+b ") && seen[0].contains("Bearer at0"));
        assert!(seen[1].contains("Bearer at1"));
    }

    #[test]
    fn get_json_403_and_other_errors_and_redirects() {
        let _env = client_env();
        let (base, _) = stub(vec![(403, "", ""), (500, "", ""), (302, "Location: http://example.com/\r\n", "")]);
        let (g, _) = connected_account();
        let e = g.get_json(&format!("{base}/x"), &[]).unwrap_err();
        assert_eq!(msg(&e), "Google says Yappr can't read this calendar. Click Connect and allow calendar access.");
        let e = g.get_json(&format!("{base}/x"), &[]).unwrap_err();
        assert_eq!(msg(&e), "Google Calendar answered with an error (HTTP 500).");
        let e = g.get_json(&format!("{base}/x"), &[]).unwrap_err();
        assert_eq!(msg(&e), "Couldn't reach Google. Check your internet connection.");
    }

    #[test]
    fn post_form_answers_like_python() {
        let (base, seen) = stub(vec![
            (200, "", ""),
            (400, "", r#"{"error": "invalid_grant"}"#),
            (500, "", "oops"),
            (302, "Location: http://example.com/\r\n", ""),
        ]);
        let u = format!("{base}/token");
        assert_eq!(post_form(&u, &[("token", "a/b c")], 5.0).unwrap(), serde_json::json!({}));
        assert!(seen.lock()[0].contains("application/x-www-form-urlencoded"));
        assert_eq!(post_form(&u, &[], 5.0).unwrap(), serde_json::json!({"error": "invalid_grant"}));
        assert_eq!(post_form(&u, &[], 5.0).unwrap(), serde_json::json!({"error": "http_500"}));
        assert_eq!(post_form(&u, &[], 5.0).unwrap()["error"], "network");
        // nothing listening
        let dead = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = dead.local_addr().unwrap().port();
        drop(dead);
        assert_eq!(post_form(&format!("http://127.0.0.1:{port}/"), &[], 5.0).unwrap()["error"], "network");
    }

    #[test]
    fn catcher_404s_other_paths_and_keeps_waiting() {
        let _env = client_env();
        let urls: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let u2 = urls.clone();
        let mut g = GoogleAccount::new(None, None, Arc::new(MemorySecrets::default()), Box::new(move |u| {
            let auth = query_map(u);
            *u2.lock() = Some(u.to_string());
            std::thread::spawn(move || {
                let r = auth["redirect_uri"].clone();
                let fav = ureq::get(&format!("{r}/favicon.ico")).call();
                assert!(matches!(fav, Err(ureq::Error::StatusCode(404))));
                let no_state = ureq::get(&format!("{r}/?code=x")).call();
                assert!(matches!(no_state, Err(ureq::Error::StatusCode(404))));
                let mut ok = ureq::get(&format!("{r}/?state={}&error=server_error", auth["state"])).call().unwrap();
                assert!(ok.body_mut().read_to_string().unwrap().contains("Nothing was shared with Yappr"));
            });
            true
        }));
        g.post = Box::new(|_, _| panic!("no token exchange without a code"));
        let e = g.connect(10.0).unwrap_err();
        assert_eq!(msg(&e), "Google didn't let Yappr connect. Try again.");
        let url = urls.lock().clone().unwrap();
        assert!(url.starts_with(AUTH_URL) && url.contains("prompt=consent") && url.contains("response_type=code"));
    }

    #[test]
    fn connect_times_out_and_cancels() {
        let _env = client_env();
        let g = GoogleAccount::new(None, None, Arc::new(MemorySecrets::default()), Box::new(|_| true));
        assert_eq!(msg(&g.connect(0.2).unwrap_err()), "Google didn't answer in time. Click Connect to try again.");
        let g = Arc::new(g);
        let g2 = g.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            g2.cancel();
        });
        assert_eq!(msg(&g.connect(30.0).unwrap_err()), "Connecting was cancelled.");
    }

    #[test]
    fn pkce_and_id_token() {
        let (v, c) = pkce_pair();
        assert_eq!(v.len(), 86);
        assert_eq!(c, base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes())));
        assert_eq!(email_from_id_token(&id_token("a@b.c")), "a@b.c");
        assert_eq!(email_from_id_token("garbage"), "");
        assert_eq!(urlencode(&[("a b", "x/y+z~")]), "a+b=x%2Fy%2Bz~");
    }
}
