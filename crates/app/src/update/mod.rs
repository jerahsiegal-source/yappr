//! Call dispatch_helper before the single-instance guard. Once ready, call
//! mark_healthy(), then Updater::start(app, data). Wire both Check now actions
//! to check_now(). The application owns the lock excluding new activity.
#![allow(dead_code)] // The standalone workspace skeleton has no tray yet.
use std::{
    collections::HashSet,
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub trait App: Send + Sync + 'static {
    fn busy(&self) -> bool;
    fn idle_for(&self) -> Duration;
    fn auto_update(&self) -> bool;
    fn notify(&self, title: &str, text: &str);
    fn begin_update(&self) -> bool;
    fn cancel_update(&self);
    fn finish_for_update(&self);
    fn mutex_name(&self) -> String {
        String::new()
    }
}

fn seconds(key: &str, default: u64) -> Duration {
    env::var(format!("YAPPR_UPDATE_{key}_S"))
        .ok()
        .and_then(|s| s.parse().ok())
        .and_then(|s| Duration::try_from_secs_f64(s).ok())
        .filter(|d| d.as_secs() <= 31536000)
        .unwrap_or(Duration::from_secs(default))
}
fn install_root() -> io::Result<PathBuf> {
    let mut dir = env::current_exe()?;
    dir.pop();
    if dir
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == "versions")
    {
        dir.pop();
        dir.pop();
    }
    Ok(dir)
}
pub fn launcher() -> io::Result<PathBuf> {
    Ok(install_root()?.join("yappr.exe"))
}

struct Worker {
    root: PathBuf,
    plan: PathBuf,
    mutex: String,
}
impl Worker {
    fn new(data: &Path, mutex: String) -> io::Result<Self> {
        let root = install_root()?;
        let mut h = DefaultHasher::new();
        root.to_string_lossy().to_lowercase().hash(&mut h);
        let state = data.join("update").join(format!("{:016x}", h.finish()));
        fs::create_dir_all(&state)?;
        let scripts = state.join(script_version());
        fs::create_dir_all(&scripts)?;
        fs::write(
            scripts.join("install.ps1"),
            include_bytes!("../../../../install.ps1"),
        )?;
        fs::write(scripts.join("worker.ps1"), include_bytes!("worker.ps1"))?;
        Ok(Self {
            root,
            plan: state.join(format!("plan-{}.json", process::id())),
            mutex,
        })
    }
    fn state(&self) -> &Path {
        self.plan.parent().unwrap()
    }
    fn run(&self, action: &str, reason: &str) -> io::Result<String> {
        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(self.scripts().join("worker.ps1"))
            .arg(action)
            .arg(&self.plan)
            .env("YAPPR_UPDATE_ROOT", &self.root)
            .env("YAPPR_PARENT_PID", process::id().to_string())
            .env("YAPPR_CURRENT_VERSION", env!("CARGO_PKG_VERSION"))
            .env("YAPPR_UPDATE_MUTEX", &self.mutex)
            .env("YAPPR_UPDATE_ERROR", reason)
            .env("GIT_TERMINAL_PROMPT", "0")
            .creation_flags(0x08000000)
            .output()?;
        if !output.status.success() {
            let _ = fs::write(self.state().join("helper.log"), &output.stderr);
            return Err(io::Error::other(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
    fn scripts(&self) -> PathBuf {
        self.state().join(script_version())
    }
    fn handoff(&self) -> io::Result<()> {
        let copy = self.state().join("helper.exe");
        fs::copy(env::current_exe()?, &copy)?;
        Command::new(copy)
            .arg("--update-helper")
            .arg(&self.plan)
            .env("YAPPR_UPDATE_MUTEX", &self.mutex)
            .env("YAPPR_UPDATE_ROOT", &self.root)
            .env_remove("YAPPR_UPDATE_NONCE")
            .current_dir(self.state())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x208)
            .spawn()?;
        Ok(())
    }
    fn result(&self, app: &impl App) {
        if self.state().join("last-update.json").exists() {
            if let Ok(s) = self.run("result", "") {
                if let Some((title, text)) = s.split_once('|') {
                    app.notify(title, text);
                }
            }
        }
    }
    fn apply(&self) -> io::Result<()> {
        let id = self.run("switch", "")?;
        match id.as_str() {
            "running" => return Ok(()),
            "skip" => (),
            _ => {
                let version = self.root.join("versions").join(id);
                if let Err(e) = self.try_new(&version) {
                    self.run("rollback", &e.to_string())?;
                } else {
                    self.run("success", "")?;
                    return Ok(());
                }
            }
        }
        if self.run("running", "")? != "running" {
            Command::new(self.root.join("yappr.exe"))
                .current_dir(&self.root)
                .spawn()?;
        }
        Ok(())
    }
    fn try_new(&self, dir: &Path) -> io::Result<()> {
        let exe = dir.join("yappr.exe");
        let mut check = Command::new(&exe)
            .current_dir(dir)
            .arg("--selfcheck")
            .creation_flags(0x08000000)
            .spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = check.try_wait()? {
                if status.success() {
                    break;
                }
                return Err(io::Error::other("Self-check failed"));
            }
            if start.elapsed() >= Duration::from_secs(120) {
                check.kill()?;
                check.wait()?;
                return Err(io::Error::other("Self-check timed out"));
            }
            thread::sleep(Duration::from_millis(100));
        }
        if self.run("running", "")? == "running" {
            return Ok(());
        }
        let nonce = dir.file_name().unwrap().to_string_lossy();
        let marker = self.state().join(format!("healthy-{nonce}"));
        if marker.exists() {
            fs::remove_file(&marker)?;
        }
        let mut child = Command::new(exe)
            .current_dir(dir)
            .env("YAPPR_UPDATE_NONCE", nonce.as_ref())
            .env("YAPPR_UPDATE_STATE", self.state())
            .spawn()?;
        let start = Instant::now();
        let wait = seconds("HEALTHY_WAIT", 120);
        loop {
            if marker.exists() {
                let _ = fs::remove_file(marker);
                return Ok(());
            }
            if child.try_wait()?.is_some() {
                if self.run("running", "")? == "running" {
                    return Ok(());
                }
                return Err(io::Error::other("Yappr closed right after starting"));
            }
            if start.elapsed() >= wait {
                child.kill()?;
                child.wait()?;
                return Err(io::Error::other("Yappr didn't finish starting"));
            }
            thread::sleep(Duration::from_millis(200));
        }
    }
}

// A trial version can start before the old helper has finished. Never overwrite
// the rollback scripts of a helper built with different installer code.
fn script_version() -> String {
    let mut hash = DefaultHasher::new();
    include_bytes!("worker.ps1").hash(&mut hash);
    include_bytes!("../../../../install.ps1").hash(&mut hash);
    format!("{:016x}", hash.finish())
}

pub fn dispatch_helper() -> Option<i32> {
    if env::args_os().nth(1)? != "--update-helper" {
        return None;
    }
    let Some(plan) = env::args_os().nth(2) else {
        return Some(1);
    };
    let w = Worker {
        root: env::var_os("YAPPR_UPDATE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_default(),
        plan: plan.into(),
        mutex: env::var("YAPPR_UPDATE_MUTEX").unwrap_or_default(),
    };
    Some(match w.apply() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    })
}

pub fn mark_healthy() -> io::Result<bool> {
    let Ok(nonce) = env::var("YAPPR_UPDATE_NONCE") else {
        return Ok(false);
    };
    let state = env::var_os("YAPPR_UPDATE_STATE")
        .ok_or_else(|| io::Error::other("Missing update state"))?;
    env::remove_var("YAPPR_UPDATE_NONCE");
    env::remove_var("YAPPR_UPDATE_STATE");
    if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("Invalid nonce"));
    }
    fs::write(PathBuf::from(state).join(format!("healthy-{nonce}")), b"ok")?;
    Ok(true)
}

pub struct Updater(mpsc::Sender<()>);
impl Updater {
    pub fn check_now(&self) {
        let _ = self.0.send(());
    }
    pub fn start(app: impl App, data: &Path) -> io::Result<Self> {
        let w = Worker::new(data, app.mutex_name())?;
        let (tx, rx) = mpsc::channel();
        thread::Builder::new().name("updater".into()).spawn(move || {
            let mut next = Instant::now()+seconds("FIRST_CHECK",120);
            let poll = seconds("POLL",20).max(Duration::from_millis(100));
            let mut seen = HashSet::new();
            let mut pending = None;
            let mut staged = false;
            loop {
                w.result(&app);
                let delay = if app.auto_update() { poll.min(next.saturating_duration_since(Instant::now())) } else {poll};
                let manual = match rx.recv_timeout(delay) {
                    Err(mpsc::RecvTimeoutError::Disconnected)=>break,
                    Err(mpsc::RecvTimeoutError::Timeout)=>false,
                    Ok(())=>true,
                };
                if manual || (app.auto_update() && Instant::now()>=next) {
                    if !manual {next = Instant::now()+seconds("EVERY",14400).max(poll);}
                    match w.run("check","") {
                        Ok(s) => {
                            let was_manual = pending.take()==Some(true);
                            staged = false;
                            let fields:Vec<_> = s.splitn(4,'|').collect();
                            match fields.as_slice() {
                                ["ready",label] => {
                                    pending=Some(manual||was_manual);
                                    if manual {app.notify(&format!("Yappr {label} is ready"),"It installs when you're free.");}
                                }
                                ["notify",label,reason,link] if seen.insert(label.to_string()) || manual =>
                                    app.notify(&format!("Yappr {label} is out"),&format!("Not installed automatically: {reason}. Get it at {link}")),
                                ["off"] if manual =>app.notify("Updates are off","This copy is set not to update."),
                                ["current"] if manual =>app.notify("Yappr is up to date",env!("CARGO_PKG_VERSION")),
                                _=>()
                            }
                        }
                        Err(_) if manual => app.notify("Couldn't check for updates","Check your connection and try again."),
                        _=>()
                    }
                }
                let Some(clicked) = pending else {continue};
                if !clicked && !app.auto_update() {pending=None;continue}
                if !ready(&app,clicked) {continue}
                if !staged {
                    if w.run("stage","").is_err() {
                        pending=None;
                        app.notify("Couldn't prepare update","Your version is unchanged.");
                        continue
                    }
                    staged=true;
                }
                if !ready(&app,clicked) || !app.begin_update() {continue}
                if w.handoff().is_err() {
                    app.cancel_update();
                    pending=None;
                    app.notify("Couldn't start update","Your version is unchanged.");
                } else {
                    app.finish_for_update();
                    break
                }
            }
        })?;
        Ok(Self(tx))
    }
}
fn ready(app: &impl App, manual: bool) -> bool {
    !app.busy() && (manual || (app.auto_update() && app.idle_for() >= seconds("IDLE", 120)))
}

#[cfg(test)]
mod tests;
