//! AI chat clients (port of yappr/llm.py): an OpenAI-compatible client, a Claude client over the
//! Messages API, a local usage/cost log, and `plain_error` (from api.py).
//!
//! Text only. API keys travel in headers, so redirects are never followed (the key would go with them),
//! and plain http is allowed only for a model server on this computer.

use crate::pyfmt;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The error every chat failure is reported as (Python's `LLMError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmError(pub String);

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LlmError {}

fn err<T>(msg: impl Into<String>) -> anyhow::Result<T> {
    Err(LlmError(msg.into()).into())
}

/// The system prompt: one text, or parts (the first is long and fixed, cached where the provider
/// supports it; the rest change between calls, e.g. the user's dictionary).
#[derive(Clone, Debug, PartialEq)]
pub enum System {
    Text(String),
    Parts(Vec<String>),
}

impl From<&str> for System {
    fn from(s: &str) -> Self {
        System::Text(s.to_string())
    }
}
impl From<String> for System {
    fn from(s: String) -> Self {
        System::Text(s)
    }
}
impl From<Vec<String>> for System {
    fn from(v: Vec<String>) -> Self {
        System::Parts(v)
    }
}

/// A chat model: the Cleaner and the meeting summary talk to this.
pub trait Chat: Send + Sync {
    fn available(&self) -> bool;
    fn chat(
        &self,
        system: &System,
        user: &str,
        kind: &str,
        timeout_s: f64,
        model: Option<&str>,
        max_tokens: Option<u32>,
    ) -> anyhow::Result<String>;
}

const LOCAL_HOSTS: &[&str] = &["localhost", "127.0.0.1", "::1"];

/// Python's `urllib.parse.urlsplit(url)` -> (scheme, hostname) for the parts `base_url_problem` needs.
fn split_url(url: &str) -> Result<(String, String), ()> {
    // scheme: letters/digits/+-. starting with a letter, followed by ':'
    let (scheme, rest) = match url.find(':') {
        Some(i)
            if i > 0
                && url[..i].chars().next().unwrap().is_ascii_alphabetic()
                && url[..i].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) =>
        {
            (url[..i].to_ascii_lowercase(), &url[i + 1..])
        }
        _ => (String::new(), url),
    };
    let Some(after) = rest.strip_prefix("//") else { return Ok((scheme, String::new())) };
    let end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let netloc = &after[..end];
    if netloc.contains('[') != netloc.contains(']') {
        return Err(()); // "Invalid IPv6 URL"
    }
    let hostport = netloc.rsplit_once('@').map(|(_, h)| h).unwrap_or(netloc);
    let host = if let Some(r) = hostport.strip_prefix('[') {
        r.split(']').next().unwrap_or("").to_string()
    } else {
        hostport.split(':').next().unwrap_or("").to_string()
    };
    // a port that isn't a number makes .port raise, but .hostname (all Python reads here) is fine
    Ok((scheme, host.to_lowercase()))
}

/// Why the API key must not be sent to this base URL, or None if it's fine.
///
/// The key travels in a request header, so it needs an encrypted connection. Plain http is allowed
/// only for a model server on this computer (Ollama, LM Studio, ...), where nothing crosses the network.
pub fn base_url_problem(url: &str) -> Option<&'static str> {
    let Ok((scheme, host)) = split_url(url.trim()) else { return Some("Base URL is not a valid address") };
    if host.is_empty() {
        return Some("Base URL is not a valid address");
    }
    if scheme == "https" {
        return None;
    }
    if scheme == "http" && LOCAL_HOSTS.contains(&host.as_str()) {
        return None;
    }
    Some("Base URL must start with https:// (plain http is allowed only for localhost)")
}

/// Writes usage.jsonl records (the same fields and cost formula as the Python app).
pub struct UsageLog {
    pub path: PathBuf,
    pub price_in: f64,
    pub price_out: f64,
    lock: Mutex<()>,
}

impl UsageLog {
    pub fn new(path: PathBuf, price_in: f64, price_out: f64) -> Self {
        UsageLog { path, price_in, price_out, lock: Mutex::new(()) }
    }

    /// Cached input is billed at 0.1x to read and 2x to write (1-hour cache).
    pub fn cost(&self, tin: u64, tout: u64, cache_read: u64, cache_write: u64) -> f64 {
        (tin as f64 + cache_read as f64 * 0.1 + cache_write as f64 * 2.0) / 1e6 * self.price_in
            + tout as f64 / 1e6 * self.price_out
    }

    #[allow(clippy::too_many_arguments)]
    pub fn log(&self, kind: &str, model: &str, tin: u64, tout: u64, secs: f64, cache_read: u64, cache_write: u64) {
        let cost = self.cost(tin, tout, cache_read, cache_write);
        let mut rec = Map::new();
        rec.insert("ts".into(), Value::String(pyfmt::utc_now_iso()));
        rec.insert("kind".into(), Value::String(kind.into()));
        rec.insert("model".into(), Value::String(model.into()));
        rec.insert("in".into(), json!(tin));
        rec.insert("out".into(), json!(tout));
        rec.insert("usd".into(), json!(pyfmt::py_round(cost, 6)));
        rec.insert("secs".into(), json!(pyfmt::py_round(secs, 2)));
        if cache_read > 0 || cache_write > 0 {
            rec.insert("cache_read".into(), json!(cache_read));
            rec.insert("cache_write".into(), json!(cache_write));
        }
        let line = pyfmt::dumps(&Value::Object(rec), true) + "\n";
        let _g = self.lock.lock();
        if let Err(e) = pyfmt::append_text(&self.path, &line) {
            log::warn!("usage log not written: {e}");
        }
    }
}

fn agent(url: &str, timeout_s: f64) -> ureq::Agent {
    let t = Duration::from_secs_f64(timeout_s.max(0.001));
    crate::net::builder(url)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(t))
        .build()
        .into()
}

fn is_timeout(e: &ureq::Error) -> bool {
    match e {
        ureq::Error::Timeout(_) => true,
        ureq::Error::Io(io) => io.kind() == std::io::ErrorKind::TimedOut || io.kind() == std::io::ErrorKind::WouldBlock,
        _ => false,
    }
}

/// OpenAI-compatible chat completions (any provider with that API, incl. local servers).
pub struct OpenAiClient {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub usage: UsageLog,
}

impl OpenAiClient {
    pub fn new(base_url: &str, api_key: &str, model: &str, price_in: f64, price_out: f64, usage_log: &Path) -> Self {
        OpenAiClient {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            model: model.to_string(),
            usage: UsageLog::new(usage_log.to_path_buf(), price_in, price_out),
        }
    }
}

impl Chat for OpenAiClient {
    fn available(&self) -> bool {
        !self.api_key.is_empty() && !self.base_url.is_empty() && !self.model.is_empty()
    }

    fn chat(&self, system: &System, user: &str, kind: &str, timeout_s: f64, model: Option<&str>, max_tokens: Option<u32>) -> anyhow::Result<String> {
        if !self.available() {
            return err("no API key configured");
        }
        let system = match system {
            System::Text(s) => s.clone(),
            System::Parts(p) => p.iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join("\n\n"),
        };
        if let Some(p) = base_url_problem(&self.base_url) {
            return err(p);
        }
        let model = model.filter(|m| !m.is_empty()).unwrap_or(&self.model).to_string();
        let mut body = Map::new();
        body.insert("model".into(), json!(model));
        body.insert("messages".into(), json!([{"role": "system", "content": system}, {"role": "user", "content": user}]));
        body.insert("temperature".into(), json!(0));
        if let Some(mt) = max_tokens.filter(|m| *m > 0) {
            body.insert("max_tokens".into(), json!(mt));
        }
        let t = Instant::now();
        let res = agent(&self.base_url, timeout_s)
            .post(format!("{}/chat/completions", self.base_url))
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .send(pyfmt::dumps(&Value::Object(body), true).as_bytes());
        let mut resp = match res {
            Ok(r) => r,
            Err(e) if is_timeout(&e) => return err("timed out"),
            Err(e) => return err(format!("<urlopen error {}>", crate::net::reason(&e))),
        };
        let code = resp.status().as_u16();
        if (300..400).contains(&code) {
            return err(format!(
                "<urlopen error the server tried to redirect (HTTP {code}); not following it with your API key>"
            ));
        }
        let raw = match resp.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec() {
            Ok(b) => b,
            Err(e) if is_timeout(&e) => return err("timed out"),
            Err(e) => return err(e.to_string()),
        };
        if code >= 400 {
            let detail = pyfmt::take_chars(&String::from_utf8_lossy(&raw), 300);
            return err(format!("HTTP {code}: {detail}"));
        }
        let data: Value = match std::str::from_utf8(&raw).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(s).map_err(|e| e.to_string())) {
            Ok(v) => v,
            Err(e) => return err(e),
        };
        let text = match data.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("message")).and_then(|m| m.get("content")) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) => String::new(),
            _ => return err(format!("unexpected response: {}", pyfmt::take_chars(&pyfmt::repr(&data), 200))),
        };
        let usage = data.get("usage").cloned().unwrap_or(Value::Null);
        let n = |k: &str| usage.get(k).and_then(Value::as_u64).unwrap_or(0);
        self.usage.log(kind, &model, n("prompt_tokens"), n("completion_tokens"), t.elapsed().as_secs_f64(), 0, 0);
        Ok(text.trim().to_string())
    }
}

pub const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
pub const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Claude over the Messages API. Text in, text out.
///
/// `kind` decides how much the model thinks: dictation cleanup is a quick rewrite, so thinking is
/// off and effort low (fast); meeting summaries keep adaptive thinking on.
pub struct ClaudeClient {
    pub api_key: String,
    pub model: String,
    pub usage: UsageLog,
    /// The Messages endpoint (tests point it at a local stub).
    pub url: String,
    /// Backoff before the one retry (seconds), when the server doesn't say how long to wait.
    pub retry_backoff_s: f64,
}

impl ClaudeClient {
    pub fn new(api_key: &str, model: &str, price_in: f64, price_out: f64, usage_log: &Path) -> Self {
        ClaudeClient {
            api_key: api_key.to_string(),
            model: model.to_string(),
            usage: UsageLog::new(usage_log.to_path_buf(), price_in, price_out),
            url: ANTHROPIC_URL.to_string(),
            retry_backoff_s: 0.5,
        }
    }

    /// The JSON body the Anthropic SDK sends for `messages.create(**params)`.
    pub fn request_body(&self, system: &System, user: &str, kind: &str, model: Option<&str>, max_tokens: Option<u32>) -> Value {
        let model = model.filter(|m| !m.is_empty()).unwrap_or(&self.model);
        let system = match system {
            System::Text(s) => Value::String(s.clone()),
            System::Parts(p) => {
                let mut blocks = Vec::new();
                if let Some(first) = p.first() {
                    blocks.push(json!({"type": "text", "text": first, "cache_control": {"type": "ephemeral", "ttl": "1h"}}));
                }
                for part in p.iter().skip(1).filter(|x| !x.is_empty()) {
                    blocks.push(json!({"type": "text", "text": part}));
                }
                Value::Array(blocks)
            }
        };
        let mut body = Map::new();
        body.insert("max_tokens".into(), json!(max_tokens.filter(|m| *m > 0).unwrap_or(16000)));
        body.insert("messages".into(), json!([{"role": "user", "content": user}]));
        body.insert("model".into(), json!(model));
        body.insert("system".into(), system);
        if kind == "dictation" || kind == "test" {
            body.insert("thinking".into(), json!({"type": "disabled"}));
            body.insert("output_config".into(), json!({"effort": "low"}));
        }
        Value::Object(body)
    }

    fn send_once(&self, body: &[u8], timeout_s: f64) -> Result<(u16, Option<String>, Vec<u8>), ureq::Error> {
        let mut resp = agent(&self.url, timeout_s)
            .post(&self.url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .send(body)?;
        let code = resp.status().as_u16();
        let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let raw = resp.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec()?;
        Ok((code, retry_after, raw))
    }
}

/// The SDK's error message for a status error: "Error code: N - <python repr of the JSON body>".
fn status_message(code: u16, raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let text = text.trim();
    match serde_json::from_str::<Value>(text) {
        Ok(v) => format!("Error code: {code} - {}", pyfmt::repr(&v)),
        Err(_) if !text.is_empty() => text.to_string(),
        Err(_) => format!("Error code: {code}"),
    }
}

fn should_retry(code: u16) -> bool {
    code == 408 || code == 409 || code == 429 || code >= 500
}

impl Chat for ClaudeClient {
    fn available(&self) -> bool {
        !self.api_key.is_empty() && !self.model.is_empty()
    }

    fn chat(&self, system: &System, user: &str, kind: &str, timeout_s: f64, model: Option<&str>, max_tokens: Option<u32>) -> anyhow::Result<String> {
        if !self.available() {
            return err("no API key configured");
        }
        let body = self.request_body(system, user, kind, model, max_tokens);
        let model_used = body["model"].as_str().unwrap_or_default().to_string();
        let bytes = serde_json::to_vec(&body)?;
        let t = Instant::now();
        let mut attempt = 0;
        let (code, raw) = loop {
            let r = self.send_once(&bytes, timeout_s);
            let retry_wait = match &r {
                Ok((code, ra, _)) if should_retry(*code) => {
                    let server = ra.as_deref().and_then(|s| s.trim().parse::<f64>().ok()).filter(|s| *s > 0.0 && *s <= 60.0);
                    Some(server.unwrap_or(self.retry_backoff_s * (1.0 - 0.25 * rand::random::<f64>())))
                }
                Err(_) => Some(self.retry_backoff_s * (1.0 - 0.25 * rand::random::<f64>())),
                _ => None,
            };
            if attempt == 0 {
                if let Some(w) = retry_wait {
                    attempt += 1;
                    std::thread::sleep(Duration::from_secs_f64(w));
                    continue;
                }
            }
            match r {
                Ok((code, _, raw)) => break (code, raw),
                Err(e) if is_timeout(&e) => {
                    return err("Claude request failed: Request timed out or interrupted. This could be due to a network timeout, dropped connection, or request cancellation. See https://docs.anthropic.com/en/api/errors#long-requests for more details.")
                }
                Err(_) => return err("Claude request failed: Connection error."),
            }
        };
        if code == 401 {
            return err("Claude rejected the API key");
        }
        if code == 429 {
            return err("Claude rate limit reached");
        }
        if code >= 300 {
            let msg = format!("Claude HTTP {code}: {}", status_message(code, &raw));
            return err(pyfmt::take_chars(&msg, 300));
        }
        let resp: Value = match serde_json::from_slice(&raw) {
            Ok(v) => v,
            Err(e) => return err(format!("Claude request failed: {e}")),
        };
        if resp.get("stop_reason").and_then(Value::as_str) == Some("refusal") {
            return err("Claude declined this request");
        }
        let mut text = String::new();
        for b in resp.get("content").and_then(Value::as_array).into_iter().flatten() {
            if b.get("type").and_then(Value::as_str) == Some("text") {
                text.push_str(b.get("text").and_then(Value::as_str).unwrap_or(""));
            }
        }
        let u = resp.get("usage").cloned().unwrap_or(Value::Null);
        let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
        self.usage.log(
            kind,
            &model_used,
            n("input_tokens"),
            n("output_tokens"),
            t.elapsed().as_secs_f64(),
            n("cache_read_input_tokens"),
            n("cache_creation_input_tokens"),
        );
        Ok(text.trim().to_string())
    }
}

/// Which client a provider uses.
pub enum Client {
    Claude(ClaudeClient),
    OpenAi(OpenAiClient),
}

impl Chat for Client {
    fn available(&self) -> bool {
        match self {
            Client::Claude(c) => c.available(),
            Client::OpenAi(c) => c.available(),
        }
    }
    fn chat(&self, system: &System, user: &str, kind: &str, timeout_s: f64, model: Option<&str>, max_tokens: Option<u32>) -> anyhow::Result<String> {
        match self {
            Client::Claude(c) => c.chat(system, user, kind, timeout_s, model, max_tokens),
            Client::OpenAi(c) => c.chat(system, user, kind, timeout_s, model, max_tokens),
        }
    }
}

pub fn make_llm(provider: &str, base_url: &str, api_key: &str, model: &str, price_in: f64, price_out: f64, usage_log: &Path) -> Client {
    if provider == "claude" {
        Client::Claude(ClaudeClient::new(api_key, model, price_in, price_out, usage_log))
    } else {
        Client::OpenAi(OpenAiClient::new(base_url, api_key, model, price_in, price_out, usage_log))
    }
}

/// Totals over the last `days` days plus a 30-day projection based on the days with data.
pub fn usage_summary(usage_log: &Path, days: i64) -> Value {
    let now = chrono::Utc::now();
    let (mut total_usd, mut calls, mut tin, mut tout) = (0.0f64, 0u64, 0i64, 0i64);
    let mut active_days = std::collections::HashSet::new();
    let mut first: Option<chrono::DateTime<chrono::Utc>> = None;
    let text = pyfmt::read_text(usage_log).unwrap_or_default();
    for line in pyfmt::splitlines(&text) {
        let Ok(r) = serde_json::from_str::<Value>(line) else { continue };
        let Some(ts) = r.get("ts").and_then(Value::as_str).and_then(pyfmt::fromisoformat) else { continue };
        let Some(ts) = ts.aware() else { continue };
        let ts_utc = ts.with_timezone(&chrono::Utc);
        // timedelta.days: floor of the difference in days
        if (now - ts_utc).num_seconds().div_euclid(86400) >= days {
            continue;
        }
        if first.is_none_or(|f| ts_utc < f) {
            first = Some(ts_utc);
        }
        total_usd += r.get("usd").and_then(Value::as_f64).unwrap_or(0.0);
        calls += 1;
        tin += r.get("in").and_then(Value::as_i64).unwrap_or(0);
        tout += r.get("out").and_then(Value::as_i64).unwrap_or(0);
        active_days.insert(ts.date_naive());
    }
    let span_days = match first {
        Some(f) => ((now - f).num_microseconds().unwrap_or(i64::MAX) as f64 / 1e6 / 86400.0).max(1.0),
        None => 1.0,
    };
    json!({
        "calls": calls,
        "tokens_in": tin,
        "tokens_out": tout,
        "usd": pyfmt::py_round(total_usd, 4),
        "days_with_use": active_days.len(),
        "span_days": pyfmt::py_round(span_days, 1),
        "projected_month_usd": if calls > 0 { pyfmt::py_round(total_usd / span_days * 30.0, 2) } else { 0.0 },
    })
}

/// A connection test failure, in words people can act on (port of api.plain_error).
/// `kind` is the error's type name as Python would print it (e.g. "LLMError", "TimeoutError").
pub fn plain_error(kind: &str, message: &str) -> &'static str {
    let s = format!("{kind} {message}").to_lowercase();
    let any = |xs: &[&str]| xs.iter().any(|x| s.contains(x));
    if any(&["401", "unauthorized", "authentication", "invalid x-api-key", "invalid api key", "incorrect api key"]) {
        return "The key wasn't accepted. Check you copied all of it, and that it's for the service you picked.";
    }
    if any(&["403", "permission", "forbidden"]) {
        return "The key works but isn't allowed to use this model. Check your account with the AI service.";
    }
    if s.contains("404") || s.contains("not found") || (s.contains("model") && s.contains("exist")) {
        return "The service didn't recognise the address or model name. Check both under More AI options.";
    }
    if any(&["429", "rate limit", "rate_limit", "quota", "credit", "billing", "insufficient"]) {
        return "The AI service says the account is out of credit or busy. Check billing on its website.";
    }
    if any(&["timeout", "timed out"]) {
        return "The AI service took too long to answer. Check your internet connection and try again.";
    }
    if any(&["getaddrinfo", "name resolution", "connection", "refused", "unreachable", "ssl", "certificate"]) {
        return "Couldn't reach the AI service. Check your internet connection and the service address.";
    }
    "Couldn't connect to the AI service. Check the key and try again."
}

/// `plain_error` for an error from this crate: chat failures are `LLMError`s, I/O errors `OSError`s.
pub fn plain_error_of(e: &anyhow::Error) -> &'static str {
    let kind = if e.downcast_ref::<LlmError>().is_some() {
        "LLMError"
    } else if let Some(io) = e.downcast_ref::<std::io::Error>() {
        if io.kind() == std::io::ErrorKind::TimedOut { "TimeoutError" } else { "OSError" }
    } else {
        "Exception"
    };
    plain_error(kind, &e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("yappr-llm-{}-{}", std::process::id(), rand::random::<u32>()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    struct Seen {
        path: String,
        headers: Vec<(String, String)>,
        body: Value,
    }

    /// A local HTTP stub answering every request with the next scripted (status, headers, body).
    #[allow(clippy::type_complexity)]
    fn stub(replies: Vec<(u16, Vec<(&'static str, String)>, String)>) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        std::thread::spawn(move || {
            for (status, headers, body) in replies {
                let Ok(mut req) = server.recv() else { return };
                let mut b = String::new();
                let _ = std::io::Read::read_to_string(req.as_reader(), &mut b);
                s2.lock().push(Seen {
                    path: req.url().to_string(),
                    headers: req.headers().iter().map(|h| (h.field.to_string().to_lowercase(), h.value.to_string())).collect(),
                    body: serde_json::from_str(&b).unwrap_or(Value::Null),
                });
                let mut resp = tiny_http::Response::from_string(body).with_status_code(status);
                for (k, v) in headers {
                    resp.add_header(tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap());
                }
                let _ = req.respond(resp);
            }
        });
        (format!("http://127.0.0.1:{port}"), seen)
    }

    fn reply(text: &str, stop: &str, tin: u64, tout: u64, extra_usage: Value) -> String {
        let mut usage = json!({"input_tokens": tin, "output_tokens": tout});
        if let Value::Object(m) = extra_usage {
            usage.as_object_mut().unwrap().extend(m);
        }
        json!({"content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": text}],
               "stop_reason": stop, "usage": usage}).to_string()
    }

    fn claude(dir: &Path, base: &str) -> ClaudeClient {
        let mut c = ClaudeClient::new("sk-ant-test", "claude-haiku-5-5", 0.10, 0.50, &dir.join("usage.jsonl"));
        c.url = format!("{base}/v1/messages");
        c.retry_backoff_s = 0.01;
        c
    }

    fn header<'a>(s: &'a Seen, k: &str) -> Option<&'a str> {
        s.headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn dictation_request_is_fast_and_text_only() {
        let d = tmp();
        let (base, seen) = stub(vec![(200, vec![], reply(" Send the deck to Priya. ", "end_turn", 120, 8, Value::Null))]);
        let c = claude(&d, &base);
        let out = c.chat(&"sys prompt".into(), "<dictation>send the deck to priya</dictation>", "dictation", 4.0, None, Some(256)).unwrap();
        assert_eq!(out, "Send the deck to Priya.");
        let seen = seen.lock();
        let p = &seen[0].body;
        assert_eq!(seen[0].path, "/v1/messages");
        assert_eq!(p["model"], "claude-haiku-5-5");
        assert_eq!(p["system"], "sys prompt");
        assert_eq!(p["messages"], json!([{"role": "user", "content": "<dictation>send the deck to priya</dictation>"}]));
        assert_eq!(p["thinking"], json!({"type": "disabled"}));
        assert_eq!(p["output_config"], json!({"effort": "low"}));
        assert_eq!(p["max_tokens"], 256);
        assert!(p.get("temperature").is_none()); // non-default sampling params are rejected by current Claude models
        assert_eq!(header(&seen[0], "x-api-key"), Some("sk-ant-test"));
        assert_eq!(header(&seen[0], "anthropic-version"), Some("2023-06-01"));
        assert!(header(&seen[0], "content-type").unwrap().starts_with("application/json"));
    }

    #[test]
    fn fixed_prompt_is_cached_and_cache_cost_logged() {
        let d = tmp();
        let (base, seen) = stub(vec![(
            200,
            vec![],
            reply("Ok.", "end_turn", 30, 5, json!({"cache_read_input_tokens": 1200, "cache_creation_input_tokens": 0})),
        )]);
        let c = claude(&d, &base);
        let sys = System::Parts(vec!["long fixed rules".into(), "Use these exact spellings: Acme".into(), "".into()]);
        c.chat(&sys, "<transcript>x</transcript>", "dictation", 4.0, None, None).unwrap();
        assert_eq!(
            seen.lock()[0].body["system"],
            json!([{"type": "text", "text": "long fixed rules", "cache_control": {"type": "ephemeral", "ttl": "1h"}},
                   {"type": "text", "text": "Use these exact spellings: Acme"}])
        );
        let rec: Value = serde_json::from_str(std::fs::read_to_string(d.join("usage.jsonl")).unwrap().trim()).unwrap();
        assert_eq!(rec["cache_read"], 1200);
        let want = (30.0 + 1200.0 * 0.1) / 1e6 * 0.10 + 5.0 / 1e6 * 0.50;
        assert!((rec["usd"].as_f64().unwrap() - want).abs() <= 1e-6);
    }

    #[test]
    fn openai_compatible_joins_prompt_parts() {
        let d = tmp();
        let (base, seen) = stub(vec![(200, vec![], json!({"choices": [{"message": {"content": "Ok."}}], "usage": {}}).to_string())]);
        let c = OpenAiClient::new(&format!("{base}/v1"), "k", "m", 0.1, 0.4, &d.join("u.jsonl"));
        c.chat(&System::Parts(vec!["fixed".into(), "".into()]), "u", "dictation", 4.0, None, None).unwrap();
        let s = seen.lock();
        assert_eq!(s[0].body["messages"][0], json!({"role": "system", "content": "fixed"}));
        assert_eq!(s[0].body["temperature"], 0);
        assert_eq!(header(&s[0], "authorization"), Some("Bearer k"));
    }

    #[test]
    fn meeting_summary_keeps_thinking_and_logs_cost() {
        let d = tmp();
        let (base, seen) = stub(vec![(200, vec![], reply("## Summary\n- ok", "end_turn", 20000, 1000, Value::Null))]);
        let c = claude(&d, &base);
        c.chat(&"summary prompt".into(), "[0:00:01] Me: hi", "meeting-summary", 120.0, None, None).unwrap();
        let p = seen.lock()[0].body.clone();
        assert!(p.get("thinking").is_none());
        assert_eq!(p["max_tokens"], 16000);
        let line = std::fs::read_to_string(d.join("usage.jsonl")).unwrap();
        let rec: Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(rec["model"], "claude-haiku-5-5");
        assert_eq!(rec["in"], 20000);
        assert_eq!(rec["out"], 1000);
        let want = 20000.0 / 1e6 * 0.10 + 1000.0 / 1e6 * 0.50;
        assert!((rec["usd"].as_f64().unwrap() - want).abs() <= want * 1e-6);
        assert_eq!(usage_summary(&d.join("usage.jsonl"), 30)["calls"], 1);
        // byte layout like Python's json.dumps
        assert!(line.starts_with("{\"ts\": \""));
        assert!(line.contains("\"kind\": \"meeting-summary\", \"model\": \"claude-haiku-5-5\", \"in\": 20000, \"out\": 1000, \"usd\": 0.0025, \"secs\": "));
    }

    #[test]
    fn refusal_raises_so_dictation_falls_back_to_rules() {
        let d = tmp();
        let (base, _) = stub(vec![(200, vec![], reply("", "refusal", 1, 1, Value::Null))]);
        let e = claude(&d, &base).chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert_eq!(e.downcast_ref::<LlmError>().unwrap().0, "Claude declined this request");
    }

    #[test]
    fn no_key_means_unavailable() {
        let d = tmp();
        let c = ClaudeClient::new("", "claude-haiku-5-5", 0.1, 0.5, &d.join("u.jsonl"));
        assert!(!c.available());
        assert!(c.chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err().downcast_ref::<LlmError>().is_some());
    }

    #[test]
    fn factory_picks_provider() {
        let d = tmp();
        assert!(matches!(make_llm("claude", "", "k", "claude-haiku-5-5", 0.1, 0.5, &d.join("u")), Client::Claude(_)));
        assert!(matches!(make_llm("openai", "https://api.openai.com/v1", "k", "gpt-4.1-nano", 0.1, 0.4, &d.join("u")), Client::OpenAi(_)));
    }

    #[test]
    fn new_install_defaults_to_claude_haiku() {
        let s = crate::config::Store::new(Some(tmp())).settings();
        assert_eq!((s.llm_provider.as_str(), s.llm_model.as_str()), ("claude", "claude-haiku-5-5"));
    }

    #[test]
    fn settings_saved_before_claude_support_keep_openai() {
        let d = tmp();
        std::fs::write(d.join("settings.json"), r#"{"llm_model": "gpt-4.1-nano", "llm_base_url": "https://api.openai.com/v1"}"#).unwrap();
        let s = crate::config::Store::new(Some(d)).settings();
        assert_eq!((s.llm_provider.as_str(), s.llm_model.as_str()), ("openai", "gpt-4.1-nano"));
    }

    #[test]
    fn base_url_must_be_https_unless_local() {
        for (url, ok) in [
            ("https://api.openai.com/v1", true),
            ("https://openrouter.ai/api/v1", true),
            ("http://localhost:11434/v1", true),
            ("http://127.0.0.1:1234/v1", true),
            ("http://[::1]:8080/v1", true),
            ("http://api.openai.com/v1", false),
            ("http://localhost.evil.com/v1", false),
            ("ftp://example.com", false),
            ("api.openai.com/v1", false),
            ("", false),
        ] {
            assert_eq!(base_url_problem(url).is_none(), ok, "{url}");
        }
    }

    #[test]
    fn plain_http_base_url_never_sends_the_key() {
        let d = tmp();
        let c = OpenAiClient::new("http://api.example.com/v1", "sk-secret", "m", 0.0, 0.0, &d.join("u"));
        let e = c.chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert!(e.to_string().contains("https"));
    }

    #[test]
    fn redirects_are_not_followed_with_the_key() {
        let d = tmp();
        let (base, seen) = stub(vec![(302, vec![("Location", "/stolen".into())], String::new()), (200, vec![], "{}".into())]);
        let c = OpenAiClient::new(&format!("{base}/v1"), "sk-secret", "m", 0.0, 0.0, &d.join("u"));
        let e = c.chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert!(e.to_string().contains("redirect"), "{e}");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(seen.lock().iter().map(|s| s.path.clone()).collect::<Vec<_>>(), vec!["/v1/chat/completions"]);
        // Claude: the same rule
        let (base, seen) = stub(vec![(307, vec![("Location", "/stolen".into())], String::new()), (200, vec![], "{}".into())]);
        let e = claude(&d, &base).chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert!(e.to_string().starts_with("Claude HTTP 307"), "{e}");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(seen.lock().len(), 1);
    }

    #[test]
    fn claude_errors_are_worded_like_python_and_retried_once() {
        let d = tmp();
        let (base, seen) = stub(vec![(401, vec![], r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#.into())]);
        let e = claude(&d, &base).chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert_eq!(e.to_string(), "Claude rejected the API key");
        assert_eq!(seen.lock().len(), 1); // 401 is not retried
        let (base, seen) = stub(vec![(429, vec![], "{}".into()), (429, vec![], "{}".into())]);
        let e = claude(&d, &base).chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert_eq!(e.to_string(), "Claude rate limit reached");
        assert_eq!(seen.lock().len(), 2);
        let (base, seen) = stub(vec![(529, vec![], "{}".into()), (200, vec![], reply("Fine.", "end_turn", 1, 1, Value::Null))]);
        assert_eq!(claude(&d, &base).chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap(), "Fine.");
        assert_eq!(seen.lock().len(), 2);
        let body = r#"{"type":"error","error":{"type":"invalid_request_error","message":"model: not found"}}"#;
        let (base, _) = stub(vec![(400, vec![], body.into())]);
        let e = claude(&d, &base).chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert_eq!(
            e.to_string(),
            "Claude HTTP 400: Error code: 400 - {'type': 'error', 'error': {'type': 'invalid_request_error', 'message': 'model: not found'}}"
        );
        // connection refused: retried once, then the SDK's wording
        let port = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() };
        let e = claude(&d, &format!("http://127.0.0.1:{port}")).chat(&"s".into(), "u", "dictation", 4.0, None, None).unwrap_err();
        assert_eq!(e.to_string(), "Claude request failed: Connection error.");
    }

    #[test]
    fn connection_errors_are_plain() {
        assert!(plain_error("Exception", "Error code: 401 - invalid x-api-key").contains("key wasn't accepted"));
        assert!(plain_error("TimeoutError", "timed out").contains("internet"));
        assert!(plain_error("OSError", "[WinError 10061] connection refused").contains("Couldn't reach"));
        assert!(!plain_error("Exception", "could not generate a reply").contains("out of credit"));
        for (k, m) in [("Exception", "401"), ("TimeoutError", ""), ("OSError", "getaddrinfo failed"), ("Exception", "weird")] {
            let p = plain_error(k, m);
            assert!(!p.contains("Error") && !p.contains("Win"), "{p}");
        }
        // a misspelled address, for real: blames the internet connection or address, not the key
        let d = tmp();
        let c = OpenAiClient::new("https://ai-service.invalid/v1", "k", "m", 0.0, 0.0, &d.join("u.jsonl"));
        let e = c.chat(&System::Text("s".into()), "u", "test", 10.0, None, None).unwrap_err();
        assert!(plain_error_of(&e).starts_with("Couldn't reach the AI service"), "{e:#} -> {}", plain_error_of(&e));
        assert!(plain_error_of(&LlmError("HTTP 401: nope".into()).into()).contains("key wasn't accepted"));
    }

    #[test]
    fn usage_summary_counts_recent_days_only() {
        let d = tmp();
        let p = d.join("usage.jsonl");
        let now = chrono::Utc::now();
        let old = (now - chrono::Duration::days(40)).format("%Y-%m-%dT%H:%M:%S+00:00");
        let recent = (now - chrono::Duration::days(3)).format("%Y-%m-%dT%H:%M:%S+00:00");
        std::fs::write(
            &p,
            format!("{{\"ts\": \"{old}\", \"usd\": 5.0, \"in\": 1, \"out\": 1}}\nnot json\n{{\"ts\": \"{recent}\", \"usd\": 0.3, \"in\": 10, \"out\": 2}}\n"),
        )
        .unwrap();
        let s = usage_summary(&p, 30);
        assert_eq!(s["calls"], 1);
        assert_eq!(s["tokens_in"], 10);
        assert_eq!(s["usd"], 0.3);
        assert_eq!(s["days_with_use"], 1);
        assert_eq!(s["span_days"], 3.0);
        assert_eq!(s["projected_month_usd"], 3.0);
        let empty = usage_summary(&d.join("none.jsonl"), 30);
        assert_eq!(empty, json!({"calls": 0, "tokens_in": 0, "tokens_out": 0, "usd": 0.0, "days_with_use": 0, "span_days": 1.0, "projected_month_usd": 0.0}));
    }
}
