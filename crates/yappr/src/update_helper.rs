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
    /// What `switch` has done so far: (file, whether an old one was moved into `backup`).
    touched: Vec<(String, bool)>,
    logf: Option<std::fs::File>,
    /// How long a started Yappr has to say it is running (tests shorten it).
    healthy_wait_s: f64,
}

impl Helper {
    fn new(p: Value) -> Helper {
        let s = |k: &str| PathBuf::from(p[k].as_str().unwrap_or_default());
        let (root, state, staged) = (s("root"), s("state_dir"), s("staged"));
        let _ = std::fs::create_dir_all(&state);
        let logf = std::fs::OpenOptions::new().create(true).append(true).open(state.join("helper.log")).ok();
        let files = p["files"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        Helper { backup: state.join("backup"), p, root, state, staged, files, touched: Vec::new(), logf, healthy_wait_s: healthy_wait_s() }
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

    /// A folder the old files can be moved into: backup/ in the state folder, or one inside the install folder when
    /// that can't be used (the install is on another drive, and a move can't cross drives).
    fn make_backup(&mut self) -> Result<(), Step> {
        let inside = self.root.join(".yappr-old");
        let probe = self.root.join(".yappr-move-test");
        let mut last = String::new();
        for dir in [self.backup.clone(), inside] {
            let _ = std::fs::remove_dir_all(&dir);
            let moved = std::fs::create_dir_all(&dir)
                .and_then(|_| std::fs::write(&probe, b"x"))
                .and_then(|_| std::fs::rename(&probe, dir.join("move-test")));
            let _ = std::fs::remove_file(&probe);
            match moved {
                Ok(()) => {
                    let _ = std::fs::remove_file(dir.join("move-test"));
                    self.backup = dir;
                    return Ok(());
                }
                Err(e) => last = e.to_string(),
            }
        }
        Err(Step(format!("couldn't prepare the update ({last})")))
    }

    /// Old files aside (into the backup folder), new ones in. Undone by `restore`.
    fn switch(&mut self) -> Result<(), Step> {
        self.touched.clear();
        self.make_backup()?;
        for name in self.files.clone() {
            let (cur, new) = (self.root.join(&name), self.staged.join(&name));
            let had_old = cur.exists();
            if had_old {
                // a running exe can't be overwritten but can be renamed; the app has exited anyway
                std::fs::rename(&cur, self.backup.join(&name)).map_err(|e| Step(format!("couldn't move {name} aside ({e})")))?;
            }
            self.touched.push((name.clone(), had_old)); // from here on, `restore` has something to undo
            copy_any(&new, &cur).map_err(|e| Step(format!("couldn't put the new {name} in place ({e})")))?;
        }
        Ok(())
    }

    /// Undo exactly what `switch` did. A file it never moved is left alone. False if any old file isn't back.
    fn restore(&mut self) -> bool {
        let mut ok = true;
        for (name, had_old) in std::mem::take(&mut self.touched).into_iter().rev() {
            let (cur, old) = (self.root.join(&name), self.backup.join(&name));
            // a program that was just ended can keep its exe locked for a moment
            let done = (0..50).any(|i| {
                if i > 0 {
                    std::thread::sleep(Duration::from_millis(100));
                }
                remove_any(&cur).is_ok() && (!had_old || std::fs::rename(&old, &cur).is_ok())
            });
            if !done {
                self.log(&format!("could not put the old {name} back"));
                ok = false;
            }
        }
        ok
    }

    /// Every old file went back (so none is still waiting in the backup folder).
    fn backup_is_empty(&self) -> bool {
        std::fs::read_dir(&self.backup).map(|mut d| d.next().is_none()).unwrap_or(true)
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
        let deadline = Instant::now() + Duration::from_secs_f64(self.healthy_wait_s);
        while Instant::now() < deadline {
            if marker.exists() {
                let _ = std::fs::remove_file(&marker);
                let _ = std::fs::remove_file(self.state.join(format!("running-{nonce}"))); // no bridge here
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
            if self.restore() {
                // a file was in use or the disk is full: nothing wrong with the new version
                return self.leave_alone(&old, &new, &label, &reason);
            }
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
        let back = self.restore() && self.backup_is_empty();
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

#[cfg(test)]
mod tests {
    //! The helper run for real on temp folders, with `examples/update_stub.rs` standing in for yappr.exe
    //! (its mode.txt says how the "app" behaves). Port of the helper tests in tests/test_updater.py.
    use super::*;
    use std::collections::BTreeMap;

    const FILES: [&str; 2] = ["yappr.exe", "mode.txt"];

    /// The stand-in app, built by `cargo test` as an example next to this test binary.
    fn stub_exe() -> PathBuf {
        let me = std::env::current_exe().unwrap();
        me.ancestors()
            .map(|d| d.join("examples").join("update_stub.exe"))
            .find(|p| p.is_file())
            .expect("examples/update_stub.exe (built by `cargo test`)")
    }

    struct World {
        tmp: PathBuf,
        root: PathBuf,
        state: PathBuf,
        staged: PathBuf,
    }

    impl Drop for World {
        fn drop(&mut self) {
            // a stub that was just ended can keep its exe locked for a moment
            for _ in 0..50 {
                if std::fs::remove_dir_all(&self.tmp).is_ok() || !self.tmp.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// An install of the old version ("good") and a staged new version that behaves as `new_mode`.
    fn world(name: &str, new_mode: &str) -> World {
        let tmp = std::env::temp_dir().join(format!("yappr-helper-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let root = tmp.join("install");
        let state = crate::updater::state_dir(&tmp.join("data"), &root);
        let staged = state.join("staged");
        for (dir, mode) in [(&root, "good"), (&staged, new_mode)] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::copy(stub_exe(), dir.join("yappr.exe")).unwrap();
            std::fs::write(dir.join("mode.txt"), format!("{mode}\n")).unwrap();
        }
        std::fs::write(root.join("stub-state.txt"), state.to_string_lossy().as_bytes()).unwrap();
        World { tmp, root, state, staged }
    }

    fn plan(w: &World, mutex: &str) -> Value {
        json!({
            "root": w.root, "state_dir": w.state, "staged": w.staged, "files": FILES,
            "old": "v0.1.0", "old_sha256": crate::updater::file_sha256(&w.root.join("yappr.exe")).unwrap(),
            "new": "v0.2.0", "label": "0.2.0", "notes": "n", "wait_pid": 0, "mutex": mutex,
        })
    }

    /// Run the helper; (exit code, last-update.json, the modes that ran as the app).
    fn run(plan: Value, healthy_wait_s: f64) -> (i32, Value, Vec<String>) {
        let state = PathBuf::from(plan["state_dir"].as_str().unwrap());
        let mut h = Helper::new(plan);
        h.healthy_wait_s = healthy_wait_s;
        let rc = h.run_update();
        drop(h);
        let result = serde_json::from_str(&std::fs::read_to_string(state.join("last-update.json")).unwrap()).unwrap();
        let ran = std::fs::read_to_string(state.join("ran.txt")).unwrap_or_default().split_whitespace().map(String::from).collect();
        (rc, result, ran)
    }

    fn mode(w: &World) -> String {
        std::fs::read_to_string(w.root.join("mode.txt")).unwrap().trim().to_string()
    }

    fn bad_versions(w: &World) -> Option<Vec<String>> {
        Some(serde_json::from_str(&std::fs::read_to_string(w.state.join("bad-versions.json")).ok()?).unwrap())
    }

    fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(dir).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect()
    }

    fn unique_mutex() -> String {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        format!(r"Local\yappr-update-test-{}-{nanos}", std::process::id())
    }

    fn kill(pid: u32) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
            }
        }
    }

    #[test]
    fn helper_waits_for_yappr_to_close_but_not_for_ever() {
        use std::os::windows::process::CommandExt;
        let mut p = std::process::Command::new("ping").args(["-n", "3", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(0x0800_0000).spawn().unwrap();
        assert!(!crate::platform::wait_process(p.id(), 100)); // still there: the helper gives up with "Yappr didn't close"
        assert!(crate::platform::wait_process(p.id(), 30_000)); // it closes after 2 s
        let _ = p.wait();
    }

    #[test]
    fn helper_installs_and_starts_the_new_version() {
        let w = world("installs", "new");
        let (rc, result, ran) = run(plan(&w, &unique_mutex()), 30.0);
        assert_eq!(rc, 0, "{result}");
        assert_eq!(result["ok"], true);
        assert_eq!(result["new"], "v0.2.0");
        assert_eq!(ran, ["new"]); // the new version was started, once
        assert_eq!(mode(&w), "new");
        assert_eq!(std::fs::read_to_string(w.state.join("backup").join("mode.txt")).unwrap().trim(), "good"); // the old kept aside
        assert!(!w.staged.exists());
        assert_eq!(bad_versions(&w), None);
    }

    fn assert_rolled_back(w: &World, rc: i32, result: &Value, ran: &[String], why: &str) {
        assert_eq!(rc, 2, "{result}");
        assert_eq!(result["ok"], false);
        assert_eq!(result["rolled_back"], true);
        assert!(result["reason"].as_str().unwrap().contains(why), "{result}");
        assert_eq!(mode(&w), "good"); // the old files are back
        assert_eq!(ran, ["good"]); // and the old version is running again
        assert_eq!(bad_versions(w), Some(vec!["v0.2.0".to_string()])); // not tried again
    }

    #[test]
    fn helper_goes_back_when_the_new_version_fails_its_self_check() {
        let w = world("badcheck", "badcheck");
        let (rc, result, ran) = run(plan(&w, &unique_mutex()), 30.0);
        assert_rolled_back(&w, rc, &result, &ran, "self-check");
    }

    #[test]
    fn helper_goes_back_when_the_new_version_closes_right_after_starting() {
        let w = world("crash", "crash");
        let (rc, result, ran) = run(plan(&w, &unique_mutex()), 30.0);
        assert_rolled_back(&w, rc, &result, &ran, "closed right after starting");
    }

    #[test]
    fn helper_ends_a_new_version_that_hangs_and_goes_back() {
        let w = world("hang", "hang");
        let (rc, result, ran) = run(plan(&w, &unique_mutex()), 4.0);
        let pid: u32 = std::fs::read_to_string(w.state.join("hang.pid")).unwrap().trim().parse().unwrap();
        let ended = crate::platform::wait_process(pid, 2000);
        if !ended {
            kill(pid);
        }
        assert_rolled_back(&w, rc, &result, &ran, "didn't finish starting");
        assert!(ended, "the hung process was ended, so it can't hold Yappr's single-instance mutex");
    }

    #[test]
    fn helper_never_touches_an_install_whose_exe_changed_after_the_check() {
        let w = world("changed", "new");
        let p = plan(&w, &unique_mutex());
        // the folder was updated another way while this update waited for Yappr to be idle
        let mut exe = std::fs::read(w.root.join("yappr.exe")).unwrap();
        exe.extend_from_slice(b"another build");
        std::fs::write(w.root.join("yappr.exe"), &exe).unwrap();
        let before = snapshot(&w.root);
        let (rc, result, ran) = run(p, 30.0);
        assert_eq!(rc, 1, "{result}");
        assert_eq!(result["skipped"], true);
        assert!(result["reason"].as_str().unwrap().contains("folder changed"), "{result}");
        assert_eq!(snapshot(&w.root), before); // untouched
        assert_eq!(ran, ["good"]); // what was there is started again
        assert_eq!(bad_versions(&w), None); // a good release: tried again later
    }

    /// Hold a file open so it can be read but not moved or deleted, like a virus scanner or an editor can.
    fn lock(p: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().read(true).share_mode(1).open(p).unwrap()
    }

    #[test]
    fn helper_keeps_every_file_when_the_first_one_cannot_be_moved() {
        let w = world("lockedfirst", "new");
        let mut p = plan(&w, &unique_mutex());
        p["files"] = json!(["mode.txt", "yappr.exe"]); // mode.txt is held open; yappr.exe comes after it
        let held = lock(&w.root.join("mode.txt"));
        let before = snapshot(&w.root);
        let (rc, result, ran) = run(p, 30.0);
        drop(held);
        assert_eq!(snapshot(&w.root), before, "{result}"); // yappr.exe above all is still there
        assert_eq!(rc, 1, "{result}");
        assert_eq!(result["skipped"], true);
        assert_eq!(ran, ["good"]);
        assert_eq!(bad_versions(&w), None); // nothing wrong with the new version: tried again later
    }

    #[test]
    fn helper_puts_moved_files_back_when_a_later_one_cannot_be_moved() {
        let w = world("lockedlater", "new");
        std::fs::write(w.staged.join("yappr.exe"), b"new build").unwrap();
        let p = plan(&w, &unique_mutex()); // yappr.exe, then mode.txt
        let held = lock(&w.root.join("mode.txt"));
        let before = snapshot(&w.root);
        let (rc, result, ran) = run(p, 30.0);
        drop(held);
        assert_eq!(snapshot(&w.root), before, "{result}");
        assert_eq!(rc, 1, "{result}");
        assert_eq!(result["skipped"], true);
        assert_eq!(ran, ["good"]);
        assert_eq!(bad_versions(&w), None);
    }

    #[test]
    fn helper_updates_when_old_files_cannot_be_moved_to_the_data_folder() {
        // as when the install is on another drive than %LOCALAPPDATA%: a move there always fails
        let w = world("otherdrive", "new");
        std::fs::create_dir_all(&w.state).unwrap();
        std::fs::write(w.state.join("backup"), b"in the way").unwrap();
        let held = lock(&w.state.join("backup"));
        let (rc, result, ran) = run(plan(&w, &unique_mutex()), 30.0);
        drop(held);
        assert_eq!(rc, 0, "{result}");
        assert_eq!(result["ok"], true);
        assert_eq!(ran, ["new"]);
        assert_eq!(mode(&w), "new");
        assert!(w.root.join("yappr.exe").is_file());
    }

    #[test]
    fn helper_leaves_a_yappr_started_meanwhile_running() {
        use windows::core::HSTRING;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::CreateMutexW;
        let w = world("meanwhile", "new");
        let name = unique_mutex();
        // stands in for a Yappr started from the Start Menu while the old one was closing
        let h = unsafe { CreateMutexW(None, false, &HSTRING::from(name.as_str())) }.unwrap();
        let before = snapshot(&w.root);
        let (rc, result, ran) = run(plan(&w, &name), 30.0);
        unsafe {
            let _ = CloseHandle(h);
        }
        assert_eq!(rc, 1, "{result}");
        assert_eq!(result["skipped"], true);
        assert_eq!(snapshot(&w.root), before); // untouched
        assert!(ran.is_empty(), "no second copy started: {ran:?}");
        assert_eq!(bad_versions(&w), None); // no rollback either
    }

    #[test]
    fn helper_keeps_a_yappr_started_during_the_install() {
        let name = unique_mutex();
        // nobody holds the mutex when the helper starts; the new version's self-check starts a "Yappr" that does
        let w = world("during", &format!("starts-yappr:{name}"));
        let (rc, result, ran) = run(plan(&w, &name), 30.0);
        if let Ok(pid) = std::fs::read_to_string(w.state.join("held.pid")) {
            kill(pid.trim().parse().unwrap());
        }
        assert_eq!(rc, 0, "{result}");
        assert_eq!(result["ok"], true);
        assert!(mode(&w).starts_with("starts-yappr")); // the new version stays installed
        assert!(ran.is_empty(), "no second copy started: {ran:?}");
        assert_eq!(bad_versions(&w), None);
    }
}
