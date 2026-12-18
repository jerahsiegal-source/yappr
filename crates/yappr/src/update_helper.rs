//! Installs a Yappr update after the app has quit, and goes back to the old version if the new one fails
//! (port of update_helper.py).
//!
//!     helper.exe --update-helper <plan.json>
//!
//! The running app copies its own exe outside the install folder and runs the copy (see updater.rs), so the code
//! doing the switch and any undo is the version that was already known to work, not the new one being tried.
//!
//! Steps: wait for the app to exit; check the folder is as planned; move the old files aside and the new ones in;
//! run `yappr.exe --selfcheck`; start Yappr and wait for it to say it is running. If any step fails, put the old
//! files back, start that, and remember the new version as bad so it isn't tried again. The outcome goes to
//! last-update.json, which the app shows as a tray message on its next start.

use anyhow::Result;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A step failed; the message says which, in words for the log and the tray message.
#[derive(Debug)]
struct Step(String);

fn healthy_wait_s() -> f64 {
    std::env::var("YAPPR_UPDATE_HEALTHY_WAIT_S").ok().and_then(|v| v.parse().ok()).unwrap_or(120.0)
}

struct Helper {
    p: Value,
    root: PathBuf,
    state: PathBuf,
    staged: PathBuf,
    backup: PathBuf,
    files: Vec<String>,
    logf: Option<std::fs::File>,
}

impl Helper {
    fn new(p: Value) -> Helper {
        let s = |k: &str| PathBuf::from(p[k].as_str().unwrap_or_default());
        let (root, state, staged) = (s("root"), s("state_dir"), s("staged"));
        let _ = std::fs::create_dir_all(&state);
        let logf = std::fs::OpenOptions::new().create(true).append(true).open(state.join("helper.log")).ok();
        let files = p["files"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        Helper { backup: state.join("backup"), p, root, state, staged, files, logf }
    }

    fn s(&self, k: &str) -> String {
        self.p[k].as_str().unwrap_or_default().to_string()
    }

    fn log(&mut self, msg: &str) {
        if let Some(f) = self.logf.as_mut() {
            let _ = writeln!(f, "{} {msg}", chrono::Local::now().format("%Y-%m-%dT%H:%M:%S"));
        }
    }

    fn exe(&self) -> PathBuf {
        self.root.join("yappr.exe")
    }

    fn wait_for_app_exit(&self) -> Result<(), Step> {
        let pid = self.p["wait_pid"].as_u64().unwrap_or(0) as u32;
        if pid == 0 || crate::platform::wait_process(pid, 180_000) {
            Ok(())
        } else {
            Err(Step("Yappr didn't close".into()))
        }
    }

    fn already_running(&mut self) -> bool {
        let m = self.s("mutex");
        if !m.is_empty() && crate::platform::mutex_exists(&m) {
            self.log("Yappr was started by someone else meanwhile; leaving it running");
            return true;
        }
        false
    }

    /// Old files aside (into backup/), new ones in. Undone by `restore`.
    fn switch(&mut self) -> Result<(), Step> {
        let _ = std::fs::remove_dir_all(&self.backup);
        std::fs::create_dir_all(&self.backup).map_err(|e| Step(format!("couldn't prepare the update ({e})")))?;
        for name in self.files.clone() {
            let (cur, new) = (self.root.join(&name), self.staged.join(&name));
            if cur.exists() {
                // a running exe can't be overwritten but can be renamed; the app has exited anyway
                std::fs::rename(&cur, self.backup.join(&name)).map_err(|e| Step(format!("couldn't move {name} aside ({e})")))?;
            }
            copy_any(&new, &cur).map_err(|e| Step(format!("couldn't put the new {name} in place ({e})")))?;
        }
        Ok(())
    }

    fn restore(&mut self) -> bool {
        let mut ok = true;
        for name in self.files.clone() {
            let (cur, old) = (self.root.join(&name), self.backup.join(&name));
            let _ = remove_any(&cur);
            if old.exists() && std::fs::rename(&old, &cur).is_err() {
                ok = false;
            }
        }
        ok
    }

    fn selfcheck(&self) -> Result<(), Step> {
        let mut child = Command::new(self.exe())
            .arg("--selfcheck")
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags_no_window()
            .spawn()
            .map_err(|e| Step(format!("The new version's self-check could not run ({e})")))?;
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            match child.try_wait() {
                Ok(Some(st)) if st.success() => return Ok(()),
                Ok(Some(_)) => return Err(Step("The new version's self-check failed".into())),
                Ok(None) if Instant::now() > deadline => {
                    let _ = child.kill();
                    return Err(Step("The new version's self-check took too long".into()));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(e) => return Err(Step(format!("The new version's self-check failed ({e})"))),
            }
        }
    }

    fn launch_and_wait(&mut self) -> Result<(), Step> {
        if self.already_running() {
            return Ok(());
        }
        let nonce: String = (0..16).map(|_| format!("{:02x}", rand::random::<u8>())).collect();
        let marker = self.state.join(format!("healthy-{nonce}"));
        let mut child = Command::new(self.exe())
            .current_dir(&self.root)
            .env("YAPPR_UPDATE_NONCE", &nonce)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags_detached()
            .spawn()
            .map_err(|e| Step(format!("Yappr could not start ({e})")))?;
        let deadline = Instant::now() + Duration::from_secs_f64(healthy_wait_s());
        while Instant::now() < deadline {
            if marker.exists() {
                let _ = std::fs::remove_file(&marker);
                return Ok(());
            }
            if let Ok(Some(_)) = child.try_wait() {
                if self.already_running() {
                    return Ok(()); // it stepped aside for a Yappr started meanwhile
                }
                return Err(Step("Yappr closed right after starting".into()));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let _ = child.kill();
        let _ = child.wait();
        Err(Step("Yappr didn't finish starting".into()))
    }

    fn write_result(&self, mut result: Value) {
        result["at"] = json!(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
        let tmp = self.state.join("last-update.tmp");
        if std::fs::write(&tmp, serde_json::to_string_pretty(&result).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, self.state.join("last-update.json"));
        }
    }

    fn remember_bad(&self, id: &str) {
        let f = self.state.join("bad-versions.json");
        let mut bad: Vec<String> = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        if !bad.iter().any(|b| b == id) {
            bad.push(id.to_string());
        }
        let _ = std::fs::write(&f, serde_json::to_string(&bad).unwrap_or_default());
    }

    fn run_update(&mut self) -> i32 {
        let (old, new, label) = (self.s("old"), self.s("new"), self.s("label"));
        self.log(&format!("update {old} -> {new} ({label})"));
        if let Err(Step(e)) = self.wait_for_app_exit() {
            self.log(&format!("stopped: {e}")); // the old app is still running; nothing was changed
            return 1;
        }
        if self.already_running() {
            return self.leave_alone(&old, &new, &label, "Yappr was started again before the update");
        }
        let same = crate::updater::file_sha256(&self.exe()).map(|h| h == self.s("old_sha256")).unwrap_or(false);
        if !same {
            return self.leave_alone(&old, &new, &label, "the folder changed since the update was planned");
        }
        if self.files.is_empty() || !self.staged.join("yappr.exe").is_file() {
            return self.leave_alone(&old, &new, &label, "the downloaded update is missing");
        }
        if let Err(Step(reason)) = self.switch() {
            self.log(&format!("switch failed: {reason}"));
            return self.roll_back(&old, &new, &label, &reason);
        }
        let r = self.selfcheck().and_then(|_| self.launch_and_wait());
        if let Err(Step(reason)) = r {
            self.log(&format!("update failed: {reason}; going back to {old}"));
            return self.roll_back(&old, &new, &label, &reason);
        }
        self.write_result(json!({"ok": true, "old": old, "new": new, "label": label, "notes": self.s("notes")}));
        let _ = std::fs::remove_dir_all(&self.staged);
        self.log("update done");
        0
    }

    /// Not installed, and nothing in the folder was changed. Not a bad version: try again next time.
    fn leave_alone(&mut self, old: &str, new: &str, label: &str, reason: &str) -> i32 {
        self.log(&format!("not updating: {reason}; folder left as it is"));
        self.write_result(json!({"ok": false, "old": old, "new": new, "label": label, "reason": reason, "skipped": true}));
        if let Err(Step(e)) = self.launch_and_wait() {
            self.log(&format!("Yappr did not start again: {e}"));
        }
        1
    }

    /// The new version itself failed (self-check or start): go back to the old files.
    fn roll_back(&mut self, old: &str, new: &str, label: &str, reason: &str) -> i32 {
        self.remember_bad(new);
        let back = self.restore();
        if !back {
            self.log("could not put every old file back");
        }
        self.write_result(json!({"ok": false, "old": old, "new": new, "label": label, "reason": reason, "rolled_back": back}));
        match self.launch_and_wait() {
            Ok(()) => self.log("old version running again"),
            Err(Step(e)) => self.log(&format!("old version did not start: {e}")),
        }
        2
    }
}

fn copy_any(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy_any(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

fn remove_any(p: &Path) -> std::io::Result<()> {
    if p.is_dir() {
        std::fs::remove_dir_all(p)
    } else if p.exists() {
        std::fs::remove_file(p)
    } else {
        Ok(())
    }
}

trait NoWindow {
    fn creation_flags_no_window(&mut self) -> &mut Self;
    fn creation_flags_detached(&mut self) -> &mut Self;
}

impl NoWindow for Command {
    fn creation_flags_no_window(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(CREATE_NO_WINDOW)
    }
    fn creation_flags_detached(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(crate::platform::DETACHED)
    }
}

pub fn main(plan_path: &str) -> i32 {
    let plan: Value = match std::fs::read_to_string(plan_path).ok().and_then(|s| serde_json::from_str(&s).ok()) {
        Some(p) => p,
        None => return 3,
    };
    Helper::new(plan).run_update()
}
