//! Automatic updates from GitHub (port of updater.py for a compiled app).
//!
//! Yappr is one program, `yappr.exe`, in its install folder. Each install folder says how it updates in
//! `.yappr-update` (written by install.ps1), exactly as before:
//!
//! - `releases` (the default): follow published GitHub releases. A release is only published after the tests
//!   pass, and carries `yappr-windows-x64.zip` plus its SHA-256 (.github/workflows/release.yml).
//! - `main`: follow every change merged to main, through the `edge` pre-release the release workflow rebuilds
//!   on each merge. For the owner's own daily copy.
//! - `off`: never check.
//!
//! A copy is only ever moved forward. A copy built from source (not by the release workflow) is left alone and
//! just told that a new version is out, like a fork with changes was before.
//!
//! Nothing is sent except GitHub's release lookup and the download of the release file.
//! Installing happens in the update helper (`yappr.exe --update-helper plan.json`, see update_helper.rs), run
//! from a copy of the current exe outside the install folder after the app has quit and only while nobody is
//! using it.

use anyhow::{bail, Context, Result};
use parking_lot::Mutex;
use serde_json::{json, Value};
use sha1::Digest as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use yappr_core::config::getenv;

pub const REPO: &str = "jerahsiegal-source/yappr";
pub const RELEASES_PAGE: &str = "https://github.com/jerahsiegal-source/yappr/releases";
pub const CHANNEL_FILE: &str = ".yappr-update";
pub const CHANNELS: [&str; 3] = ["releases", "main", "off"];
pub const ASSET: &str = "yappr-windows-x64.zip";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Set by the release workflow: the commit this exe was built from. None = built from source.
pub const BUILD_COMMIT: Option<&str> = option_env!("YAPPR_COMMIT");

fn env_s(name: &str, default: f64) -> f64 {
    getenv(name).and_then(|v| v.parse().ok()).unwrap_or(default)
}

pub fn first_check_s() -> f64 {
    env_s("YAPPR_UPDATE_FIRST_CHECK_S", 120.0) // after startup, so a check never slows it down
}
pub fn check_every_s() -> f64 {
    env_s("YAPPR_UPDATE_EVERY_S", 4.0 * 3600.0)
}
pub fn idle_for_s() -> f64 {
    env_s("YAPPR_UPDATE_IDLE_S", 120.0) // no hotkey for this long before an automatic update installs
}
pub fn idle_poll_s() -> f64 {
    env_s("YAPPR_UPDATE_POLL_S", 20.0)
}

/// Strip the `\\?\` prefix std sometimes adds, so the folder's name matches what the Python app hashed.
pub fn plain_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p.to_path_buf(),
    }
}

/// The folder yappr.exe runs from (YAPPR_INSTALL_ROOT for tests).
pub fn install_root() -> PathBuf {
    if let Some(r) = getenv("YAPPR_INSTALL_ROOT") {
        return PathBuf::from(r);
    }
    let exe = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok()).unwrap_or_default();
    plain_path(exe.parent().unwrap_or(Path::new(".")))
}

pub fn releases_url() -> String {
    getenv("YAPPR_UPDATE_RELEASES_URL").unwrap_or_else(|| format!("https://api.github.com/repos/{REPO}/releases/latest"))
}

pub fn edge_url() -> String {
    getenv("YAPPR_UPDATE_EDGE_URL").unwrap_or_else(|| format!("https://api.github.com/repos/{REPO}/releases/tags/edge"))
}

pub fn read_channel(root: &Path) -> Option<String> {
    let v = std::fs::read_to_string(root.join(CHANNEL_FILE)).ok()?.trim().to_lowercase();
    CHANNELS.contains(&v.as_str()).then_some(v)
}

/// Per install folder, since two copies can share one data folder. Same name as the Python app's, so an
/// update from it finds the helper's files.
pub fn state_dir(data: &Path, root: &Path) -> PathBuf {
    let mut h = sha1::Sha1::new();
    h.update(root.to_string_lossy().to_lowercase().as_bytes());
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    data.join("update").join(&hex[..10])
}

pub fn version_tuple(v: &str) -> Vec<u64> {
    v.trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| part.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
        .collect()
}

fn version_lt(a: &str, b: &str) -> bool {
    let (mut x, mut y) = (version_tuple(a), version_tuple(b));
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    x < y
}

/// What this exe is: the identity the helper records as "old"/"new" (a release tag, or `edge@<commit>`).
pub fn my_ids() -> Vec<String> {
    let mut ids = vec![format!("v{VERSION}")];
    if let Some(c) = BUILD_COMMIT {
        ids.push(c.to_string());
        ids.push(format!("edge@{c}"));
    }
    ids
}

/// Whether an update helper's result is about this program: the version it moved to (or, if it failed, the one
/// it went back to) is this build. The Python helper of an older install records the git commit it moved to and
/// the release label, so a result with this version's label counts too.
pub fn result_is_mine(r: &Value, ids: &[String], version: &str) -> bool {
    let ok = r["ok"].as_bool() == Some(true);
    let key = if ok { "new" } else { "old" };
    if r[key].as_str().is_some_and(|v| ids.iter().any(|i| i == v)) {
        return true;
    }
    ok && r["label"].as_str() == Some(version)
}

/// Commit ids written by hand can be short or upper case: "ABC1234" is the same commit as "abc1234def...".
fn same_commit(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    a.len() >= 7 && b.len() >= 7 && (a.starts_with(&b) || b.starts_with(&a))
}

pub fn current_label() -> String {
    Build::this().label()
}

/// Which build is checking: this exe's version and the commit the release workflow built it from (None = built
/// from source). A parameter of `check_with` so tests can play any build.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    pub version: &'static str,
    pub commit: Option<&'static str>,
}

impl Build {
    pub fn this() -> Build {
        Build { version: VERSION, commit: BUILD_COMMIT }
    }

    fn label(&self) -> String {
        match self.commit {
            Some(c) => format!("{} ({})", self.version, &c[..c.len().min(7)]),
            None => format!("{} (built from source)", self.version),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub status: String, // "update" | "notify" | "up-to-date" | "off"
    pub current: String,
    pub target: String, // what to move to: "v0.3.0" or "edge@<commit>"
    pub label: String,  // the new version, in words: "0.3.0" or "main a1b2c3d"
    pub notes: String,
    pub reason: String,
    pub link: String,
    pub asset_url: String,
    pub sha256: String,
    /// The yappr.exe this check saw in the folder (the helper won't touch a folder that changed since).
    pub exe_sha256: String,
}

impl Check {
    fn new(status: &str, build: &Build) -> Check {
        Check { status: status.into(), current: build.label(), link: RELEASES_PAGE.into(), ..Default::default() }
    }
}

pub fn short_notes(text: &str, limit: usize) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().trim_start_matches(['-', '*', '•', ' ']).trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.to_lowercase().starts_with("commit:"))
        .collect();
    let s = lines.join("; ");
    if s.chars().count() <= limit {
        return s;
    }
    let cut: String = s.chars().take(limit - 1).collect();
    cut.trim_end_matches([';', ' ', ',']).to_string() + "…"
}

fn agent(url: &str) -> ureq::Agent {
    yappr_core::net::builder(url)
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent("Yappr-updater")
        .max_redirects(5)
        .build()
        .into()
}

/// GitHub's release JSON, or None if there is none (404).
pub fn get_release(url: &str) -> Result<Option<Value>> {
    match agent(url).get(url).header("Accept", "application/vnd.github+json").call() {
        Ok(r) => Ok(Some(r.into_body().read_json()?)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The zip's download address and SHA-256 (from GitHub's asset digest, else a `<asset>.sha256` file).
fn asset_of(rel: &Value) -> Result<(String, String)> {
    let assets = rel["assets"].as_array().cloned().unwrap_or_default();
    let find = |name: &str| assets.iter().find(|a| a["name"].as_str() == Some(name)).cloned();
    let zip = find(ASSET).context("the release has no Windows download")?;
    let url = zip["browser_download_url"].as_str().unwrap_or_default().to_string();
    if let Some(d) = zip["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")) {
        return Ok((url, d.to_lowercase()));
    }
    let sum = find(&format!("{ASSET}.sha256")).context("the release has no checksum")?;
    let sum_url = sum["browser_download_url"].as_str().unwrap_or_default();
    let text = agent(sum_url).get(sum_url).call()?.into_body().read_to_string()?;
    let sha = text.split_whitespace().next().unwrap_or_default().to_lowercase();
    if sha.len() != 64 {
        bail!("the release checksum is unreadable");
    }
    Ok((url, sha))
}

fn bad_versions(data: &Path, root: &Path) -> Vec<String> {
    std::fs::read_to_string(state_dir(data, root).join("bad-versions.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// What would an update do for this folder right now? Looks only; never changes anything.
/// `channel`: Some("") = read the folder's file. `build` and the release addresses come from `Wiring` (the app
/// passes this exe's build and GitHub; tests pass a local server).
pub fn check_with(root: &Path, data: &Path, channel: Option<&str>, build: &Build, releases_url: &str, edge_url: &str) -> Result<Check> {
    let channel: Option<String> = match channel {
        Some("") => read_channel(root),
        other => other.map(str::to_string),
    };
    if channel.as_deref() == Some("off") {
        return Ok(Check::new("off", build));
    }
    let main = channel.as_deref() == Some("main");
    let rel = if main { get_release(edge_url)? } else { get_release(releases_url)? };
    let Some(rel) = rel else {
        let mut c = Check::new("up-to-date", build);
        c.reason = "no releases yet".into();
        return Ok(c);
    };
    let mut found = Check::new("notify", build);
    found.link = rel["html_url"].as_str().unwrap_or(RELEASES_PAGE).to_string();
    let body = rel["body"].as_str().unwrap_or_default();
    found.notes = short_notes(body, 160);
    if main {
        let commit = fancy_regex::Regex::new(r"(?mi)^commit:\s*([0-9a-f]{7,40})")
            .unwrap()
            .captures(body)
            .ok()
            .flatten()
            .and_then(|c| c.get(1).map(|m| m.as_str().to_lowercase()))
            .context("the edge release doesn't say which commit it is")?;
        if build.commit.is_some_and(|c| same_commit(c, &commit)) {
            return Ok(Check::new("up-to-date", build));
        }
        found.target = format!("edge@{commit}");
        found.label = format!("main {}", &commit[..7]);
    } else {
        let tag = rel["tag_name"].as_str().unwrap_or_default().to_string();
        if !tag.starts_with('v') || !version_lt(build.version, &tag) {
            return Ok(Check::new("up-to-date", build));
        }
        found.label = tag.trim_start_matches('v').to_string();
        found.target = tag;
    }
    if bad_versions(data, root).contains(&found.target) {
        let mut c = Check::new("up-to-date", build);
        c.reason = format!("{} didn't work here before; waiting for the next one", found.label);
        return Ok(c);
    }
    if channel.is_none() {
        found.reason = "this copy isn't set up for automatic updates (run install.ps1 once)".into();
    } else if build.commit.is_none() {
        found.reason = "this copy was built from source".into();
    } else if !root.join("yappr.exe").is_file() {
        found.reason = "this copy isn't in its install folder".into();
    } else {
        let (url, sha) = asset_of(&rel)?;
        found.exe_sha256 = file_sha256(&root.join("yappr.exe"))?;
        found.asset_url = url;
        found.sha256 = sha;
        found.status = "update".into();
    }
    Ok(found)
}

pub fn file_sha256(p: &Path) -> Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = sha2::Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Download and unpack the new version next to the update state (not into the install folder).
pub fn stage(st: &Path, found: &Check) -> Result<PathBuf> {
    std::fs::create_dir_all(st)?;
    let zip = st.join("download.zip");
    crate::models::download(&found.asset_url, &zip, &found.sha256, None, &|_| {})?;
    let staged = st.join("staged");
    let _ = std::fs::remove_dir_all(&staged);
    crate::models::unzip_prefix(&zip, "", &staged)?;
    let _ = std::fs::remove_file(&zip);
    if !staged.join("yappr.exe").is_file() {
        bail!("the download has no yappr.exe");
    }
    Ok(staged)
}

/// Hand the update to a copy of this exe, which waits for this process to exit.
///
/// The plan carries the SHA-256 of the yappr.exe the check saw, so if the folder changed since (an update can
/// wait hours for Yappr to be idle), the helper leaves it alone.
pub fn start_helper(root: &Path, data: &Path, found: &Check, staged: &Path) -> Result<()> {
    let st = state_dir(data, root);
    std::fs::create_dir_all(&st)?;
    let helper = st.join("helper.exe");
    std::fs::copy(std::env::current_exe()?, &helper)?;
    let files: Vec<String> = std::fs::read_dir(staged)?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let plan = make_plan(root, &st, found, staged, files);
    std::fs::write(st.join("plan.json"), serde_json::to_string_pretty(&plan)?)?;
    crate::platform::spawn_detached(&helper, &["--update-helper".into(), st.join("plan.json").to_string_lossy().into_owned()], &st, &[])?;
    Ok(())
}

fn make_plan(root: &Path, st: &Path, found: &Check, staged: &Path, files: Vec<String>) -> Value {
    json!({
        "root": root, "state_dir": st, "staged": staged, "files": files,
        "old": my_ids().last().cloned().unwrap_or_default(), "old_sha256": found.exe_sha256,
        "new": found.target, "label": found.label, "notes": found.notes,
        "wait_pid": std::process::id(), "mutex": yappr_win::system::instance_name(),
    })
}

/// The outcome of the update that just ran (once), for the tray message.
pub fn take_last_result(data: &Path, root: &Path) -> Option<Value> {
    let f = state_dir(data, root).join("last-update.json");
    let r = serde_json::from_str(&std::fs::read_to_string(&f).ok()?).ok();
    let _ = std::fs::remove_file(&f);
    r
}

/// Tell the update helper that the version it started is up and running. True if a helper started us.
pub fn mark_healthy(data: &Path, root: &Path) -> bool {
    let Some(nonce) = std::env::var("YAPPR_UPDATE_NONCE").ok().filter(|n| !n.is_empty()) else { return false };
    std::env::remove_var("YAPPR_UPDATE_NONCE"); // the window and later helpers mustn't reuse it
    if !nonce.chars().all(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    let st = state_dir(data, root);
    let _ = std::fs::create_dir_all(&st);
    // running-<nonce> is for the Python bridge left by an upgrade from Python Yappr: the old helper deletes
    // healthy-<nonce> the moment it sees it, so the bridge watches this one instead (and deletes it).
    let _ = std::fs::write(st.join(format!("running-{nonce}")), "ok");
    std::fs::write(st.join(format!("healthy-{nonce}")), "ok").is_ok()
}

/// What the updater needs from the app.
pub trait Host: Send + Sync {
    fn data(&self) -> PathBuf;
    fn auto_update(&self) -> bool;
    fn busy(&self) -> bool;
    /// Seconds since Yappr was last used (0 while its window is open).
    fn idle_for(&self) -> f64;
    fn notify(&self, title: &str, text: &str);
    /// Stop anything new from starting, unless something already did. False = busy, try later.
    fn begin_update(&self) -> bool;
    fn cancel_update(&self);
    fn finish_for_update(&self);
}

/// Where the updater looks, how long it waits and how it hands over to the helper. `Wiring::from_env()` is what
/// the app uses; tests pass a local server, short waits and a stand-in for `start_helper`.
pub struct Wiring {
    pub build: Build,
    pub releases_url: String,
    pub edge_url: String,
    pub first_check_s: f64,
    pub check_every_s: f64,
    pub idle_for_s: f64,
    pub idle_poll_s: f64,
    pub install: fn(&Path, &Path, &Check, &Path) -> Result<()>,
}

impl Wiring {
    pub fn from_env() -> Wiring {
        Wiring {
            build: Build::this(),
            releases_url: releases_url(),
            edge_url: edge_url(),
            first_check_s: first_check_s(),
            check_every_s: check_every_s(),
            idle_for_s: idle_for_s(),
            idle_poll_s: idle_poll_s(),
            install: start_helper,
        }
    }
}

pub struct Updater {
    host: Arc<dyn Host>,
    root: PathBuf,
    w: Wiring,
    lock: Mutex<()>,
    pending: Mutex<Option<(Check, PathBuf)>>,
    manual: AtomicBool,
    notified: Mutex<std::collections::HashSet<String>>,
    wake: (std::sync::Mutex<bool>, std::sync::Condvar),
}

impl Updater {
    pub fn new(host: Arc<dyn Host>, root: PathBuf) -> Arc<Updater> {
        Updater::with_wiring(host, root, Wiring::from_env())
    }

    pub fn with_wiring(host: Arc<dyn Host>, root: PathBuf, w: Wiring) -> Arc<Updater> {
        Arc::new(Updater {
            host,
            root,
            w,
            lock: Mutex::new(()),
            pending: Mutex::new(None),
            manual: AtomicBool::new(false),
            notified: Mutex::new(Default::default()),
            wake: (std::sync::Mutex::new(false), std::sync::Condvar::new()),
        })
    }

    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new().name("updater".into()).spawn(move || me.run()).ok();
    }

    /// Tray / Settings: check right away, say what was found, and install as soon as Yappr is free.
    pub fn check_now(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new().name("update-check".into()).spawn(move || me.check_once(true)).ok();
    }

    fn wait(&self, secs: f64) {
        let (m, cv) = &self.wake;
        let mut woke = m.lock().unwrap();
        if !*woke {
            woke = cv.wait_timeout(woke, Duration::from_secs_f64(secs.max(0.0))).unwrap().0;
        }
        *woke = false;
    }

    fn wake(&self) {
        let (m, cv) = &self.wake;
        *m.lock().unwrap() = true;
        cv.notify_all();
    }

    fn run(self: Arc<Self>) {
        for name in ["YAPPR_UPDATE_RELEASES_URL", "YAPPR_UPDATE_EDGE_URL"] {
            if let Some(v) = getenv(name) {
                log::warn!("updates come from {name}={v}, not GitHub");
            }
        }
        self.wait(self.w.first_check_s); // a Check now in the first minutes isn't held up by this wait
        let mut last: Option<Instant> = None;
        loop {
            if self.host.auto_update() && last.is_none_or(|t| t.elapsed().as_secs_f64() >= self.w.check_every_s) {
                last = Some(Instant::now());
                self.check_once(false);
            }
            if self.pending.lock().is_some() {
                self.try_install();
            }
            self.wait(self.w.idle_poll_s);
        }
    }

    fn check_once(&self, manual: bool) {
        // a background check already running is skipped, but a click waits for it and then checks and answers
        let guard = if manual { self.lock.try_lock_for(Duration::from_secs(300)) } else { self.lock.try_lock() };
        let Some(_guard) = guard else { return };
        let channel = if manual || self.host.auto_update() { Some("") } else { Some("off") };
        let w = &self.w;
        let found = match check_with(&self.root, &self.host.data(), channel, &w.build, &w.releases_url, &w.edge_url) {
            Ok(f) => f,
            Err(e) => {
                log::warn!("update check failed: {e:#}");
                if manual {
                    self.host.notify("Couldn't check for updates", "Check your internet connection and try again.");
                }
                return;
            }
        };
        if manual && found.status == "off" {
            self.host.notify("Updates are off", "This copy of Yappr is set not to update (.yappr-update says off).");
            return;
        }
        log::info!("update check: {} {} {}", found.status, found.label, found.reason);
        match found.status.as_str() {
            "update" => {
                let already = self.pending.lock().as_ref().is_some_and(|(p, _)| p.target == found.target);
                if !already {
                    let st = state_dir(&self.host.data(), &self.root);
                    match stage(&st, &found) {
                        Ok(staged) => *self.pending.lock() = Some((found.clone(), staged)),
                        Err(e) => {
                            log::warn!("update download failed: {e:#}");
                            if manual {
                                self.host.notify("Couldn't download the update", "Check your internet connection and try again.");
                            }
                            return;
                        }
                    }
                }
                if manual {
                    self.manual.store(true, Ordering::SeqCst);
                    self.host.notify(&format!("Yappr {} is ready", found.label), "It installs as soon as you're not dictating, reading aloud or taking notes.");
                }
                self.wake();
            }
            "notify" => {
                let mut seen = self.notified.lock();
                if manual || !seen.contains(&found.label) {
                    seen.insert(found.label.clone());
                    self.host.notify(&format!("Yappr {} is out", found.label), &format!("Not installed automatically: {}. Get it at {}", found.reason, found.link));
                }
            }
            _ if manual => {
                self.host.notify("Yappr is up to date", &format!("You have {}.", found.current));
            }
            _ => {}
        }
    }

    fn try_install(&self) {
        let Some((found, staged)) = self.pending.lock().clone() else { return };
        if self.host.busy() {
            return;
        }
        let manual = self.manual.load(Ordering::SeqCst);
        if !manual && self.host.idle_for() < self.w.idle_for_s {
            return;
        }
        if !manual && !self.host.auto_update() {
            *self.pending.lock() = None;
            return;
        }
        if !self.host.begin_update() {
            return; // got busy at the last moment; try again on the next poll
        }
        if let Err(e) = (self.w.install)(&self.root, &self.host.data(), &found, &staged) {
            log::error!("could not start the update: {e:#}");
            self.host.cancel_update();
            *self.pending.lock() = None;
            return;
        }
        log::info!("updating to {} ({})", found.label, found.target);
        self.host.finish_for_update();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_commit_matches_short_or_upper_case() {
        let full = "0123456789abcdef0123456789abcdef01234567";
        assert!(same_commit(full, "0123456"));
        assert!(same_commit(full, "0123456789ABCDEF"));
        assert!(!same_commit(full, "0123457"));
        assert!(!same_commit(full, "012345")); // too short to mean anything
    }

    #[test]
    fn started_by_a_helper_leaves_a_marker_the_python_bridge_can_still_see() {
        // the Python helper deletes healthy-<nonce> as soon as it sees it; the bridge watches running-<nonce>
        let d = std::env::temp_dir().join(format!("yappr-mark-healthy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (data, root) = (d.join("data"), d.join("install"));
        std::env::set_var("YAPPR_UPDATE_NONCE", "abc123");
        assert!(mark_healthy(&data, &root));
        let st = state_dir(&data, &root);
        assert!(st.join("healthy-abc123").exists());
        assert!(st.join("running-abc123").exists());
        assert!(std::env::var("YAPPR_UPDATE_NONCE").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn python_helper_result_counts_for_this_version() {
        // upgrading from the Python Yappr: its helper records the git commit it moved to and the release label
        let r = serde_json::json!({"ok": true, "old": "f8eef6011d", "new": "e5fee42338aa", "label": "0.2.0"});
        assert!(result_is_mine(&r, &["v0.2.0".to_string()], "0.2.0"));
        assert!(!result_is_mine(&r, &["v0.2.1".to_string()], "0.2.1"));
        let failed = serde_json::json!({"ok": false, "old": "v0.2.0", "new": "v0.2.1", "label": "0.2.1"});
        assert!(result_is_mine(&failed, &["v0.2.0".to_string()], "0.2.0"));
        assert!(!result_is_mine(&failed, &["v0.2.1".to_string()], "0.2.1"));
    }

    #[test]
    fn versions_compare_like_python() {
        assert_eq!(version_tuple("v0.10.2"), vec![0, 10, 2]);
        assert_eq!(version_tuple("1.10-beta2"), vec![1, 10]);
        assert!(version_lt("0.2.0", "v0.10.0"));
        assert!(!version_lt("0.2.0", "v0.2"));
        assert!(version_lt("0.2", "v0.2.1"));
    }

    #[test]
    fn state_dir_matches_python() {
        // python: sha1(str(Path(r"C:\Users\me\Yappr")).lower().encode()).hexdigest()[:10]
        let d = state_dir(Path::new("D"), Path::new(r"C:\Users\me\Yappr"));
        let mut h = sha1::Sha1::new();
        h.update(br"c:\users\me\yappr");
        let want: String = h.finalize().iter().take(5).map(|b| format!("{b:02x}")).collect();
        assert_eq!(d, Path::new("D").join("update").join(want));
    }

    #[test]
    fn notes_are_short() {
        assert_eq!(short_notes("## Changes\n- One\n- Two\ncommit: abc1234\n", 160), "One; Two");
        let long = "x".repeat(300);
        assert_eq!(short_notes(&long, 20).chars().count(), 20);
    }

    #[test]
    fn plain_path_drops_verbatim_prefix() {
        assert_eq!(plain_path(Path::new(r"\\?\C:\a\b")), PathBuf::from(r"C:\a\b"));
        assert_eq!(plain_path(Path::new(r"C:\a")), PathBuf::from(r"C:\a"));
    }

    #[test]
    fn version_numbers_compare_by_leading_digits() {
        assert_eq!(version_tuple("v0.4.10-beta2"), vec![0, 4, 10]);
        assert_eq!(version_tuple("0.5rc1"), vec![0, 5]);
        assert!(version_lt("1.2", "v1.2.3"));
        assert!(version_lt("0.9.9", "v0.10.0")); // numbers, not text
    }

    // ------------------------------------------------------------ a local stand-in for GitHub
    use std::collections::HashMap;
    use std::io::{Read, Write};

    use std::sync::atomic::AtomicUsize;

    type Routes = Arc<Mutex<HashMap<String, Vec<u8>>>>;

    /// Serves fixed answers on 127.0.0.1 (404 for anything else) and records every path asked for.
    struct Server {
        base: String,
        routes: Routes,
        hits: Arc<Mutex<Vec<String>>>,
    }

    impl Server {
        fn start() -> Server {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let routes: Routes = Default::default();
            let hits: Arc<Mutex<Vec<String>>> = Default::default();
            let (r, h) = (routes.clone(), hits.clone());
            std::thread::spawn(move || {
                for mut conn in listener.incoming().flatten() {
                    let mut req = Vec::new();
                    let mut buf = [0u8; 4096];
                    while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                        match conn.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => req.extend_from_slice(&buf[..n]),
                        }
                    }
                    let line = String::from_utf8_lossy(&req).lines().next().unwrap_or_default().to_string();
                    let path = line.split_whitespace().nth(1).unwrap_or_default().to_string();
                    h.lock().push(path.clone());
                    let (status, body) = match r.lock().get(&path) {
                        Some(b) => ("200 OK", b.clone()),
                        None => ("404 Not Found", b"{}".to_vec()),
                    };
                    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n", body.len());
                    let _ = conn.write_all(head.as_bytes());
                    let _ = conn.write_all(&body);
                }
            });
            Server { base, routes, hits }
        }

        fn url(&self, path: &str) -> String {
            format!("{}{path}", self.base)
        }

        fn set(&self, path: &str, body: impl Into<Vec<u8>>) {
            self.routes.lock().insert(path.to_string(), body.into());
        }

        fn hits(&self, path: &str) -> usize {
            self.hits.lock().iter().filter(|p| *p == path).count()
        }

        /// A release with the Windows zip (holding a yappr.exe) and its digest, as GitHub's API returns it.
        fn release(&self, path: &str, tag: &str, body: &str) {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            zip.start_file("yappr.exe", zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(format!("yappr {tag}").as_bytes()).unwrap();
            let bytes = zip.finish().unwrap().into_inner();
            let sha: String = sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            let zip_path = format!("/download/{tag}/{ASSET}");
            self.set(&zip_path, bytes);
            let rel = json!({
                "tag_name": tag, "body": body, "html_url": "https://example.invalid/r",
                "assets": [{"name": ASSET, "browser_download_url": self.url(&zip_path), "digest": format!("sha256:{sha}")}],
            });
            self.set(path, rel.to_string());
        }
    }

    const C1: &str = "1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const C2: &str = "2222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C3: &str = "3333333ccccccccccccccccccccccccccccccccc";
    const RELEASED: Build = Build { version: "0.2.0", commit: Some(C1) };
    const FROM_SOURCE: Build = Build { version: "0.2.0", commit: None };

    /// An install folder (with yappr.exe and the given channel) and a data folder, removed afterwards.
    struct World {
        tmp: PathBuf,
        root: PathBuf,
        data: PathBuf,
        srv: Server,
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.tmp);
        }
    }

    fn world(name: &str, channel: Option<&str>) -> World {
        let tmp = std::env::temp_dir().join(format!("yappr-updater-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (root, data) = (tmp.join("install"), tmp.join("data"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(root.join("yappr.exe"), "old").unwrap();
        if let Some(c) = channel {
            std::fs::write(root.join(CHANNEL_FILE), format!("{c}\n")).unwrap();
        }
        World { tmp, root, data, srv: Server::start() }
    }

    impl World {
        fn check(&self, build: Build) -> Check {
            check_with(&self.root, &self.data, Some(""), &build, &self.srv.url("/latest"), &self.srv.url("/edge")).unwrap()
        }
    }

    fn edge_body(commit: &str) -> String {
        format!("commit: {commit}\n\n- Read-aloud starts faster\n")
    }

    #[test]
    fn main_channel_takes_edge() {
        let w = world("main", Some("main"));
        w.srv.release("/edge", "edge", &edge_body(C1));
        assert_eq!(w.check(RELEASED).status, "up-to-date"); // edge is this very build
        w.srv.release("/edge", "edge", &edge_body(C2));
        let found = w.check(RELEASED);
        assert_eq!((found.status.as_str(), found.target.as_str()), ("update", format!("edge@{C2}").as_str()));
        assert_eq!(found.label, "main 2222222");
        assert_eq!(found.notes, "Read-aloud starts faster");
        assert!(found.asset_url.ends_with(ASSET) && found.sha256.len() == 64);
        assert_eq!(w.srv.hits("/latest"), 0); // the main channel doesn't wait for releases
        assert_eq!(std::fs::read_to_string(w.root.join("yappr.exe")).unwrap(), "old"); // checking changes nothing
    }

    #[test]
    fn the_plan_names_the_exe_the_check_saw_not_the_one_there_hours_later() {
        let w = world("planned", Some("releases"));
        w.srv.release("/latest", "v0.3.0", "- x");
        let seen = file_sha256(&w.root.join("yappr.exe")).unwrap();
        let found = w.check(RELEASED);
        std::fs::write(w.root.join("yappr.exe"), "another build, put here while the update waited").unwrap();
        let plan = make_plan(&w.root, &w.data, &found, &w.tmp, vec![]);
        assert_eq!(plan["old_sha256"], seen); // so the helper sees the folder changed and leaves it alone
    }

    #[test]
    fn releases_channel_ignores_edge_until_a_release() {
        let w = world("releases", Some("releases"));
        w.srv.release("/edge", "edge", &edge_body(C2)); // main moved, but nothing released
        let found = w.check(RELEASED);
        assert_eq!((found.status.as_str(), found.reason.as_str()), ("up-to-date", "no releases yet"));
        w.srv.release("/latest", "v0.3.0", "- Faster cleanup\n- New voice");
        let found = w.check(RELEASED);
        assert_eq!((found.status.as_str(), found.target.as_str(), found.label.as_str()), ("update", "v0.3.0", "0.3.0"));
        assert_eq!(found.notes, "Faster cleanup; New voice");
        assert_eq!(w.srv.hits("/edge"), 0);
    }

    #[test]
    fn a_build_newer_than_the_latest_release_is_up_to_date() {
        let w = world("ahead", Some("releases"));
        let newer = Build { version: "0.3.1", commit: Some(C2) };
        for tag in ["v0.3.0", "v0.3.1", "v0.3"] {
            w.srv.release("/latest", tag, "- x");
            assert_eq!(w.check(newer).status, "up-to-date", "{tag}: never move a copy backwards");
        }
        w.srv.release("/latest", "v0.3.2", "- x");
        assert_eq!(w.check(newer).status, "update");
    }

    #[test]
    fn built_from_source_only_notifies() {
        let w = world("source", Some("releases"));
        w.srv.release("/latest", "v9.0.0", "- x");
        let found = w.check(FROM_SOURCE);
        assert_eq!((found.status.as_str(), found.label.as_str()), ("notify", "9.0.0"));
        assert!(found.reason.contains("built from source"), "{}", found.reason);
        assert!(found.asset_url.is_empty());
        assert!(found.current.contains("built from source"));
        // a copy without .yappr-update is only told too
        std::fs::remove_file(w.root.join(CHANNEL_FILE)).unwrap();
        let found = w.check(RELEASED);
        assert_eq!(found.status, "notify");
        assert!(found.reason.contains("isn't set up"), "{}", found.reason);
        // and Check now on a source build says so, but never downloads or installs anything
        std::fs::write(w.root.join(CHANNEL_FILE), "releases").unwrap();
        let (host, u) = updater(&w, FROM_SOURCE);
        u.check_once(true);
        assert_eq!(host.notes.lock().last().map(String::as_str), Some("Yappr 9.0.0 is out"));
        assert!(u.pending.lock().is_none());
        assert_eq!(w.srv.hits(&format!("/download/v9.0.0/{ASSET}")), 0);
    }

    #[test]
    fn off_never_checks() {
        let w = world("off", Some("off"));
        w.srv.release("/latest", "v9.0.0", "- x");
        w.srv.release("/edge", "edge", &edge_body(C2));
        assert_eq!(w.check(RELEASED).status, "off");
        // auto-update turned off in Settings: the background check doesn't ask either
        std::fs::write(w.root.join(CHANNEL_FILE), "releases").unwrap();
        let (host, u) = updater(&w, RELEASED);
        host.auto.store(false, Ordering::SeqCst);
        u.check_once(false);
        assert!(w.srv.hits.lock().is_empty(), "asked {:?}", w.srv.hits.lock());
        assert!(u.pending.lock().is_none());
        // a manual check on an `off` folder answers without asking either
        std::fs::write(w.root.join(CHANNEL_FILE), "off").unwrap();
        u.check_once(true);
        assert!(w.srv.hits.lock().is_empty());
        assert_eq!(host.notes.lock().last().map(String::as_str), Some("Updates are off"));
    }

    #[test]
    fn a_version_that_failed_is_not_tried_again() {
        let w = world("bad", Some("releases"));
        let st = state_dir(&w.data, &w.root);
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join("bad-versions.json"), json!(["v0.3.0", format!("edge@{C2}")]).to_string()).unwrap();
        w.srv.release("/latest", "v0.3.0", "- broken");
        let found = w.check(RELEASED);
        assert_eq!(found.status, "up-to-date");
        assert!(found.reason.contains("didn't work here before"), "{}", found.reason);
        w.srv.release("/latest", "v0.3.1", "- fixed");
        assert_eq!(w.check(RELEASED).target, "v0.3.1");
        // the same on the main channel
        std::fs::write(w.root.join(CHANNEL_FILE), "main").unwrap();
        w.srv.release("/edge", "edge", &edge_body(C2));
        assert_eq!(w.check(RELEASED).status, "up-to-date");
        w.srv.release("/edge", "edge", &edge_body(C3));
        assert_eq!(w.check(RELEASED).target, format!("edge@{C3}"));
    }

    // ------------------------------------------------------------ the updater and the app
    struct FakeHost {
        data: PathBuf,
        auto: AtomicBool,
        busy: AtomicBool,
        idle_s: Mutex<f64>,
        begin_ok: AtomicBool,
        began: AtomicUsize,
        cancelled: AtomicUsize,
        finished: AtomicUsize,
        notes: Mutex<Vec<String>>,
    }

    impl Host for FakeHost {
        fn data(&self) -> PathBuf {
            self.data.clone()
        }
        fn auto_update(&self) -> bool {
            self.auto.load(Ordering::SeqCst)
        }
        fn busy(&self) -> bool {
            self.busy.load(Ordering::SeqCst)
        }
        fn idle_for(&self) -> f64 {
            *self.idle_s.lock()
        }
        fn notify(&self, title: &str, _text: &str) {
            self.notes.lock().push(title.to_string());
        }
        fn begin_update(&self) -> bool {
            self.began.fetch_add(1, Ordering::SeqCst);
            self.begin_ok.load(Ordering::SeqCst)
        }
        fn cancel_update(&self) {
            self.cancelled.fetch_add(1, Ordering::SeqCst);
        }
        fn finish_for_update(&self) {
            self.finished.fetch_add(1, Ordering::SeqCst);
        }
    }

    static INSTALLS: AtomicUsize = AtomicUsize::new(0);
    static INSTALL_FAILS: AtomicBool = AtomicBool::new(false);

    /// Stands in for start_helper: counts the hand-overs instead of starting a helper.
    fn fake_install(_root: &Path, _data: &Path, _found: &Check, _staged: &Path) -> Result<()> {
        INSTALLS.fetch_add(1, Ordering::SeqCst);
        if INSTALL_FAILS.load(Ordering::SeqCst) {
            bail!("could not start the helper");
        }
        Ok(())
    }

    fn wiring(w: &World, build: Build) -> Wiring {
        Wiring {
            build,
            releases_url: w.srv.url("/latest"),
            edge_url: w.srv.url("/edge"),
            first_check_s: 3600.0,
            check_every_s: 4.0 * 3600.0,
            idle_for_s: 120.0,
            idle_poll_s: 3600.0,
            install: fake_install,
        }
    }

    fn updater(w: &World, build: Build) -> (Arc<FakeHost>, Arc<Updater>) {
        INSTALLS.store(0, Ordering::SeqCst);
        INSTALL_FAILS.store(false, Ordering::SeqCst);
        let host = Arc::new(FakeHost {
            data: w.data.clone(),
            auto: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            idle_s: Mutex::new(1e6),
            begin_ok: AtomicBool::new(true),
            began: AtomicUsize::new(0),
            cancelled: AtomicUsize::new(0),
            finished: AtomicUsize::new(0),
            notes: Mutex::new(Vec::new()),
        });
        let u = Updater::with_wiring(host.clone(), w.root.clone(), wiring(w, build));
        (host, u)
    }

    #[test]
    fn check_now_answers_even_while_a_background_check_runs() {
        let w = world("checknow", Some("main"));
        w.srv.release("/edge", "edge", &edge_body(C2));
        let (host, u) = updater(&w, RELEASED);
        let bg = u.lock.lock(); // a background check is under way
        let u2 = u.clone();
        let t = std::thread::spawn(move || u2.check_once(true));
        std::thread::sleep(Duration::from_millis(500));
        assert!(host.notes.lock().is_empty(), "it waits for the background check");
        drop(bg);
        t.join().unwrap();
        assert_eq!(host.notes.lock().last().map(String::as_str), Some("Yappr main 2222222 is ready"));
        let pending = u.pending.lock().clone().expect("the update is staged");
        assert_eq!(pending.0.target, format!("edge@{C2}"));
        assert!(pending.1.join("yappr.exe").is_file());
        assert!(u.manual.load(Ordering::SeqCst)); // installs as soon as Yappr is free, without waiting for idle
    }

    #[test]
    fn the_first_automatic_check_runs_soon_after_boot() {
        let w = world("boot", Some("releases"));
        let host = Arc::new(FakeHost {
            data: w.data.clone(),
            auto: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            idle_s: Mutex::new(0.0),
            begin_ok: AtomicBool::new(false),
            began: AtomicUsize::new(0),
            cancelled: AtomicUsize::new(0),
            finished: AtomicUsize::new(0),
            notes: Mutex::new(Vec::new()),
        });
        let mut wi = wiring(&w, RELEASED);
        wi.first_check_s = 0.0;
        let u = Updater::with_wiring(host, w.root.clone(), wi);
        u.start(); // the thread then sleeps for an hour between polls; it ends with the test process
        let t0 = Instant::now();
        while w.srv.hits("/latest") == 0 && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(w.srv.hits("/latest"), 1, "the first check runs right after the first wait, not hours later");
    }

    #[test]
    fn an_update_never_begins_while_yappr_is_busy() {
        let w = world("busy", Some("releases"));
        w.srv.release("/latest", "v0.3.0", "- x");
        let (host, u) = updater(&w, RELEASED);
        u.check_once(false); // an automatic check finds and stages it
        assert!(u.pending.lock().is_some());
        let installs = || INSTALLS.load(Ordering::SeqCst);

        host.busy.store(true, Ordering::SeqCst); // dictating, reading aloud or taking notes
        u.try_install();
        assert_eq!((host.began.load(Ordering::SeqCst), installs()), (0, 0));

        host.busy.store(false, Ordering::SeqCst);
        *host.idle_s.lock() = 10.0; // used a moment ago: an automatic update waits for idle
        u.try_install();
        assert_eq!((host.began.load(Ordering::SeqCst), installs()), (0, 0));

        *host.idle_s.lock() = 1e6;
        host.begin_ok.store(false, Ordering::SeqCst); // got busy at the last moment
        u.try_install();
        assert_eq!((host.began.load(Ordering::SeqCst), installs(), host.finished.load(Ordering::SeqCst)), (1, 0, 0));
        assert!(u.pending.lock().is_some(), "tried again on the next poll");

        host.begin_ok.store(true, Ordering::SeqCst);
        u.try_install();
        assert_eq!((installs(), host.finished.load(Ordering::SeqCst), host.cancelled.load(Ordering::SeqCst)), (1, 1, 0));
    }

    #[test]
    fn a_failed_hand_over_lets_yappr_carry_on() {
        let w = world("handover", Some("releases"));
        w.srv.release("/latest", "v0.3.0", "- x");
        let (host, u) = updater(&w, RELEASED);
        u.check_once(false);
        INSTALL_FAILS.store(true, Ordering::SeqCst);
        u.try_install();
        assert_eq!(INSTALLS.load(Ordering::SeqCst), 1);
        assert_eq!((host.cancelled.load(Ordering::SeqCst), host.finished.load(Ordering::SeqCst)), (1, 0)); // not quit
        assert!(u.pending.lock().is_none());
    }

    #[test]
    fn channel_file() {
        let d = std::env::temp_dir().join(format!("yappr-chan-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(read_channel(&d), None);
        std::fs::write(d.join(CHANNEL_FILE), "Main\n").unwrap();
        assert_eq!(read_channel(&d).as_deref(), Some("main"));
        std::fs::write(d.join(CHANNEL_FILE), "weekly").unwrap();
        assert_eq!(read_channel(&d), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
