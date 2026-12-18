//! What the Yappr window can ask the running app for (port of api.py).
//!
//! The window (window.rs) runs in its own process, only while it is open, so the app itself stays small.
//! Every read and write goes through `Api` in the app process, over a local named pipe (pipe.rs), so there is
//! one owner of settings, keys and the dictionary. Nothing here touches the network except `test_connection`
//! (the AI service the user picked), `google_connect`/`google_disconnect` (Google, when the user clicks those
//! buttons) and `check_updates` (GitHub's release lookup).

use crate::app::App;
use anyhow::{anyhow, bail, Result};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use yappr_core::config::{provider_defaults, Store, EDITABLE, PROVIDERS};
use yappr_core::storage;

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// A time from the history file, in this PC's time zone. One without a zone is local time already, like Python.
fn local(ts: &str) -> Option<chrono::DateTime<chrono::Local>> {
    let secs = yappr_core::pyfmt::fromisoformat(ts)?.timestamp()?;
    Some(chrono::DateTime::from_timestamp(secs.floor() as i64, 0)?.with_timezone(&chrono::Local))
}

pub use yappr_core::meeting_text::parse_summary;

pub struct Api {
    app: Arc<App>,
    google_busy: Arc<AtomicBool>, // a Google sign-in is waiting in the browser
    google_error: Arc<Mutex<String>>,
}

fn arg<'a>(args: &'a [Value], i: usize) -> &'a Value {
    args.get(i).unwrap_or(&Value::Null)
}

fn s_arg(args: &[Value], i: usize) -> String {
    match arg(args, i) {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

impl Api {
    pub fn new(app: Arc<App>) -> Api {
        Api { app, google_busy: Arc::new(AtomicBool::new(false)), google_error: Arc::new(Mutex::new(String::new())) }
    }

    fn store(&self) -> &Store {
        &self.app.store
    }

    /// Dispatch one call from the window. Unknown or private names are refused.
    pub fn call(&self, method: &str, args: Vec<Value>) -> Result<Value> {
        let a = &args;
        Ok(match method {
            "log" => {
                log::warn!("window page: {}", s_arg(a, 0).chars().take(500).collect::<String>());
                json!(true)
            }
            "state" => self.state(),
            "today" => self.today(),
            "meetings" => json!(self.meetings(arg(a, 0).as_u64().unwrap_or(200) as usize)),
            "meeting" => self.meeting(&s_arg(a, 0))?,
            "transcript" => json!(self.transcript(&s_arg(a, 0))?),
            "dictations" => json!(self.dictations(arg(a, 0).as_u64().unwrap_or(200) as usize)),
            "resummarize" => json!(self.resummarize(&s_arg(a, 0))?),
            "open_notes_folder" => json!(self.open_notes_folder(&s_arg(a, 0))?),
            "open_link" => json!(self.open_link(&s_arg(a, 0))),
            "toggle_meeting" => {
                self.app.toggle_meeting();
                json!(true)
            }
            "google_status" => self.google_status(),
            "google_connect" => self.google_connect(),
            "google_cancel" => {
                self.app.google.cancel();
                self.google_status()
            }
            "google_disconnect" => self.google_disconnect(),
            "save_settings" => self.save_settings(arg(a, 0).as_object().cloned().unwrap_or_default()),
            "set_api_key" => json!(self.set_api_key(&s_arg(a, 0), &s_arg(a, 1))?),
            "check_updates" => {
                if let Some(u) = self.app.updater.lock().as_ref() {
                    u.check_now();
                }
                json!(true)
            }
            "reset_bar_position" => {
                self.app.ui.reset_bar_position(); // saves through the bar's on_moved
                json!(true)
            }
            "set_start_with_windows" => {
                let on = arg(a, 0).as_bool().unwrap_or(false);
                yappr_win::system::set_startup(on, &yappr_win::system::startup_command())?;
                json!(on)
            }
            "test_connection" => self.test_connection(&s_arg(a, 0), &s_arg(a, 1), &s_arg(a, 2), &s_arg(a, 3)),
            "usage" => yappr_core::llm::usage_summary(&self.store().root.join("usage.jsonl"), 30),
            "microphones" => json!(yappr_win::capture::input_devices()),
            "hear_sample" => {
                self.save_settings(json!({"read_voice": arg(a, 0), "read_speed": arg(a, 1)}).as_object().cloned().unwrap_or_default());
                self.app.reader.speak(
                    "This is how I'll sound when I read to you. Highlight any text, press Control Alt X, and I'll read it aloud.",
                    None,
                );
                json!(true)
            }
            "add_word" => self.add_word(&s_arg(a, 0), &s_arg(a, 1))?,
            "remove_word" => self.remove_word(&s_arg(a, 0))?,
            "finish_onboarding" => {
                self.store().set_onboarded()?;
                json!(true)
            }
            "take_page" => json!(std::mem::take(&mut *self.app.window_page.lock())),
            "dismiss_checklist" => {
                yappr_core::pyfmt::write_text(&self.store().root.join(".checklist-hidden"), "Hidden from Today.\n")?;
                json!(true)
            }
            "last_dictation" => {
                let h = storage::read_history(&self.store().root, 1);
                match h.first() {
                    Some(h) => json!({"text": h.get("text").cloned().unwrap_or(json!("")), "ts": h.get("ts").cloned().unwrap_or(json!(""))}),
                    None => Value::Null,
                }
            }
            _ => bail!("no method {method}"),
        })
    }

    // ------------------------------------------------------------ overview
    fn dictionary_json(&self) -> Value {
        serde_json::to_value(&*self.store().dictionary()).unwrap_or(json!([]))
    }

    fn state(&self) -> Value {
        let s = self.store().settings();
        let secrets = &*self.app.secrets;
        let keys: Map<String, Value> = PROVIDERS.iter().map(|(p, _)| (p.to_string(), json!(!Store::get_api_key(secrets, p).is_empty()))).collect();
        let defaults: Map<String, Value> = provider_defaults()
            .into_iter()
            .map(|(p, model, pin, pout)| (p.to_string(), json!([model, pin, pout])))
            .collect();
        let voices: Map<String, Value> = yappr_tts::VOICES.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
        json!({
            "settings": s.editable_json(),
            "provider_defaults": defaults,
            "providers": PROVIDERS.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<Map<String, Value>>(),
            "has_key": keys,
            "voices": voices,
            "start_with_windows": yappr_win::system::startup_enabled(),
            "version": crate::updater::current_label(),
            "onboarded": self.store().onboarded(),
            "checklist_hidden": self.store().root.join(".checklist-hidden").exists(),
            "dictated_once": !storage::read_history(&self.store().root, 1).is_empty(),
            "calendar_connected": !s.calendar_ics_url.is_empty() || self.app.google.connected(),
            "google": self.google_status(),
            "meeting_active": self.app.meeting_active(),
            "dictionary": self.dictionary_json(),
            "bar_moved": s.bar_position.len() == 2,
        })
    }

    fn today(&self) -> Value {
        let now = chrono::Local::now();
        let hist = storage::read_history(&self.store().root, 500);
        let todays: Vec<(chrono::DateTime<chrono::Local>, String)> = hist
            .iter()
            .filter_map(|h| {
                let d = local(h.get("ts")?.as_str()?)?;
                (d.date_naive() == now.date_naive()).then(|| (d, h.get("text").and_then(Value::as_str).unwrap_or("").to_string()))
            })
            .collect();
        let today_iso = now.date_naive().format("%Y-%m-%d").to_string();
        let meetings: Vec<Value> = self.meetings(50).into_iter().filter(|m| m["date"] == json!(today_iso)).collect();
        let mut timeline: Vec<Value> = todays.iter().take(30).map(|(d, t)| json!({"kind": "said", "time": d.format("%H:%M").to_string(), "text": t})).collect();
        for m in &meetings {
            timeline.push(json!({"kind": "notes", "time": m["time"], "text": m["title"], "id": m["id"], "steps": m["steps"], "minutes": m["minutes"]}));
        }
        // Python: sort by time, newest first (stable)
        timeline.sort_by(|a, b| b["time"].as_str().unwrap_or("").cmp(a["time"].as_str().unwrap_or("")));
        let next = self.app.calendar.next_event(None).map(|ev| {
            let in_min = (ev.start - chrono::Utc::now()).num_seconds().div_euclid(60).max(0);
            json!({"title": ev.title, "start": ev.start.with_timezone(&chrono::Local).format("%H:%M").to_string(), "in_min": in_min})
        });
        json!({
            "words": todays.iter().map(|(_, t)| words(t)).sum::<usize>(),
            "dictations": todays.len(),
            "meetings": meetings.len(),
            "timeline": timeline,
            "next_meeting": next,
        })
    }

    // ------------------------------------------------------------ notes
    fn meetings(&self, limit: usize) -> Vec<Value> {
        let re = fancy_regex::Regex::new(r"^(\d{4})-(\d{2})-(\d{2}) (\d{2})(\d{2}) ?(.*)").unwrap();
        let steps_re = fancy_regex::Regex::new(r"(?m)^\s*[-*]\s+\[[ xX]\]").unwrap();
        let mut out = Vec::new();
        for d in self.app.finished_meeting_dirs().into_iter().take(limit) {
            let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let Ok(Some(c)) = re.captures(&name) else { continue };
            let g = |i: usize| c.get(i).map(|m| m.as_str()).unwrap_or("");
            let summary = d.join("summary.md");
            let steps = yappr_core::pyfmt::read_text(&summary).map(|t| steps_re.find_iter(&t).count()).unwrap_or(0);
            let title = if g(6).is_empty() { "Meeting" } else { g(6) };
            out.push(json!({
                "id": name, "title": title, "date": format!("{}-{}-{}", g(1), g(2), g(3)), "time": format!("{}:{}", g(4), g(5)),
                "steps": steps, "minutes": minutes(&d), "ready": summary.exists(),
            }));
        }
        out
    }

    fn dir(&self, mid: &str) -> Result<PathBuf> {
        meeting_dir(Path::new(&self.store().settings().meetings_dir), mid)
    }

    fn meeting(&self, mid: &str) -> Result<Value> {
        let d = self.dir(mid)?;
        let summary = d.join("summary.md");
        let mut data = match yappr_core::pyfmt::read_text(&summary) {
            Ok(md) => parse_summary(&md),
            Err(_) => {
                let title: String = mid.chars().skip(16).collect();
                json!({"title": if title.is_empty() { "Meeting".to_string() } else { title }, "when": "",
                       "sections": [{"heading": "", "items": [{"text": "Notes are still being written…"}]}]})
            }
        };
        data["id"] = json!(mid);
        data["has_transcript"] = json!(d.join("transcript.md").exists());
        Ok(data)
    }

    fn transcript(&self, mid: &str) -> Result<String> {
        Ok(yappr_core::pyfmt::read_text(&self.dir(mid)?.join("transcript.md")).unwrap_or_default())
    }

    fn dictations(&self, limit: usize) -> Vec<Value> {
        let mut out = Vec::new();
        for (i, h) in storage::read_history(&self.store().root, limit).iter().enumerate() {
            let Some(d) = h.get("ts").and_then(Value::as_str).and_then(local) else { continue };
            out.push(json!({
                "i": i, "date": d.format("%Y-%m-%d").to_string(), "time": d.format("%H:%M").to_string(),
                "text": h.get("text").cloned().unwrap_or(json!("")), "raw": h.get("raw").cloned().unwrap_or(json!("")),
                "ai": h.get("method").and_then(Value::as_str) == Some("llm"), "pasted": h.get("pasted").cloned().unwrap_or(json!(true)),
            }));
        }
        out
    }

    fn resummarize(&self, mid: &str) -> Result<bool> {
        let d = self.dir(mid)?;
        let terms: Vec<String> = self.store().dictionary().iter().map(|e| e.word.clone()).collect();
        let llm = self.app.llm();
        yappr_core::meeting_text::summarize_folder(&d, Some(&*llm), &self.store().settings().llm_summary_model, &terms)?;
        Ok(true)
    }

    fn open_notes_folder(&self, mid: &str) -> Result<bool> {
        let p = if mid.is_empty() { PathBuf::from(self.store().settings().meetings_dir) } else { self.dir(mid)? };
        std::fs::create_dir_all(&p)?;
        yappr_win::system::open_path(&p)?;
        Ok(true)
    }

    /// Opens a meeting's Google Calendar or Meet page in the browser. Nothing else.
    fn open_link(&self, url: &str) -> bool {
        if !link_allowed(url) {
            return false;
        }
        yappr_win::system::open_url(url).is_ok()
    }

    // ------------------------------------------------------------ Google
    fn google_status(&self) -> Value {
        let g = &self.app.google;
        let connected = g.connected();
        let mut err = self.google_error.lock().clone();
        if err.is_empty() && connected {
            err = g.problem();
            if err.is_empty() {
                err = self.app.calendar.last_error();
            }
        }
        json!({
            "available": g.configured(), // this copy of Yappr has a Google client ID
            "connected": connected,
            "email": if connected { self.store().settings().google_email } else { String::new() },
            "busy": self.google_busy.load(Ordering::SeqCst),
            "error": err,
        })
    }

    /// Opens Google's sign-in in the browser. Returns at once; the page polls google_status.
    fn google_connect(&self) -> Value {
        if self.google_busy.swap(true, Ordering::SeqCst) {
            return self.google_status();
        }
        self.google_error.lock().clear();
        let (app, busy, error) = (self.app.clone(), self.google_busy.clone(), self.google_error.clone());
        std::thread::Builder::new()
            .name("google-connect".into())
            .spawn(move || {
                match app.google.connect(300.0) {
                    Ok(email) => {
                        app.store.update_settings(|s| s.google_email = email);
                        let _ = app.store.save_settings();
                        app.calendar.refresh_now();
                    }
                    Err(e) if yappr_core::google::is_google_error(&e) => *error.lock() = e.to_string(),
                    Err(e) => {
                        log::error!("google connect failed: {e:#}");
                        *error.lock() = "Couldn't connect to Google. Try again.".into();
                    }
                }
                busy.store(false, Ordering::SeqCst);
            })
            .ok();
        let mut st = self.google_status();
        st["busy"] = json!(true);
        st
    }

    fn google_disconnect(&self) -> Value {
        self.app.google.disconnect();
        self.store().update_settings(|s| s.google_email.clear());
        let _ = self.store().save_settings();
        self.google_error.lock().clear();
        self.app.calendar.refresh_now();
        self.google_status()
    }

    // ------------------------------------------------------------ settings
    fn save_settings(&self, changes: Map<String, Value>) -> Value {
        match validate_settings(&self.store().settings().to_json(), changes) {
            Err(msg) => json!({"ok": false, "error": msg}),
            Ok(new) => {
                let merged = {
                    let mut cur = self.store().settings().to_json();
                    if let Some(o) = cur.as_object_mut() {
                        for (k, v) in new {
                            o.insert(k, v);
                        }
                    }
                    cur
                };
                let next = yappr_core::config::Settings::from_json(merged.as_object().unwrap());
                if let Err(e) = apply_settings(self.store(), next) {
                    log::error!("saving settings: {e:#}");
                    return json!({"ok": false, "error": "Couldn't save your settings. Is the disk full?"});
                }
                let s = self.store().settings();
                self.app.reader.set_speed(s.read_speed);
                self.app.ui.set_bar_visible(s.show_bar);
                self.app.reload_settings();
                json!({"ok": true, "settings": s.editable_json()})
            }
        }
    }

    fn set_api_key(&self, provider: &str, key: &str) -> Result<bool> {
        if !PROVIDERS.iter().any(|(p, _)| *p == provider) {
            bail!("Unknown AI service");
        }
        Store::set_api_key(&*self.app.secrets, key.trim(), provider)?;
        self.app.reload_settings();
        Ok(!key.is_empty())
    }

    fn test_connection(&self, provider: &str, base_url: &str, model: &str, key: &str) -> Value {
        use yappr_core::cleanup::{system_prompt, user_message};
        use yappr_core::llm::{base_url_problem, make_llm, Chat, System};
        if provider == "openai" {
            if let Some(problem) = base_url_problem(base_url) {
                return json!({"ok": false, "message": problem});
            }
        }
        let key = if key.trim().is_empty() { Store::get_api_key(&*self.app.secrets, provider) } else { key.trim().to_string() };
        if key.is_empty() {
            return json!({"ok": false, "message": "Add your key first."});
        }
        let s = self.store().settings();
        let client = make_llm(provider, base_url, &key, model, s.price_in_per_m, s.price_out_per_m, &self.store().root.join("usage.jsonl"));
        let t = std::time::Instant::now();
        let r = client.chat(&System::Parts(system_prompt(&[], &[])), &user_message("um so this is uh a quick test of the the cleanup"), "test", 15.0, None, None);
        match r {
            Ok(out) => json!({"ok": true, "message": format!("Connected. Replied in {:.1} s", t.elapsed().as_secs_f64()), "sample": out}),
            Err(e) => {
                log::info!("test connection failed: {e:#}");
                json!({"ok": false, "message": yappr_core::llm::plain_error_of(&e)})
            }
        }
    }

    // ------------------------------------------------------------ my words
    fn add_word(&self, word: &str, sounds_like: &str) -> Result<Value> {
        let word = word.trim().to_string();
        if word.is_empty() {
            return Ok(self.dictionary_json());
        }
        let alias: Vec<String> = sounds_like.split(',').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect();
        // one step, so a spelling learned meanwhile isn't lost
        let new = self.store().update_dictionary(|entries| {
            let mut new: Vec<_> = entries.iter().filter(|e| e.word.to_lowercase() != word.to_lowercase()).cloned().collect();
            new.push(yappr_core::config::Entry { word: word.clone(), sounds_like: alias.clone() });
            (new.clone(), new)
        })?;
        Ok(serde_json::to_value(new)?)
    }

    fn remove_word(&self, word: &str) -> Result<Value> {
        let w = word.to_lowercase();
        let new = self.store().update_dictionary(|entries| {
            let new: Vec<_> = entries.iter().filter(|e| e.word.to_lowercase() != w).cloned().collect();
            (new.clone(), new)
        })?;
        Ok(serde_json::to_value(new)?)
    }
}

/// A meeting's folder. Only folders directly in the notes folder: an id can't point anywhere else.
fn meeting_dir(meetings_dir: &Path, mid: &str) -> Result<PathBuf> {
    let base = std::fs::canonicalize(meetings_dir).map_err(|_| anyhow!("No such meeting"))?;
    let d = std::fs::canonicalize(base.join(mid)).map_err(|_| anyhow!("No such meeting"))?;
    if mid.is_empty() || d.parent() != Some(base.as_path()) || !d.is_dir() {
        bail!("No such meeting");
    }
    Ok(yappr_win::system::strip_verbatim(&d)) // Explorer can't open \\?\ paths
}

fn minutes(d: &Path) -> Value {
    let Ok(t) = yappr_core::pyfmt::read_text(&d.join("transcript.md")) else { return Value::Null };
    let Some(last) = t.lines().filter(|l| l.starts_with('[')).last() else { return Value::Null };
    let re = fancy_regex::Regex::new(r"^\[(\d+):(\d+):(\d+)\]").unwrap();
    let Ok(Some(c)) = re.captures(last) else { return Value::Null };
    let n = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(0);
    let secs = n(1) * 3600 + n(2) * 60 + n(3);
    // Python round(): half to even
    json!(1.max(yappr_core::pyfmt::py_round(secs as f64 / 60.0, 0) as i64))
}

/// Only Google Calendar and Meet pages over https.
pub fn link_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_port.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_lowercase();
    ["calendar.google.com", "www.google.com", "meet.google.com"].contains(&host.as_str())
}

/// Check every change first, so a bad value never leaves half the changes applied (port of Api.save_settings).
/// `cur`: the current settings as JSON. Returns the new values to apply, or the message to show.
pub fn validate_settings(cur: &Value, changes: Map<String, Value>) -> Result<Map<String, Value>, String> {
    let changes: Map<String, Value> = changes.into_iter().filter(|(k, _)| EDITABLE.contains(&k.as_str())).collect();
    let provider = changes.get("llm_provider").or(cur.get("llm_provider")).and_then(Value::as_str).unwrap_or("").to_string();
    if !PROVIDERS.iter().any(|(p, _)| *p == provider) {
        return Err("Unknown AI service".into());
    }
    if provider == "openai" {
        let url = changes.get("llm_base_url").or(cur.get("llm_base_url")).and_then(Value::as_str).unwrap_or("");
        if let Some(problem) = yappr_core::llm::base_url_problem(url) {
            // the key would be sent there, so check before changing anything
            return Err(format!("{problem}. Nothing was saved."));
        }
    }
    let mut new = Map::new();
    for (k, v) in changes {
        let c = cur.get(&k).cloned().unwrap_or(Value::Null);
        let val = match &c {
            Value::Bool(_) => json!(truthy(&v)),
            Value::Number(n) => {
                let empty = v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty());
                if empty {
                    return Err("That box can't be empty. Nothing was saved.".into());
                }
                let f = match &v {
                    Value::Number(x) => x.as_f64(),
                    Value::String(s) => s.trim().parse::<f64>().ok(),
                    Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
                    _ => None,
                }
                .ok_or_else(|| "That isn't a number. Nothing was saved.".to_string())?;
                let out = if n.is_i64() || n.is_u64() {
                    // Python int(): "2.5" is an error, 2.5 truncates
                    if let Value::String(s) = &v {
                        s.trim().parse::<i64>().map_err(|_| "That isn't a number. Nothing was saved.".to_string())? as f64
                    } else {
                        f.trunc()
                    }
                } else {
                    f
                };
                if out < 0.0 {
                    return Err("That can't be below 0. Nothing was saved.".into());
                }
                if n.is_i64() || n.is_u64() { json!(out as i64) } else { json!(out) }
            }
            _ => match &v {
                Value::String(s) => json!(s),
                Value::Null => json!("None"),
                other => json!(other.to_string()),
            },
        };
        new.insert(k, val);
    }
    if new.get("retention_days").and_then(Value::as_f64).is_some_and(|d| d < 1.0) {
        // never quietly turn a cleared box into "delete everything older than a day"
        return Err("Keep things for at least 1 day. Nothing was saved.".into());
    }
    if let Some(sp) = new.get("read_speed").and_then(Value::as_f64) {
        new.insert("read_speed".into(), json!(yappr_tts::clamp_speed(sp)));
    }
    let voice = new.get("read_voice").or(cur.get("read_voice")).and_then(Value::as_str).unwrap_or("");
    if !yappr_tts::VOICES.iter().any(|(k, _)| *k == voice) {
        new.insert("read_voice".into(), json!("af_heart"));
    }
    Ok(new)
}

/// Use and write new settings. If they can't be written, the old ones stay, so the page never says "Saved" wrongly.
fn apply_settings(store: &Store, next: yappr_core::config::Settings) -> Result<()> {
    let old = store.settings();
    store.update_settings(|s| *s = next);
    if let Err(e) = store.save_settings() {
        store.update_settings(|s| *s = old);
        return Err(e);
    }
    Ok(())
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Null => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cur() -> Value {
        yappr_core::config::Settings::from_json(&Map::new()).to_json()
    }

    fn ch(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yappr-api-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn meeting_ids_cannot_escape_the_notes_folder() {
        let t = tmp("ids");
        let notes = t.join("notes");
        std::fs::create_dir_all(notes.join("2026-12-01_0900_Call").join("inner")).unwrap();
        std::fs::create_dir_all(t.join("secret")).unwrap();
        std::fs::write(notes.join("file.md"), "x").unwrap();
        let d = meeting_dir(&notes, "2026-12-01_0900_Call").unwrap();
        assert!(d.is_dir());
        assert!(!d.to_string_lossy().starts_with(r"\\?\"), "{}", d.display()); // Explorer can't open those
        let outside = t.join("secret").to_string_lossy().into_owned();
        for bad in ["", ".", "..", r"..\secret", "../secret", r"2026-12-01_0900_Call\inner", "2026-12-01_0900_Call/..", "file.md", "missing", r"C:\Windows", &outside] {
            assert!(meeting_dir(&notes, bad).is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn settings_that_cannot_be_written_are_not_used() {
        let t = tmp("unwritable");
        let store = Store::new(Some(t.clone()));
        let mut next = store.settings();
        next.show_bar = !next.show_bar;
        let before = store.settings().show_bar;
        std::fs::create_dir(store.settings_path()).unwrap(); // a folder in the way: the write must fail
        assert!(apply_settings(&store, next.clone()).is_err());
        assert_eq!(store.settings().show_bar, before);
        std::fs::remove_dir(store.settings_path()).unwrap();
        apply_settings(&store, next).unwrap();
        assert_eq!(store.settings().show_bar, !before);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn history_times_without_a_zone_are_local() {
        let f = |ts: &str| local(ts).map(|d| d.format("%Y-%m-%d %H:%M").to_string());
        assert_eq!(f("2026-12-18T09:05:00").as_deref(), Some("2026-12-18 09:05"));
        let now = chrono::Local::now();
        assert_eq!(f(&now.to_utc().to_rfc3339()), Some(now.format("%Y-%m-%d %H:%M").to_string()));
        assert_eq!(f("not a time"), None);
    }

    #[test]
    fn links_are_limited_to_google_calendar_and_meet() {
        assert!(link_allowed("https://meet.google.com/abc-defg-hij"));
        assert!(link_allowed("https://calendar.google.com/event?eid=1"));
        assert!(!link_allowed("http://meet.google.com/x"));
        assert!(!link_allowed("https://meet.google.com.evil.com/x"));
        assert!(!link_allowed("https://evil.com/?https://meet.google.com"));
        assert!(!link_allowed("file:///C:/Windows"));
    }

    #[test]
    fn settings_reject_bad_values_and_change_nothing() {
        assert_eq!(validate_settings(&cur(), ch(json!({"retention_days": "", "show_bar": false}))).unwrap_err(), "That box can't be empty. Nothing was saved.");
        assert_eq!(validate_settings(&cur(), ch(json!({"retention_days": "abc"}))).unwrap_err(), "That isn't a number. Nothing was saved.");
        assert_eq!(validate_settings(&cur(), ch(json!({"retention_days": 0}))).unwrap_err(), "Keep things for at least 1 day. Nothing was saved.");
        assert_eq!(validate_settings(&cur(), ch(json!({"price_in_per_m": -1}))).unwrap_err(), "That can't be below 0. Nothing was saved.");
        assert_eq!(validate_settings(&cur(), ch(json!({"llm_provider": "x"}))).unwrap_err(), "Unknown AI service");
        assert!(validate_settings(&cur(), ch(json!({"llm_provider": "openai", "llm_base_url": "http://evil.example.com/v1"}))).unwrap_err().ends_with("Nothing was saved."));
    }

    #[test]
    fn settings_coerce_like_python() {
        let n = validate_settings(&cur(), ch(json!({"read_speed": 5, "read_voice": "nope", "retention_days": "30", "show_bar": 0, "stt_threads": 9}))).unwrap();
        assert_eq!(n["read_speed"], json!(2.0));
        assert_eq!(n["read_voice"], json!("af_heart"));
        assert_eq!(n["retention_days"], json!(30));
        assert_eq!(n["show_bar"], json!(false));
        assert!(!n.contains_key("stt_threads")); // not editable from the window
    }
}
