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

pub fn current_label() -> String {
    match BUILD_COMMIT {
        Some(c) => format!("{VERSION} ({})", &c[..c.len().min(7)]),
        None => format!("{VERSION} (built from source)"),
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
}

impl Check {
    fn new(status: &str) -> Check {
        Check { status: status.into(), current: current_label(), link: RELEASES_PAGE.into(), ..Default::default() }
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

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent("Yappr-updater")
        .max_redirects(5)
        .build()
        .into()
}

/// GitHub's release JSON, or None if there is none (404).
pub fn get_release(url: &str) -> Result<Option<Value>> {
    match agent().get(url).header("Accept", "application/vnd.github+json").call() {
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
    let text = agent().get(sum["browser_download_url"].as_str().unwrap_or_default()).call()?.into_body().read_to_string()?;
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
/// `channel`: Some("") = read the folder's file.
pub fn check(root: &Path, data: &Path, channel: Option<&str>) -> Result<Check> {
    let channel: Option<String> = match channel {
        Some("") => read_channel(root),
        other => other.map(str::to_string),
    };
    if channel.as_deref() == Some("off") {
        return Ok(Check::new("off"));
    }
    let main = channel.as_deref() == Some("main");
    let rel = if main { get_release(&edge_url())? } else { get_release(&releases_url())? };
    let Some(rel) = rel else {
        let mut c = Check::new("up-to-date");
        c.reason = "no releases yet".into();
        return Ok(c);
    };
    let mut found = Check::new("notify");
    found.link = rel["html_url"].as_str().unwrap_or(RELEASES_PAGE).to_string();
    let body = rel["body"].as_str().unwrap_or_default();
    found.notes = short_notes(body, 160);
    if main {
        let commit = fancy_regex::Regex::new(r"(?mi)^commit:\s*([0-9a-f]{7,40})")
            .unwrap()
            .captures(body)
            .ok()
            .flatten()
            .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
            .context("the edge release doesn't say which commit it is")?;
        if BUILD_COMMIT == Some(commit.as_str()) {
            return Ok(Check::new("up-to-date"));
        }
        found.target = format!("edge@{commit}");
        found.label = format!("main {}", &commit[..7]);
    } else {
        let tag = rel["tag_name"].as_str().unwrap_or_default().to_string();
        if !tag.starts_with('v') || !version_lt(VERSION, &tag) {
            return Ok(Check::new("up-to-date"));
        }
        found.label = tag.trim_start_matches('v').to_string();
        found.target = tag;
    }
    if bad_versions(data, root).contains(&found.target) {
        let mut c = Check::new("up-to-date");
        c.reason = format!("{} didn't work here before; waiting for the next one", found.label);
        return Ok(c);
    }
    if channel.is_none() {
        found.reason = "this copy isn't set up for automatic updates (run install.ps1 once)".into();
    } else if BUILD_COMMIT.is_none() {
        found.reason = "this copy was built from source".into();
    } else if !root.join("yappr.exe").is_file() {
        found.reason = "this copy isn't in its install folder".into();
    } else {
        let (url, sha) = asset_of(&rel)?;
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
    let plan = json!({
        "root": root, "state_dir": st, "staged": staged, "files": files,
        "old": my_ids().last().cloned().unwrap_or_default(), "old_sha256": file_sha256(&root.join("yappr.exe"))?,
        "new": found.target, "label": found.label, "notes": found.notes,
        "wait_pid": std::process::id(), "mutex": yappr_win::system::instance_name(),
    });
    std::fs::write(st.join("plan.json"), serde_json::to_string_pretty(&plan)?)?;
    crate::platform::spawn_detached(&helper, &["--update-helper".into(), st.join("plan.json").to_string_lossy().into_owned()], &st, &[])?;
    Ok(())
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

pub struct Updater {
    host: Arc<dyn Host>,
    root: PathBuf,
    lock: Mutex<()>,
    pending: Mutex<Option<(Check, PathBuf)>>,
    manual: AtomicBool,
    notified: Mutex<std::collections::HashSet<String>>,
    wake: (std::sync::Mutex<bool>, std::sync::Condvar),
}

impl Updater {
    pub fn new(host: Arc<dyn Host>, root: PathBuf) -> Arc<Updater> {
        Arc::new(Updater {
            host,
            root,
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
        self.wait(first_check_s()); // a Check now in the first minutes isn't held up by this wait
        let mut last: Option<Instant> = None;
        loop {
            if self.host.auto_update() && last.is_none_or(|t| t.elapsed().as_secs_f64() >= check_every_s()) {
                last = Some(Instant::now());
                self.check_once(false);
            }
            if self.pending.lock().is_some() {
                self.try_install();
            }
            self.wait(idle_poll_s());
        }
    }

    fn check_once(&self, manual: bool) {
        // a background check already running is skipped, but a click waits for it and then checks and answers
        let guard = if manual { self.lock.try_lock_for(Duration::from_secs(300)) } else { self.lock.try_lock() };
        let Some(_guard) = guard else { return };
        let channel = if manual || self.host.auto_update() { Some("") } else { Some("off") };
        let found = match check(&self.root, &self.host.data(), channel) {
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
        if !manual && self.host.idle_for() < idle_for_s() {
            return;
        }
        if !manual && !self.host.auto_update() {
            *self.pending.lock() = None;
            return;
        }
        if !self.host.begin_update() {
            return; // got busy at the last moment; try again on the next poll
        }
        if let Err(e) = start_helper(&self.root, &self.host.data(), &found, &staged) {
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
