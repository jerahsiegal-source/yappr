use crate::{
    cleanup::{system_prompt, user_message, Dictation},
    storage::append_record,
    Settings, Store,
};
use anyhow::{bail, ensure, Result};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub fn base_url_problem(s: &str) -> Option<&'static str> {
    let Ok(u) = url::Url::parse(s.trim()) else {
        return Some("Base URL is not a valid address");
    };
    if u.host_str().is_none() {
        return Some("Base URL is not a valid address");
    }
    if u.scheme() == "https"
        || u.scheme() == "http" && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
    {
        None
    } else {
        Some("Base URL must start with https:// (plain http is allowed only for localhost)")
    }
}
pub struct LlmClient {
    pub claude: bool,
    base: String,
    key: String,
    model: String,
    input: f64,
    output: f64,
    log: PathBuf,
    agent: ureq::Agent,
}
pub fn make_llm(s: &Settings, key: String, log: PathBuf) -> LlmClient {
    let claude = s.llm_provider == "claude";
    LlmClient {
        claude,
        base: if claude {
            "https://api.anthropic.com".into()
        } else {
            s.llm_base_url.trim_end_matches('/').into()
        },
        key,
        model: s.llm_model.clone(),
        input: s.price_in_per_m,
        output: s.price_out_per_m,
        log,
        agent: ureq::AgentBuilder::new().redirects(0).build(),
    }
}
pub enum System<'a> {
    Text(&'a str),
    Parts(&'a [String]),
}
impl Dictation for LlmClient {
    fn available(&self) -> bool {
        self.available()
    }
    fn rewrite(&self, s: &[String], u: &str, t: f64, n: usize) -> Result<String> {
        self.chat(System::Parts(s), u, "dictation", t, None, Some(n))
    }
}
fn num(v: &Value) -> u64 {
    v.as_u64().unwrap_or(0)
}
fn round(n: f64, places: usize) -> f64 {
    format!("{n:.places$}").parse().unwrap_or_default()
}
impl LlmClient {
    pub fn available(&self) -> bool {
        !self.key.is_empty() && !self.base.is_empty() && !self.model.is_empty()
    }
    pub fn chat(
        &self,
        system: System<'_>,
        user: &str,
        kind: &str,
        timeout: f64,
        model: Option<&str>,
        max: Option<usize>,
    ) -> Result<String> {
        ensure!(self.available(), "no API key configured");
        if let Some(e) = base_url_problem(&self.base) {
            bail!(e)
        }
        let model = model.filter(|m| !m.is_empty()).unwrap_or(&self.model);
        let max = max.filter(|n| *n > 0);
        let system = match system {
            System::Text(s) => json!(s),
            System::Parts(parts) if self.claude => json!(parts
                .iter()
                .enumerate()
                .filter(|(i, p)| *i == 0 || !p.is_empty())
                .map(|(i, p)| if i == 0 {
                    json!({"type":"text","text":p,"cache_control":{"type":"ephemeral","ttl":"1h"}})
                } else {
                    json!({"type":"text","text":p})
                })
                .collect::<Vec<_>>()),
            System::Parts(parts) => json!(parts
                .iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n")),
        };
        let msg = json!({"role":"user","content":user});
        let (path, body) = if self.claude {
            let mut b = json!({"model":model,"max_tokens":max.unwrap_or(16000),"system":system,"messages":[msg]});
            if matches!(kind, "dictation" | "test") {
                b["thinking"] = json!({"type":"disabled"});
                b["output_config"] = json!({"effort":"low"})
            }
            ("/v1/messages", b)
        } else {
            let mut b = json!({"model":model,"messages":[{"role":"system","content":system},msg],"temperature":0});
            if let Some(n) = max {
                b["max_tokens"] = json!(n)
            }
            ("/chat/completions", b)
        };
        let start = Instant::now();
        let timeout = Duration::try_from_secs_f64(timeout)?;
        ensure!(!timeout.is_zero(), "timeout");
        let mut retry = self.claude;
        let data: Value = loop {
            let req = self
                .agent
                .post(&format!("{}{path}", self.base))
                .timeout(timeout);
            let req = if self.claude {
                req.set("x-api-key", &self.key)
                    .set("anthropic-version", "2023-06-01")
                    .set("accept", "application/json")
            } else {
                req.set("Authorization", &format!("Bearer {}", self.key))
            };
            let res = req.send_json(&body);
            if retry
                && matches!(
                    &res,
                    Err(ureq::Error::Transport(_)
                        | ureq::Error::Status(408 | 409 | 429 | 500..=599, _))
                )
            {
                retry = false;
                std::thread::sleep(Duration::from_millis(450));
                continue;
            }
            match res {
                Ok(r) if (300..400).contains(&r.status()) => bail!(
                    "the server tried to redirect (HTTP {}); not following it with your API key",
                    r.status()
                ),
                Ok(r) => break r.into_json()?,
                Err(ureq::Error::Status(n, r)) => {
                    let detail: String = r
                        .into_string()
                        .unwrap_or_default()
                        .chars()
                        .take(300)
                        .collect();
                    if self.claude {
                        match n {
                            401 => bail!("Claude rejected the API key"),
                            429 => bail!("Claude rate limit reached"),
                            _ => bail!(
                                "{}",
                                format!("Claude HTTP {n}: {detail}")
                                    .chars()
                                    .take(300)
                                    .collect::<String>()
                            ),
                        }
                    }
                    bail!("HTTP {n}: {detail}")
                }
                Err(e) if self.claude => bail!("Claude request failed: {e}"),
                Err(e) => return Err(e.into()),
            }
        };
        let u = &data["usage"];
        let (text, tin, tout, read, write) = if self.claude {
            ensure!(
                data["stop_reason"] != "refusal",
                "Claude declined this request"
            );
            let blocks = data["content"]
                .as_array()
                .ok_or_else(|| anyhow::anyhow!("unexpected response"))?;
            (
                blocks
                    .iter()
                    .filter(|b| b["type"] == "text")
                    .filter_map(|b| b["text"].as_str())
                    .collect::<String>(),
                num(&u["input_tokens"]),
                num(&u["output_tokens"]),
                num(&u["cache_read_input_tokens"]),
                num(&u["cache_creation_input_tokens"]),
            )
        } else {
            let Some(c) = data["choices"][0]["message"].get("content") else {
                bail!(
                    "unexpected response: {}",
                    data.to_string().chars().take(200).collect::<String>()
                )
            };
            (
                c.as_str().unwrap_or_default().to_string(),
                num(&u["prompt_tokens"]),
                num(&u["completion_tokens"]),
                0,
                0,
            )
        };
        let cost = (tin as f64 + read as f64 * 0.1 + write as f64 * 2.) / 1e6 * self.input
            + tout as f64 / 1e6 * self.output;
        let mut rec = json!({"kind":kind,"model":model,"in":tin,"out":tout,"usd":round(cost,6),"secs":round(start.elapsed().as_secs_f64(),2)});
        if read > 0 || write > 0 {
            rec["cache_read"] = json!(read);
            rec["cache_write"] = json!(write)
        }
        append_record(&self.log, rec)?;
        Ok(text.trim().into())
    }
}
pub fn usage_summary(path: &Path, days: i64) -> Value {
    let now = Utc::now();
    let mut first = now;
    let mut active = HashSet::new();
    let (mut calls, mut tin, mut tout, mut usd) = (0, 0, 0, 0.);
    if let Ok(f) = std::fs::File::open(path) {
        for line in BufReader::new(f).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Ok(t) = DateTime::parse_from_rfc3339(v["ts"].as_str().unwrap_or("")) else {
                continue;
            };
            if (now - t.to_utc()).num_days() >= days {
                continue;
            }
            first = first.min(t.to_utc());
            active.insert(t.date_naive());
            calls += 1;
            tin += num(&v["in"]);
            tout += num(&v["out"]);
            usd += v["usd"].as_f64().unwrap_or(0.);
        }
    }
    let span = ((now - first).num_milliseconds() as f64 / 86400000.).max(1.);
    json!({"calls":calls,"tokens_in":tin,"tokens_out":tout,"usd":round(usd,4),"days_with_use":active.len(),"span_days":round(span,1),"projected_month_usd":round(usd/span*30.,2)})
}
pub fn test_connection(store: &Store, s: &Settings, key: &str) -> Value {
    if s.llm_provider == "openai" {
        if let Some(e) = base_url_problem(&s.llm_base_url) {
            return json!({"ok":false,"message":e});
        }
    }
    let key = if key.trim().is_empty() {
        store.vault.get_api_key(&s.llm_provider)
    } else {
        key.trim().to_string()
    };
    if key.is_empty() {
        return json!({"ok":false,"message":"Add your key first."});
    }
    let c = make_llm(s, key, store.root.join("usage.jsonl"));
    let now = Instant::now();
    match c.chat(
        System::Parts(&system_prompt(&[], &[])),
        &user_message("um so this is uh a quick test of the the cleanup"),
        "test",
        15.,
        None,
        None,
    ) {
        Ok(out) => {
            json!({"ok":true,"message":format!("Connected. Replied in {:.1} s",now.elapsed().as_secs_f64()),"sample":out})
        }
        Err(e) => json!({"ok":false,"message":plain_error(&e.to_string())}),
    }
}
pub fn plain_error(e: &str) -> &'static str {
    let s = e.to_lowercase();
    let has = |a: &[&str]| a.iter().any(|x| s.contains(x));
    let timeout = has(&["timeout", "timed out", "os error 10060"]);
    // Transport errors first: an address or port in them can look like a status code.
    let transport = has(&[
        "dns",
        "tls",
        "network error",
        "io error",
        "connection failed",
        "connect error",
    ]);
    if transport && timeout {
        "The AI service took too long to answer. Check your internet connection and try again."
    } else if transport {
        "Couldn't reach the AI service. Check your internet connection and the service address."
    } else if has(&[
        "401",
        "unauthorized",
        "authentication",
        "invalid x-api-key",
        "invalid api key",
        "incorrect api key",
    ]) {
        "The key wasn't accepted. Check you copied all of it, and that it's for the service you picked."
    } else if has(&["403", "permission", "forbidden"]) {
        "The key works but isn't allowed to use this model. Check your account with the AI service."
    } else if has(&["404", "not found"]) || s.contains("model") && s.contains("exist") {
        "The service didn't recognise the address or model name. Check both under More AI options."
    } else if has(&[
        "429",
        "rate limit",
        "rate_limit",
        "quota",
        "credit",
        "billing",
        "insufficient",
    ]) {
        "The AI service says the account is out of credit or busy. Check billing on its website."
    } else if timeout {
        "The AI service took too long to answer. Check your internet connection and try again."
    } else if has(&[
        "getaddrinfo",
        "name resolution",
        "connection",
        "refused",
        "unreachable",
        "ssl",
        "certificate",
    ]) {
        "Couldn't reach the AI service. Check your internet connection and the service address."
    } else {
        "Couldn't connect to the AI service. Check the key and try again."
    }
}
#[cfg(test)]
#[path = "llm_tests.rs"]
mod tests;

#[test]
fn fixes2_network() {
    for s in [
        "Dns Failed: resolve dns name",
        "Connection refused",
        "TLS handshake failed",
        "Connection Failed: Connect error: refused (127.0.0.1:40100)",
    ] {
        assert_eq!(plain_error(s),"Couldn't reach the AI service. Check your internet connection and the service address.","{s}");
    }
    for s in [
        "Network Error: timed out reading response",
        "Connection Failed: Connect error: no answer (os error 10060)",
        "timeout",
    ] {
        assert_eq!(
            plain_error(s),
            "The AI service took too long to answer. Check your internet connection and try again.",
            "{s}"
        );
    }
}

pub fn diagnostic(e: &anyhow::Error) -> String {
    let text = e.to_string();
    let lower = text.to_ascii_lowercase();
    for prefix in ["HTTP ", "Claude HTTP "] {
        if let Some(code) = text
            .strip_prefix(prefix)
            .and_then(|s| s.split(':').next()?.parse::<u16>().ok())
            .filter(|n| (100..600).contains(n))
        {
            return format!("HTTP {code}");
        }
    }
    for (pattern, kind) in [
        ("claude rejected the api key", "HTTP 401"),
        ("claude rate limit reached", "HTTP 429"),
        ("10060", "timeout"),
        ("timeout", "timeout"),
        ("timed out", "timeout"),
        ("dns", "DNS"),
        ("refused", "refused"),
        ("10061", "refused"),
        ("tls", "TLS"),
        ("certificate", "TLS"),
        ("ssl", "TLS"),
        ("connection", "connection"),
    ] {
        if lower.contains(pattern) {
            return kind.into();
        }
    }
    if e.is::<std::io::Error>() {
        "I/O error"
    } else if e.is::<serde_json::Error>() {
        "JSON error"
    } else {
        "provider error"
    }
    .into()
}
