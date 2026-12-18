//! Call dispatch_helper before the single-instance guard. Once ready, call
//! mark_healthy(), then Updater::start(app, data). Wire both Check now actions
//! to check_now(). The application owns the lock excluding new activity.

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

mod worker;
pub trait App: Send + Sync + 'static {
    fn busy(&self) -> bool;
    fn window_open(&self) -> bool {
        false
    }
    fn log_update(&self, _msg: &str) {}
    fn idle_for(&self) -> Duration;
    fn auto_update(&self) -> bool;
    fn notify(&self, title: &str, text: &str);
    fn begin_update(&self) -> bool;
    fn reserve_update(&self, _manual: bool) -> bool {
        self.begin_update()
    }
    fn cancel_update(&self);
    fn finish_for_update(&self);
    fn mutex_name(&self) -> String {
        String::new()
    }
}

struct Interval(&'static str, u64);
impl Interval {
    fn duration(&self) -> Duration {
        seconds(self.0, self.1)
    }
}
const FIRST_CHECK: Interval = Interval("FIRST_CHECK", 120);
const CHECK_EVERY: Interval = Interval("EVERY", 14400);
const POLL: Interval = Interval("POLL", 20);
const IDLE: Interval = Interval("IDLE", 120);

#[test]
fn schedule_defaults_and_overrides() {
    let child = std::env::var_os("YAPPR_INTERVAL_CHILD").is_some();
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    for (interval, key, expected, ms) in [
        (FIRST_CHECK, "FIRST_CHECK", 120, 250),
        (CHECK_EVERY, "EVERY", 4 * 3600, 500),
        (POLL, "POLL", 20, 750),
        (IDLE, "IDLE", 120, 1000),
    ] {
        assert_eq!(interval.0, key);
        assert_eq!(interval.1, expected);
        if child {
            assert_eq!(interval.duration(), Duration::from_millis(ms));
        } else {
            cmd.env_remove(format!("YAPPR_UPDATE_{key}_S")).env(
                format!("MURMUR_UPDATE_{key}_S"),
                (ms as f64 / 1000.).to_string(),
            );
        }
    }
    if !child {
        assert!(cmd
            .args(["--exact", "update::schedule_defaults_and_overrides"])
            .env("YAPPR_INTERVAL_CHILD", "1")
            .status()
            .unwrap()
            .success());
    }
}
fn seconds(key: &str, default: u64) -> Duration {
    yappr_core::config::getenv(&format!("YAPPR_UPDATE_{key}_S"))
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
const SELF_CHECK: Duration = Duration::from_secs(300);
impl Worker {
    fn new(data: &Path, mutex: String) -> io::Result<Self> {
        let root = install_root()?;
        let mut h = DefaultHasher::new();
        root.to_string_lossy().to_lowercase().hash(&mut h);
        use sha1::{Digest, Sha1};
        let update = data.join("update");
        let old = update.join(format!("{:016x}", h.finish()));
        let digest = Sha1::digest(root.to_string_lossy().to_lowercase().as_bytes());
        let state = update.join(&hex::encode(digest)[..10]);
        if old.is_dir() && !state.exists() {
            fs::rename(&old, &state)?;
        } else if old.is_dir() {
            for name in ["bad-versions.json", "last-update.json", "helper.log"] {
                let src = old.join(name);
                let dest = state.join(name);
                if src.is_file() && !dest.exists() {
                    fs::rename(src, dest)?;
                } else if name == "bad-versions.json" && src.is_file() {
                    // A damaged list counts as empty, as everywhere else.
                    let list = |p: &Path| -> io::Result<Vec<String>> {
                        Ok(serde_json::from_slice(&fs::read(p)?).unwrap_or_default())
                    };
                    let mut versions = list(&dest)?;
                    for v in list(&src)? {
                        if !versions.contains(&v) {
                            versions.push(v);
                        }
                    }
                    worker::atomic(&dest, &serde_json::to_string(&versions)?)
                        .map_err(io::Error::other)?;
                    fs::remove_file(src)?;
                }
            }
        }
        fs::create_dir_all(&state)?;
        Ok(Self {
            root,
            plan: state.join(format!("plan-{}.json", process::id())),
            mutex,
        })
    }
    fn state(&self) -> &Path {
        self.plan.parent().unwrap()
    }
    fn handoff(&self) -> io::Result<()> {
        // Switching current.txt retains the previous version. Keep its
        // helper beside the matching app-local runtime, including on rollback.
        Command::new(env::current_exe()?)
            .arg("--update-helper")
            .arg(&self.plan)
            .env("YAPPR_UPDATE_MUTEX", &self.mutex)
            .env("YAPPR_UPDATE_ROOT", &self.root)
            .env_remove("YAPPR_UPDATE_NONCE")
            .env_remove("MURMUR_UPDATE_NONCE")
            .current_dir(self.state())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x208)
            .spawn()?;
        Ok(())
    }
    fn try_new(&self, dir: &Path) -> io::Result<()> {
        let exe = dir.join("yappr.exe");
        self.step("running self-check");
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
            if start.elapsed() >= SELF_CHECK {
                check.kill()?;
                check.wait()?;
                return Err(io::Error::other("Self-check timed out"));
            }
            thread::sleep(Duration::from_millis(100));
        }
        if self.running() {
            return Ok(());
        }
        let nonce = dir.file_name().unwrap().to_string_lossy();
        let marker = self.state().join(format!("healthy-{nonce}"));
        if marker.exists() {
            fs::remove_file(&marker)?;
        }
        self.step("starting candidate and waiting for health marker");
        let mut child = Command::new(exe)
            .current_dir(dir)
            .env("YAPPR_UPDATE_NONCE", nonce.as_ref())
            .env("YAPPR_UPDATE_STATE", self.state())
            .spawn()?;
        let start = Instant::now();
        let wait = if cfg!(test) {
            Duration::from_secs(45)
        } else {
            seconds("HEALTHY_WAIT", 120)
        };
        loop {
            if marker.exists() {
                let _ = fs::remove_file(marker);
                return Ok(());
            }
            if child.try_wait()?.is_some() {
                if self.running() {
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

pub fn dispatch_helper() -> Option<i32> {
    if env::args_os().nth(1)? != "--update-helper" {
        return None;
    }
    let Some(plan) = env::args_os().nth(2) else {
        return Some(1);
    };
    let w = Worker {
        root: yappr_core::config::getenv("YAPPR_UPDATE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_default(),
        plan: plan.into(),
        mutex: yappr_core::config::getenv("YAPPR_UPDATE_MUTEX").unwrap_or_default(),
    };
    Some(match w.apply() {
        Ok(()) => 0,
        Err(e) => {
            w.step(&format!("helper failed: {e}"));
            1
        }
    })
}

pub fn mark_healthy() -> io::Result<bool> {
    let Some(nonce) = yappr_core::config::getenv("YAPPR_UPDATE_NONCE") else {
        return Ok(false);
    };
    let state = yappr_core::config::getenv("YAPPR_UPDATE_STATE")
        .ok_or_else(|| io::Error::other("Missing update state"))?;
    env::remove_var("MURMUR_UPDATE_NONCE");
    env::remove_var("MURMUR_UPDATE_STATE");
    env::remove_var("YAPPR_UPDATE_NONCE");
    env::remove_var("YAPPR_UPDATE_STATE");
    if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("Invalid nonce"));
    }
    fs::write(PathBuf::from(state).join(format!("healthy-{nonce}")), b"ok")?;
    Ok(true)
}

fn should_notify(seen: &mut HashSet<String>, label: &str, manual: bool) -> bool {
    seen.insert(label.to_owned()) || manual
}
#[test]
fn fixes2_background() {
    let mut seen = HashSet::new();
    assert!(should_notify(&mut seen, "9", false));
    assert!(!should_notify(&mut seen, "9", false));
    assert!(should_notify(&mut seen, "9", true));
    assert!(should_notify(&mut seen, "10", false));
}
const MANUAL_WAIT: Duration = Duration::from_secs(300);
pub struct Updater(mpsc::Sender<Instant>);
impl Updater {
    pub fn check_now(&self) {
        let _ = self.0.send(Instant::now());
    }
    pub fn start(app: impl App, data: &Path) -> io::Result<Self> {
        let w = Worker::new(data, app.mutex_name())?;
        Self::schedule(app, w, FIRST_CHECK.duration(), Worker::check)
    }
    fn schedule(
        app: impl App,
        w: Worker,
        first: Duration,
        mut check: impl FnMut(&Worker) -> anyhow::Result<String> + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel::<Instant>();
        thread::Builder::new().name("updater".into()).spawn(move || {
            let mut next = Instant::now()+first;
            let poll = POLL.duration().max(Duration::from_millis(100));
            let mut seen = HashSet::new();
            let mut pending = None;
            let mut staged = false;
            loop {
                w.result(&app);
                let delay = if app.auto_update() { poll.min(next.saturating_duration_since(Instant::now())) } else {poll};
                let manual = match rx.recv_timeout(delay) {
                    Err(mpsc::RecvTimeoutError::Disconnected)=>break,
                    Err(mpsc::RecvTimeoutError::Timeout)=>false,
                    Ok(clicked) if clicked.elapsed()>=MANUAL_WAIT=>continue,
                    Ok(_)=>true,
                };
                if manual || (app.auto_update() && Instant::now()>=next) {
                    if !manual || Instant::now()>=next {next = Instant::now()+CHECK_EVERY.duration().max(poll);}
                    match check(&w) {
                        Ok(s) => {
                            let was_manual = pending.take()==Some(true);
                            staged = false;
                            let fields:Vec<_> = s.splitn(4,'|').collect();
                            match fields.as_slice() {
                                ["ready",label] => {
                                    pending=Some(manual||was_manual);
                                    if manual {app.notify(&format!("Yappr {label} is ready"),"It installs as soon as you're not dictating, reading aloud or taking notes.");}
                                }
                                ["notify",label,reason,link] if should_notify(&mut seen,label,manual) =>
                                    app.notify(&format!("Yappr {label} is out"),&format!("Not installed automatically: {reason}. Get it at {link}")),
                                ["off"] if manual =>app.notify("Updates are off","This copy of Yappr is set not to update (.yappr-update says off)."),
                                ["current",reason] => {app.log_update(reason);if manual {app.notify("Yappr is up to date",&format!("You have {}.",env!("YAPPR_VERSION")));}},
                                ["current"] if manual =>app.notify("Yappr is up to date",&format!("You have {}.",env!("YAPPR_VERSION"))),
                                _=>()
                            }
                        }
                        Err(e) if manual => {
                            app.log_update(&format!("update check failed: {}", yappr_core::llm::diagnostic(&e)));
                            app.notify("Couldn't check for updates","Check your internet connection and try again.")
                        }
                        _=>()
                    }
                }
                let Some(clicked) = pending else {continue};
                if !clicked && !app.auto_update() {pending=None;continue}
                if !ready(&app,clicked) {continue}
                if !staged {
                    if let Err(e) = w.stage() {
                        app.log_update(&format!("update preparation failed: {}", yappr_core::llm::diagnostic(&e)));
                        pending=None;
                        app.notify("Couldn't prepare update","Your version is unchanged.");
                        continue
                    }
                    staged=true;
                }
                if !ready(&app,clicked){continue}
                match handoff(&app,clicked,||w.handoff()){
                    Ok(true)=>break,
                    Ok(false)=>continue,
                    Err(_)=>{
                        pending=None;
                        app.notify("Couldn't start update","Your version is unchanged.");
                    }
                }
            }
        })?;
        Ok(Self(tx))
    }
}
pub(crate) fn idle_threshold() -> Duration {
    IDLE.duration()
}
fn handoff(
    app: &impl App,
    manual: bool,
    launch: impl FnOnce() -> io::Result<()>,
) -> io::Result<bool> {
    if !app.reserve_update(manual) {
        return Ok(false);
    }
    if let Err(error) = launch() {
        app.cancel_update();
        return Err(error);
    }
    app.finish_for_update();
    Ok(true)
}
fn ready(app: &impl App, manual: bool) -> bool {
    !app.busy()
        && (manual
            || (!app.window_open() && app.auto_update() && app.idle_for() >= idle_threshold()))
}

#[cfg(test)]
mod tests;
