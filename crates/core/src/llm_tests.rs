use super::*;
use crate::{Entry, Vault};
use tempfile::tempdir;
use tiny_http::{Header, Response, Server};
fn server(c: &mut LlmClient, status: u16, reply: Value) -> std::thread::JoinHandle<Value> {
    let srv = Server::http("127.0.0.1:0").unwrap();
    c.base = format!("http://{}/v1", srv.server_addr());
    if c.claude {
        c.base.truncate(c.base.len() - 3)
    }
    let claude = c.claude;
    std::thread::spawn(move || {
        let mut req = srv.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
        let header = |k: &str| {
            req.headers()
                .iter()
                .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(k))
                .unwrap()
                .value
                .as_str()
        };
        if claude {
            assert_eq!(req.url(), "/v1/messages");
            assert_eq!(header("anthropic-version"), "2023-06-01");
            assert_eq!(header("x-api-key"), "test")
        } else {
            assert_eq!(req.url(), "/v1/chat/completions");
            assert_eq!(header("authorization"), "Bearer test")
        }
        let v = serde_json::from_reader(req.as_reader()).unwrap();
        req.respond(
            Response::from_string(reply.to_string())
                .with_status_code(status)
                .with_header(Header::from_bytes("Location", "/stolen").unwrap()),
        )
        .unwrap();
        if status == 302 {
            assert!(srv
                .recv_timeout(Duration::from_millis(200))
                .unwrap()
                .is_none())
        }
        v
    })
}
fn reply() -> Value {
    json!({"content":[{"type":"thinking"},{"type":"text","text":" Send the deck to Priya. "}],"usage":{"input_tokens":30,"output_tokens":5,"cache_read_input_tokens":1200},"choices":[{"message":{"content":"Ok."}}]})
}
#[test]
fn messages() {
    let t = tempdir().unwrap();
    let p = t.path().join("usage.jsonl");
    let mut c = make_llm(&Settings::default(), "test".into(), p.clone());
    assert!(c.claude);
    let srv = server(&mut c, 200, reply());
    let u = "<dictation>send the deck to priya</dictation>";
    assert_eq!(
        c.chat(
            System::Text("sys prompt"),
            u,
            "dictation",
            4.,
            None,
            Some(256)
        )
        .unwrap(),
        "Send the deck to Priya."
    );
    assert_eq!(
        srv.join().unwrap(),
        json!({"model":"claude-haiku-5-5","max_tokens":256,"system":"sys prompt","messages":[{"role":"user","content":u}],"thinking":{"type":"disabled"},"output_config":{"effort":"low"}})
    );
    let srv = server(&mut c, 200, reply());
    c.chat(
        System::Parts(&[
            "long fixed rules".into(),
            "Use these exact spellings: Acme".into(),
            "".into(),
        ]),
        "u",
        "dictation",
        4.,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        srv.join().unwrap()["system"],
        json!([{"type":"text","text":"long fixed rules","cache_control":{"type":"ephemeral","ttl":"1h"}},{"type":"text","text":"Use these exact spellings: Acme"}])
    );
    let rec: Value =
        serde_json::from_str(std::fs::read_to_string(&p).unwrap().lines().last().unwrap()).unwrap();
    assert_eq!(rec["cache_read"], 1200);
    assert!((rec["usd"].as_f64().unwrap() - 0.0000175).abs() < 1e-6);
    std::fs::remove_file(&p).unwrap();
    let mut r = reply();
    r["usage"] = json!({"input_tokens":20000,"output_tokens":1000});
    let srv = server(&mut c, 200, r);
    c.chat(
        System::Text("summary prompt"),
        "[0:00:01] Me: hi",
        "meeting-summary",
        120.,
        None,
        None,
    )
    .unwrap();
    let b = srv.join().unwrap();
    assert!(b.get("thinking").is_none());
    assert_eq!(b["max_tokens"], 16000);
    let rec: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!(rec["model"], "claude-haiku-5-5");
    assert_eq!(rec["in"], 20000);
    assert_eq!(rec["out"], 1000);
    assert_eq!(rec["usd"], 0.0025);
    assert_eq!(usage_summary(&p, 30)["calls"], 1);
    let srv = server(&mut c, 200, json!({"stop_reason":"refusal"}));
    assert!(c
        .chat(System::Text("s"), "u", "dictation", 4., None, None)
        .is_err());
    srv.join().unwrap();
    c.key.clear();
    assert!(
        !c.available()
            && c.chat(System::Text("s"), "u", "dictation", 4., None, None)
                .is_err()
    )
}
#[test]
fn openai() {
    for url in [
        "https://api.openai.com/v1",
        "https://openrouter.ai/api/v1",
        "http://localhost:11434/v1",
        "http://127.0.0.1:1234/v1",
        "http://[::1]:8080/v1",
    ] {
        assert!(base_url_problem(url).is_none())
    }
    for url in [
        "http://api.openai.com/v1",
        "http://localhost.evil.com/v1",
        "ftp://example.com",
        "api.openai.com/v1",
        "",
    ] {
        assert!(base_url_problem(url).is_some())
    }
    let t = tempdir().unwrap();
    let mut c = make_llm(
        &Settings {
            llm_provider: "openai".into(),
            llm_base_url: "http://api.example.com/v1".into(),
            ..Default::default()
        },
        "test".into(),
        t.path().join("u"),
    );
    assert!(!c.claude);
    let send = |c: &LlmClient| {
        c.chat(
            System::Parts(&["fixed".into(), "".into()]),
            "u",
            "dictation",
            4.,
            None,
            None,
        )
    };
    assert!(send(&c).unwrap_err().to_string().contains("https"));
    let srv = server(&mut c, 302, json!({}));
    assert!(send(&c).unwrap_err().to_string().contains("redirect"));
    srv.join().unwrap();
    let srv = server(&mut c, 200, reply());
    send(&c).unwrap();
    assert_eq!(
        srv.join().unwrap()["messages"][0],
        json!({"role":"system","content":"fixed"})
    )
}
#[test]
#[ignore = "requires baseline archive and Python venv"]
fn python_compat() {
    let t = tempdir().unwrap();
    let p = t.path();
    let v = Vault(format!(
        "yappr-compat-{}",
        p.file_name().unwrap().to_string_lossy()
    ));
    let python = |mode: &str| {
        assert!(
            std::process::Command::new(std::env::var("BASE_PYTHON").unwrap())
                .args(["tests/compat.py", &v.0, mode])
                .env("YAPPR_DATA_DIR", p)
                .env("NO_PROXY", "127.0.0.1")
                .status()
                .unwrap()
                .success()
        )
    };
    struct Erase(Vault);
    impl Drop for Erase {
        fn drop(&mut self) {
            for u in ["anthropic-api-key", "llm-api-key", "google-refresh-token"] {
                self.0.set(u, "").unwrap()
            }
        }
    }
    let _erase = Erase(v.clone());
    python("write");
    let s = Store::with_vault(p, v.clone()).unwrap();
    assert_eq!(s.settings().google_email, "me@example.com");
    assert_eq!(
        json!(s.dictionary()),
        json!([{"word":"José","sounds_like":["hose"]}])
    );
    assert_eq!(crate::storage::read_history(p, 10)[0]["text"], "Python");
    let log = p.join("usage.jsonl");
    assert_eq!(usage_summary(&log, 30)["calls"], 2);
    for u in ["anthropic-api-key", "llm-api-key", "google-refresh-token"] {
        assert_eq!(v.get(u).unwrap(), format!("python-λ-{u}"));
        v.set(u, &format!("rust-λ-{u}")).unwrap()
    }
    println!("Python -> Rust settings, dictionary, history, usage, 3 WinVault accounts OK");
    let requests: Value =
        serde_json::from_slice(&std::fs::read(p.join("requests.json")).unwrap()).unwrap();
    for (i, provider) in ["claude", "openai"].into_iter().enumerate() {
        let mut c = make_llm(
            &Settings {
                llm_provider: provider.into(),
                ..Default::default()
            },
            "test".into(),
            log.clone(),
        );
        let srv = server(&mut c, 200, reply());
        c.chat(
            System::Parts(&system_prompt(&s.dictionary(), &["Bryan".into()])),
            &user_message("Ask José and Bryan."),
            "dictation",
            10.,
            None,
            Some(256),
        )
        .unwrap();
        assert_eq!(srv.join().unwrap(), requests[i]);
        println!("{provider} captured JSON bodies equal, including prompts")
    }
    s.update_settings(|s| s.read_speed = 1.7).unwrap();
    s.save_dictionary(vec![Entry {
        word: "Café".into(),
        sounds_like: vec!["cafe".into()],
    }])
    .unwrap();
    crate::storage::append_history(p, json!({"text":"Rust"})).unwrap();
    python("read")
}
#[test]
fn connection_test_and_timeout() {
    let t = tempdir().unwrap();
    let store = Store::with_vault(
        t.path(),
        Vault(format!(
            "connection-test-{}",
            t.path().file_name().unwrap().to_string_lossy()
        )),
    )
    .unwrap();
    let mut s = Settings {
        llm_provider: "openai".into(),
        ..Default::default()
    };
    let mut c = make_llm(&s, "test".into(), t.path().join("usage.jsonl"));
    let srv = server(&mut c, 200, reply());
    s.llm_base_url = c.base.clone();
    assert!(store.vault.get_api_key("openai").is_empty());
    let result = test_connection(&store, &s, "test");
    assert!(store.vault.get_api_key("openai").is_empty());
    assert_eq!(result["ok"], true);
    assert_eq!(result["sample"], "Ok.");
    let req = srv.join().unwrap();
    assert_eq!(
        req["messages"][1]["content"],
        "<transcript>um so this is uh a quick test of the the cleanup</transcript>"
    );
    let slow = Server::http("127.0.0.1:0").unwrap();
    c.base = format!("http://{}", slow.server_addr());
    let now = Instant::now();
    let timeout = c
        .chat(System::Text("s"), "u", "dictation", 0.1, None, None)
        .unwrap_err();
    assert_eq!(diagnostic(&timeout), "timeout", "{timeout}");
    assert_eq!(
        plain_error(&timeout.to_string()),
        "Couldn't reach the AI service. Check your internet connection and the service address.",
        "{timeout}"
    );
    assert!(now.elapsed() < Duration::from_secs(5));
    assert_eq!(usage_summary(&t.path().join("usage.jsonl"), 30)["calls"], 1)
}

#[test]
fn monthly_usage() {
    let t = tempdir().unwrap();
    let p = t.path().join("sample");
    assert_eq!(
        usage_summary(&p, 30),
        json!({"calls":0,"tokens_in":0,"tokens_out":0,"usd":0.0,"days_with_use":0,"span_days":1.0,"projected_month_usd":0.0})
    );
    let now = Utc::now();
    for days in [30, 10, 2, 2] {
        append_record(
            &p,
            json!({"ts":now-chrono::TimeDelta::days(days),"in":23,"out":11,"usd":0.123456}),
        )
        .unwrap();
    }
    assert_eq!(
        usage_summary(&p, 30),
        json!({"calls":3,"tokens_in":69,"tokens_out":33,"usd":0.3704,"days_with_use":2,"span_days":10.0,"projected_month_usd":1.11})
    );
}

#[test]
fn refuse_remote_http() {
    let t = tempdir().unwrap();
    let store = Store::with_vault(t.path(), Vault("YapprFixture-invalid-url".into())).unwrap();
    let s = Settings {
        llm_provider: "openai".into(),
        llm_base_url: "http://example.com".into(),
        ..Default::default()
    };
    assert_eq!(
        test_connection(&store, &s, ""),
        json!({"ok":false,"message":"Base URL must start with https:// (plain http is allowed only for localhost)"})
    );
}

#[test]
fn fixes2_provider() {
    let t = tempdir().unwrap();
    let path = t.path().join("usage.jsonl");
    let mut c = make_llm(&Settings::default(), "test".into(), path.clone());
    let send = |c: &LlmClient| c.chat(System::Text("s"), "u", "dictation", 2., None, None);
    let mut data = reply();
    data["usage"] = json!({"cache_creation_input_tokens":1000000});
    let h = server(&mut c, 200, data);
    send(&c).unwrap();
    h.join().unwrap();
    let rec: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(rec["cache_write"], 1000000);
    assert_eq!(rec["usd"], c.input * 2.);
    for (status, expected, n) in [
        (401, "Claude rejected the API key", 1),
        (429, "Claude rate limit reached", 2),
        (500, "Claude HTTP 500: private", 2),
    ] {
        let srv = Server::http("127.0.0.1:0").unwrap();
        c.base = format!("http://{}", srv.server_addr());
        let h = std::thread::spawn(move || {
            for _ in 0..n {
                srv.recv_timeout(Duration::from_secs(4))
                    .unwrap()
                    .unwrap()
                    .respond(Response::from_string("private").with_status_code(status))
                    .unwrap();
            }
        });
        let e = send(&c).unwrap_err();
        h.join().unwrap();
        assert_eq!(e.to_string(), expected);
        assert_eq!(diagnostic(&e), format!("HTTP {status}"));
    }
    let h = server(&mut c, 200, json!({"stop_reason":"refusal"}));
    assert_eq!(
        send(&c).unwrap_err().to_string(),
        "Claude declined this request"
    );
    h.join().unwrap();
    let e = send(&c).unwrap_err();
    assert!(e.to_string().starts_with("Claude request failed:"));
    assert_eq!(
        plain_error(&e.to_string()),
        "Couldn't reach the AI service. Check your internet connection and the service address."
    );
    c.claude = false;
    let h = server(&mut c, 200, json!({}));
    assert!(send(&c)
        .unwrap_err()
        .to_string()
        .contains("unexpected response"));
    h.join().unwrap();
    for i in 0..3 {
        let mut x = make_llm(&Settings::default(), "test".into(), t.path().join("u"));
        [&mut x.key, &mut x.model, &mut x.base][i].clear();
        assert!(!x.available());
        assert_eq!(send(&x).unwrap_err().to_string(), "no API key configured");
    }
}
#[test]
fn fixes2_private_categories() {
    for (source, expected) in [
        ("HTTP 503: secret", "HTTP 503"),
        ("Dns Failed: secret", "DNS"),
        ("connection refused: secret", "refused"),
        ("TLS handshake: secret", "TLS"),
        ("timed out: secret", "timeout"),
    ] {
        assert_eq!(diagnostic(&anyhow::anyhow!(source)), expected);
    }
}
