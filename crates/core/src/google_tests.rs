use super::*;
use crate::calendar_watch::*;
use std::collections::HashMap;
use tempfile::tempdir;
use tiny_http::{Response, Server};
type Map = HashMap<String, String>;
fn query(s: &str) -> Map {
    url::form_urlencoded::parse(s.as_bytes())
        .into_owned()
        .collect()
}
struct Fake {
    g: GoogleAccount,
    s: std::sync::Arc<Server>,
    _root: tempfile::TempDir,
}
impl Drop for Fake {
    fn drop(&mut self) {
        self.g.vault.set(USER, "").unwrap()
    }
}
impl Fake {
    fn new() -> Self {
        let t = tempdir().unwrap();
        let root = t.path();
        let vault = Vault(format!(
            "google-test-{}",
            root.file_name().unwrap().to_string_lossy()
        ));
        let mut g = GoogleAccount::new(root.into(), vault);
        std::fs::write(
            root.join("google-client.json"),
            r#"{"installed":{"client_id":"abc","client_secret":"s"}}"#,
        )
        .unwrap();
        let s = Server::http("127.0.0.1:0").unwrap();
        let base = format!("http://{}", s.server_addr());
        g.token = format!("{base}/token");
        g.revoke = format!("{base}/revoke");
        g.events = format!("{base}/events");
        Self {
            g,
            s: s.into(),
            _root: t,
        }
    }
    fn serve(&self, answers: Vec<(&'static str, Value)>) -> std::thread::JoinHandle<Vec<Map>> {
        let s = self.s.clone();
        std::thread::spawn(move || {
            answers
                .into_iter()
                .map(|(path, body)| {
                    let mut r = s.recv_timeout(Duration::from_secs(12)).unwrap().unwrap();
                    let mut data = String::new();
                    r.as_reader().read_to_string(&mut data).unwrap();
                    if path == "/events" {
                        assert!(r.url().starts_with("/events?"));
                        assert!(r
                            .headers()
                            .iter()
                            .any(|h| h.field.equiv("authorization")
                                && h.value.as_str() == "Bearer at2"));
                        data = r.url().split_once('?').unwrap().1.into()
                    } else {
                        assert_eq!(r.url(), path)
                    }
                    r.respond(Response::from_string(body.to_string())).unwrap();
                    query(&data)
                })
                .collect()
        })
    }
    fn browser(&self, deny: bool) -> (Result<String>, Map, Vec<String>) {
        self.redirect(if deny {
            "error=access_denied"
        } else {
            "code=the-code"
        })
    }
    fn redirect(&self, response: &'static str) -> (Result<String>, Map, Vec<String>) {
        let mut auth = Map::new();
        let mut join = None;
        let r = self.g.connect_with(Duration::from_secs(10), |s| {
            auth = query(s.split_once('?').unwrap().1);
            let a = auth.clone();
            join = Some(std::thread::spawn(move || {
                let get = |params: &str| {
                    ureq::get(&format!("{}/?{params}", a["redirect_uri"]))
                        .timeout(Duration::from_secs(5))
                        .call()
                        .unwrap()
                        .into_string()
                        .unwrap()
                };
                let missing = ureq::get(&format!("{}/favicon.ico", a["redirect_uri"]))
                    .timeout(Duration::from_secs(5))
                    .call();
                assert!(matches!(missing, Err(ureq::Error::Status(404, _))));
                vec![
                    get("state=wrong&code=evil"),
                    get(&format!("state={}&{}", a["state"], response)),
                ]
            }));
            Ok(())
        });
        (r, auth, join.unwrap().join().unwrap())
    }
}
#[test]
fn connect_pkce_wrong_state() {
    let f = Fake::new();
    let id = format!("x.{}.y", B64.encode(r#"{"email":"me@example.com"}"#));
    let server=f.serve(vec![("/token",json!({"refresh_token":"rt1","access_token":"at1","expires_in":3600,"id_token":id,"scope":format!("openid email {CALENDAR_SCOPE}")}))]);
    let (r, a, pages) = f.browser(false);
    assert_eq!(r.unwrap(), "me@example.com");
    assert!(pages[0].contains("That sign-in link is out of date"));
    assert!(pages[0].contains("Go back to Yappr and click Connect again."));
    assert!(pages[1].contains("Yappr is connected to Google"));
    assert!(pages[1].contains("You can close this tab and go back to Yappr."));
    assert!(a["redirect_uri"].starts_with("http://127.0.0.1:"));
    assert_eq!(a["code_challenge_method"], "S256");
    assert_eq!(a["access_type"], "offline");
    assert_eq!(a["scope"], format!("openid email {CALENDAR_SCOPE}"));
    let posts = server.join().unwrap();
    let data = &posts[0];
    assert_eq!(data["code"], "the-code");
    assert_eq!(data["redirect_uri"], a["redirect_uri"]);
    assert_eq!(
        B64.encode(Sha256::digest(data["code_verifier"].as_bytes())),
        a["code_challenge"]
    );
    assert_eq!(f.g.refresh_token(), "rt1");
    assert!(f.g.connected());
    assert_eq!(f.g.access_token().unwrap(), "at1")
}
#[test]
fn cancelled() {
    let f = Fake::new();
    let (result, _, pages) = f.browser(true);
    assert!(pages[1].contains("Not connected"));
    assert!(pages[1].contains("Nothing was shared with Yappr. You can close this tab."));
    assert!(result.unwrap_err().to_string().contains("cancelled"));
    assert!(!f.g.connected() && f.s.try_recv().unwrap().is_none())
}
#[test]
fn partial_grant() {
    let f = Fake::new();
    let server = f.serve(vec![
        (
            "/token",
            json!({"refresh_token":"rt1","scope":"openid email"}),
        ),
        ("/revoke", json!({})),
    ]);
    assert_eq!(
        f.browser(false).0.unwrap_err().to_string(),
        "Yappr needs the box that lets it see your calendar ticked. Click Connect and tick it."
    );
    assert!(!f.g.connected());
    assert_eq!(server.join().unwrap()[1]["token"], "rt1")
}
#[test]
fn client_discovery() {
    let f = Fake::new();
    assert_eq!(load_client(&f.g.root), Some(("abc".into(), "s".into())));
    std::fs::write(
        f.g.root.join("google-client.json"),
        r#"{"client_id":"raw","client_secret":"s"}"#,
    )
    .unwrap();
    assert_eq!(load_client(&f.g.root), Some(("raw".into(), "s".into())));
    std::fs::remove_file(f.g.root.join("google-client.json")).unwrap();
    assert!(!f.g.configured());
    assert!(f
        .g
        .connect_with(Duration::ZERO, |_| panic!())
        .unwrap_err()
        .to_string()
        .contains("isn't set up"))
}
#[test]
fn refresh_revocation_and_source_preference() {
    let f = Fake::new();
    f.g.vault.set(USER, "rt1").unwrap();
    let srv = f.serve(vec![
        ("/token", json!({"access_token":"at2"})),
        ("/events", json!({"items":[]})),
        ("/token", json!({"error":"invalid_grant"})),
        ("/token", json!({"error":"network"})),
        ("/revoke", json!({})),
    ]);
    assert_eq!(f.g.access_token().unwrap(), "at2");
    let mut w = CalendarWatcher::default();
    let now = chrono::Utc::now();
    w.fetch(now, Some(&f.g), "missing.ics");
    assert!(w.last_error.is_empty());
    f.g.state.lock().unwrap().access = None;
    w.fetch(now, Some(&f.g), "");
    assert!(w.last_error.contains("stopped accepting") && f.g.problem().contains("sign in again"));
    assert!(f
        .g
        .access_token()
        .unwrap_err()
        .to_string()
        .contains("internet"));
    f.g.disconnect().unwrap();
    assert!(!f.g.connected());
    let posts = srv.join().unwrap();
    assert_eq!(posts[0]["refresh_token"], "rt1");
    let fmt =
        |d: chrono::DateTime<chrono::Utc>| d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    assert_eq!(
        posts[1]["timeMin"],
        fmt(now - chrono::Duration::minutes(10))
    );
    assert_eq!(posts[1]["timeMax"], fmt(now + chrono::Duration::hours(12)));
    assert_eq!(posts[1]["singleEvents"], "true");
    assert_eq!(posts[1]["orderBy"], "startTime");
    assert_eq!(posts[1]["maxResults"], "50");
    assert_eq!(posts[4]["token"], "rt1");
    let p = f.g.root.join("test.ics");
    std::fs::write(&p,format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nDTSTART:{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",now.format("%Y%m%dT%H%M%SZ"))).unwrap();
    w.fetch(now, Some(&f.g), p.to_str().unwrap());
    assert_eq!(w.events.len(), 1, "{}", w.last_error)
}

#[test]
fn fixes2_revoke() {
    let f = Fake::new();
    f.g.vault.set(USER, "test").unwrap();
    std::thread::scope(|scope| {
        let t = scope.spawn(|| f.g.disconnect());
        let req = f.s.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        let free = f.g.state.try_lock().is_ok();
        req.respond(Response::empty(200)).unwrap();
        t.join().unwrap().unwrap();
        assert!(free);
    });
}

#[test]
fn fixes2_expiry() {
    let mut s = State::default();
    for seconds in [61, 59] {
        cache(&mut s, &json!({"access_token":"x","expires_in":seconds}));
        assert_eq!(s.access.as_ref().unwrap().1 > Instant::now(), seconds == 61);
    }
}

#[test]
fn fixes2_calendar_http() {
    let f = Fake::new();
    f.g.vault.set(USER, "fixture").unwrap();
    let now = chrono::Utc::now();
    for (status, expected) in [
        (401, ""),
        (
            403,
            "Google says Yappr can't read this calendar. Click Connect and allow calendar access.",
        ),
        (500, "Google Calendar answered with an error (HTTP 500)."),
        (302, OFFLINE),
    ] {
        cache(
            &mut f.g.state.lock().unwrap(),
            &json!({"access_token":"old"}),
        );
        let server = f.s.clone();
        let t =
            std::thread::spawn(move || {
                let request = || {
                    server
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap()
                        .unwrap()
                };
                let first = request();
                assert!(first.url().starts_with("/events?"));
                first
                    .respond(Response::empty(status).with_header(
                        tiny_http::Header::from_bytes("Location", "/redirect").unwrap(),
                    ))
                    .unwrap();
                if status == 401 {
                    let token = request();
                    assert_eq!(token.url(), "/token");
                    token
                        .respond(Response::from_string(r#"{"access_token":"new"}"#))
                        .unwrap();
                    let retry = request();
                    assert!(retry.headers().iter().any(
                        |h| h.field.equiv("Authorization") && h.value.as_str() == "Bearer new"
                    ));
                    retry.respond(Response::from_string("{}")).unwrap();
                } else if status == 302 {
                    assert!(server
                        .recv_timeout(Duration::from_millis(200))
                        .unwrap()
                        .is_none());
                }
            });
        let result = f.g.events(now, now);
        t.join().unwrap();
        if expected.is_empty() {
            assert_eq!(result.unwrap(), json!({}));
        } else {
            assert_eq!(result.unwrap_err().to_string(), expected);
        }
    }
}
#[test]
fn fixes2_sign_in() {
    let f = Fake::new();
    assert_eq!(
        f.g.connect_with(Duration::ZERO, |_| Ok(()))
            .unwrap_err()
            .to_string(),
        "Google didn't answer in time. Click Connect to try again."
    );
    assert_eq!(
        f.browser(true).0.unwrap_err().to_string(),
        "Not connected: Google sign-in was cancelled."
    );
    for (reply, expected) in [
        (
            json!({"error":"network"}),
            "Couldn't reach Google. Check your internet connection and try again.",
        ),
        (
            json!({}),
            "Google didn't finish connecting. Click Connect to try again.",
        ),
    ] {
        let srv = f.serve(vec![("/token", reply)]);
        assert_eq!(f.browser(false).0.unwrap_err().to_string(), expected);
        srv.join().unwrap();
    }
}

#[test]
fn fixes2_client_environment() {
    if std::env::var_os("YAPPR_CLIENT_CHILD").is_some() {
        assert_eq!(
            load_client(Path::new(".")),
            Some(("fixture".into(), "fixture-secret".into()))
        );
        return;
    }
    let d = tempdir().unwrap();
    assert!(std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "google_auth::tests::fixes2_client_environment"])
        .env("YAPPR_TEST_VAULT", "YapprFixtureGoogleClient")
        .env("YAPPR_DATA_DIR", d.path())
        .env("YAPPR_CLIENT_CHILD", "1")
        .env("YAPPR_GOOGLE_CLIENT_ID", " fixture ")
        .env("YAPPR_GOOGLE_CLIENT_SECRET", "fixture-secret")
        .status()
        .unwrap()
        .success());
}

#[test]
fn fixes2_sign_in_failures() {
    let f = Fake::new();
    assert_eq!(
        f.g.connect_with(Duration::from_secs(2), |_| {
            f.g.cancel();
            Ok(())
        })
        .unwrap_err()
        .to_string(),
        "Connecting was cancelled."
    );
    assert_eq!(
        f.redirect("error=denied").0.unwrap_err().to_string(),
        "Google didn't let Yappr connect. Try again."
    );
    // A deliberately oversized synthetic token exceeds the Windows blob limit.
    let server = f.serve(vec![(
        "/token",
        json!({"refresh_token":"r".repeat(10000),"scope":CALENDAR_SCOPE}),
    )]);
    assert_eq!(
        f.browser(false).0.unwrap_err().to_string(),
        "Windows wouldn't let Yappr save the sign-in in Credential Manager."
    );
    server.join().unwrap();
    assert!(!f.g.connected());
    std::fs::remove_file(f._root.path().join("google-client.json")).unwrap();
    assert_eq!(f.g.connect_with(Duration::ZERO, |_| panic!()).unwrap_err().to_string(),
        "Google sign-in isn't set up in this copy of Yappr yet. See the README, under Google Calendar.");
}

#[test]
fn slow_refresh_leaves_the_state_free() {
    let f = Fake::new();
    f.g.vault.set(USER, "rt").unwrap();
    std::thread::scope(|scope| {
        let token = scope.spawn(|| f.g.access_token());
        let request = f.s.recv_timeout(Duration::from_secs(12)).unwrap().unwrap();
        let free = f.g.state.try_lock().is_ok();
        if free {
            // A disconnect during the request must not be undone by its answer.
            f.g.vault.set(USER, "").unwrap();
        }
        let body = r#"{"access_token":"late","expires_in":3600}"#;
        request.respond(Response::from_string(body)).unwrap();
        let result = token.join().unwrap();
        assert!(free, "the state was locked while Google answered");
        assert_eq!(result.unwrap_err().to_string(), "Not connected to Google.");
        assert!(f.g.state.lock().unwrap().access.is_none());
    });
}
