use crate::{audio, bar::Command, meeting, notes, runtime::App, startup};
use anyhow::{bail, ensure, Result};
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    sync::{atomic::Ordering::SeqCst, Arc},
    thread,
    time::Instant,
};
use yappr_core::{calendar_watch::allowed_link, config, llm, storage, Entry, Settings};
const EDITABLE:&str="llm_provider llm_base_url llm_model llm_summary_model price_in_per_m price_out_per_m use_llm_cleanup learn_from_edits screen_context stt_idle_unload_min mic_device meetings_dir retention_days calendar_ics_url calendar_prompt_min_before read_voice read_speed show_bar auto_update";
fn voices() -> Value {
    Value::Object(
        yappr_tts::VOICES
            .into_iter()
            .map(|(id, label)| (id.to_owned(), json!(label)))
            .collect(),
    )
}
fn editable(s: &Settings) -> Value {
    let mut v = json!(s);
    v.as_object_mut()
        .unwrap()
        .retain(|k, _| EDITABLE.split_whitespace().any(|x| x == k));
    v
}
pub(crate) fn changes(s: &Settings, input: &Value) -> Result<Settings> {
    let mut obj = json!(s);
    let fields = editable(s);
    for (k, v) in input
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("Expected settings"))?
    {
        let Some(old) = fields.get(k) else { continue };
        obj[k] = if old.is_boolean() {
            json!(match v {
                Value::Bool(x) => *x,
                Value::Null => false,
                Value::String(x) => !x.is_empty(),
                _ => v.as_f64() != Some(0.),
            })
        } else if old.is_number() {
            let text = v.as_str().map(str::trim);
            ensure!(
                !v.is_null() && text != Some(""),
                "That box can't be empty. Nothing was saved."
            );
            let n = v
                .as_f64()
                .or_else(|| text?.parse::<f64>().ok())
                .filter(|f| f.is_finite())
                .ok_or_else(|| anyhow::anyhow!("That isn't a number. Nothing was saved."))?;
            ensure!(n >= 0., "That can't be below 0. Nothing was saved.");
            if k == "retention_days" {
                ensure!(
                    n >= 1.,
                    "Keep things for at least 1 day. Nothing was saved."
                );
                ensure!(
                    text.is_none_or(|v| v.parse::<i32>().is_ok()) && n <= i32::MAX as f64,
                    "That isn't a number. Nothing was saved."
                );
                json!(n as i32)
            } else {
                json!(n)
            }
        } else {
            json!(v.as_str().unwrap_or_default())
        };
    }
    let mut s: Settings = serde_json::from_value(obj)?;
    ensure!(
        matches!(s.llm_provider.as_str(), "openai" | "claude"),
        "Unknown AI service"
    );
    if let Some(e) = llm::base_url_problem(&s.llm_base_url).filter(|_| s.llm_provider == "openai") {
        bail!("{e}. Nothing was saved.")
    }
    if voices().get(&s.read_voice).is_none() {
        s.read_voice = "af_heart".into()
    }
    s.read_speed = (s.read_speed.clamp(0.8, 2.) * 100.).round() / 100.;
    Ok(s)
}
fn open(path: &str) -> Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let wide: Vec<_> = path.encode_utf16().chain([0]).collect();
    let p = std::ptr::null();
    let code = unsafe { ShellExecuteW(std::ptr::null_mut(), p, wide.as_ptr(), p, p, 1) };
    ensure!(code as usize > 32, "Could not open");
    Ok(())
}
fn open_link(url: &str, launch: impl FnOnce(&str) -> Result<()>) -> Result<bool> {
    if !allowed_link(url) {
        return Ok(false);
    }
    launch(url)?;
    Ok(true)
}
#[test]
fn browser_dispatch() {
    let mut opened = vec![];
    for url in [
        "https://meet.google.com/abc",
        "https://evil.example.com/",
        "http://meet.google.com/abc",
        "file:///C:/Windows/system32/calc.exe",
    ] {
        assert_eq!(
            open_link(url, |u| {
                opened.push(u.to_owned());
                Ok(())
            })
            .unwrap(),
            url == "https://meet.google.com/abc"
        )
    }
    assert_eq!(opened, ["https://meet.google.com/abc"])
}
impl App {
    fn status(&self) -> Value {
        let connected = self.google.connected();
        let mut error = self.google_error.lock().unwrap().clone();
        if connected && error.is_empty() {
            error = self.google.problem();
            if error.is_empty() {
                error = self.calendar.lock().unwrap().last_error.clone()
            }
        }
        json!({"available":self.google.configured(),"connected":connected,"email":if connected{self.store.settings().google_email}else{String::new()},"busy":self.signing.load(SeqCst),"error":error})
    }
    fn save(&self, v: &Value) -> Result<Value> {
        let s = match changes(&self.store.settings(), v) {
            Ok(s) => s,
            Err(e) => return Ok(json!({"ok":false,"error":e.to_string()})),
        };
        self.store.save_settings(s.clone())?;
        *self.llm.lock().unwrap() = Arc::new(meeting::client(&self.store));
        self.reader.set_speed(s.read_speed);
        self.stt.set_idle(s.stt_idle_unload_min);
        self.bar.send(Command::Visible(s.show_bar));
        if !s.learn_from_edits {
            self.watcher.cancel()
        }
        self.refresh.store(true, SeqCst);
        Ok(json!({"ok":true,"settings":editable(&s)}))
    }
    pub fn dispatch(self: &Arc<Self>, method: &str, args: Vec<Value>) -> Result<Value> {
        let arg = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or("");
        let a = arg(0);
        let limit = || args.first().and_then(Value::as_u64).unwrap_or(200) as usize;
        let store = &self.store;
        let mut s = store.settings();
        let root = &store.root;
        let base = Path::new(&s.meetings_dir);
        let dir = || notes::folder(base, a);
        let last = || storage::read_history(root, 1).into_iter().next();
        let ok = json!(true);
        Ok(match method {
            "log" => {
                if config::getenv("YAPPR_TEST_VAULT").is_some() && a.starts_with("probe-") {
                    self.log(format!(
                        "window page: {}",
                        a.chars().take(500).collect::<String>()
                    ));
                } else {
                    self.warn("window page error");
                }
                ok
            }
            "state" => {
                json!({"settings":editable(&s),"provider_defaults":{"claude":config::provider_defaults("claude"),"openai":config::provider_defaults("openai")},"providers":{"claude":"Claude (Anthropic)","openai":"OpenAI-compatible"},"has_key":{"claude":!store.vault.get_api_key("claude").is_empty(),"openai":!store.vault.get_api_key("openai").is_empty()},"voices":voices(),"start_with_windows":startup::enabled(),"version":env!("YAPPR_VERSION"),"onboarded":store.onboarded(),"checklist_hidden":root.join(".checklist-hidden").exists(),"dictated_once":last().is_some(),"calendar_connected":!s.calendar_ics_url.is_empty()||self.google.connected(),"google":self.status(),"meeting_active":self.in_call(),"dictionary":store.dictionary(),"bar_moved":s.bar_position.len()==2})
            }
            "today" => notes::today(
                store,
                self.calendar
                    .lock()
                    .unwrap()
                    .next_event(chrono::Utc::now())
                    .cloned(),
            ),
            "meetings" => json!(notes::list(base, limit())),
            "meeting" => notes::detail(&dir()?, a),
            "transcript" => json!(notes::markdown(&dir()?, "transcript.md")),
            "dictations" => json!(notes::dictations(store, limit())),
            "resummarize" => {
                let _guard = self.gate.lock().unwrap();
                if !self.closing.load(SeqCst) {
                    let _work = crate::runtime::Work::start(&self.finishing);
                    drop(_guard);
                    let result = dir().and_then(|path| meeting::summarize(&path, store));

                    result?;
                }
                ok
            }
            "open_notes_folder" => {
                let d = if a.is_empty() {
                    base.to_owned()
                } else {
                    dir()?
                };
                fs::create_dir_all(&d)?;
                open(&d.to_string_lossy())?;
                ok
            }
            "open_link" => json!(open_link(a, open)?),
            "toggle_meeting" => {
                // Today refreshes once after the RPC returns. Complete just the
                // capture transition here, not transcription or summarization.
                if let Some(action) = self.start_toggle(None) {
                    action
                        .join()
                        .map_err(|_| anyhow::anyhow!("Meeting action failed"))?;
                }
                ok
            }
            "google_status" => self.status(),
            "google_connect" => {
                if !self.signing.swap(true, SeqCst) {
                    self.google_error.lock().unwrap().clear();
                    let app = self.clone();
                    thread::spawn(move || {
                        match app.google.connect() {
                            Ok(email) => {
                                let _ = app.store.update_settings(|s| s.google_email = email);
                                app.refresh.store(true, SeqCst);
                            }
                            Err(e) => *app.google_error.lock().unwrap() = e.to_string(),
                        }
                        app.signing.store(false, SeqCst);
                    });
                }
                let mut v = self.status();
                v["busy"] = ok;
                v
            }
            "google_cancel" => {
                self.google.cancel();
                self.status()
            }
            "google_disconnect" => {
                self.google.disconnect()?;
                store.update_settings(|s| s.google_email.clear())?;
                self.google_error.lock().unwrap().clear();
                self.refresh.store(true, SeqCst);
                self.status()
            }
            "save_settings" => self.save(args.first().unwrap_or(&Value::Null))?,
            "set_api_key" => {
                ensure!(matches!(a, "claude" | "openai"), "Unknown AI service");
                store.vault.set_api_key(a, arg(1).trim())?;
                *self.llm.lock().unwrap() = Arc::new(meeting::client(store));
                json!(!arg(1).is_empty())
            }
            "check_updates" => {
                self.check_updates();
                ok
            }
            "reset_bar_position" => {
                store.update_settings(|s| s.bar_position.clear())?;
                self.bar.send(Command::Position(None));
                ok
            }
            "set_start_with_windows" => {
                let on = args.first() == Some(&ok);
                startup::set(on)?;
                json!(on)
            }
            "test_connection" => {
                s.llm_provider = a.into();
                s.llm_base_url = arg(1).into();
                s.llm_model = arg(2).into();
                llm::test_connection(store, &s, arg(3))
            }
            "usage" => llm::usage_summary(&root.join("usage.jsonl"), 30),
            "microphones" => json!(audio::microphones().unwrap_or_default()),
            "hear_sample" => {
                let r = self.save(&json!({"read_voice":a,"read_speed":args.get(1)}))?;
                let _guard = self.read_lock.lock().unwrap();
                if !self.closing.load(SeqCst)
                    && r["ok"] == true
                    && !self.recording()
                    && !self.in_call()
                {
                    self.reader.speak("This is how I'll sound when I read to you. Highlight any text, press Control Alt X, and I'll read it aloud.",&store.settings().read_voice,Instant::now())?;
                }
                ok
            }
            "add_word" | "remove_word" => {
                let word = a.trim();
                if word.is_empty() {
                    return Ok(json!(store.dictionary()));
                }
                store.update_dictionary(|entries| {
                    let mut d = entries.to_vec();
                    d.retain(|e| e.word.to_lowercase() != word.to_lowercase());
                    if method == "add_word" {
                        d.push(Entry {
                            word: word.into(),
                            sounds_like: arg(1)
                                .split(',')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(String::from)
                                .collect(),
                        })
                    }
                    let v = json!(d);
                    (d, v)
                })?
            }
            "finish_onboarding" => {
                store.set_onboarded()?;
                ok
            }
            "take_page" => json!(std::mem::take(&mut *self.page.lock().unwrap())),
            "dismiss_checklist" => {
                fs::write(root.join(".checklist-hidden"), "Hidden from Today.\r\n")?;
                ok
            }
            "last_dictation" => last()
                .map(|h| json!({"text":h["text"],"ts":h["ts"]}))
                .unwrap_or_default(),
            _ => bail!("no method {method}"),
        })
    }
}

#[test]
fn fixes2_settings() {
    let s = Settings::default();
    assert_eq!(
        changes(&s, &json!({"retention_days":3.5}))
            .unwrap()
            .retention_days,
        3
    );
    assert!(changes(&s, &json!({"retention_days":"3.5"})).is_err());
    assert_eq!(
        changes(&s, &json!({"llm_provider":"x"}))
            .err()
            .unwrap()
            .to_string(),
        "Unknown AI service"
    );
}
