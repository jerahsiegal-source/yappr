struct State {
    busy: bool,
    auto: bool,
    idle: u64,
}
impl App for State {
    fn busy(&self) -> bool {
        self.busy
    }
    fn idle_for(&self) -> Duration {
        Duration::from_secs(self.idle)
    }
    fn auto_update(&self) -> bool {
        self.auto
    }
    fn notify(&self, _: &str, _: &str) {}
    fn begin_update(&self) -> bool {
        !self.busy
    }
    fn cancel_update(&self) {}
    fn finish_for_update(&self) {}
}
#[test]
fn busy_always_defers() {
    let s = State {
        busy: true,
        auto: true,
        idle: 999,
    };
    assert!(!ready(&s, true));
    assert!(!ready(&s, false));
}
#[test]
fn manual_ignores_idle_and_preference() {
    let mut s = State {
        busy: false,
        auto: false,
        idle: 999,
    };
    assert!(!ready(&s, false));
    assert!(ready(&s, true));
    s.auto = true;
    assert!(ready(&s, false));
    s.idle = 0;
    assert!(!ready(&s, false));
    assert!(ready(&s, true));
}
use super::*;
use serde_json::{json, Value};
use tempfile::TempDir;
const ID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
fn git(path: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(path)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout).unwrap().trim().to_owned()
}
fn commit(path: &Path, name: &str) -> String {
    fs::write(path.join(name), name).unwrap();
    git(path, &["add", name]);
    git(path, &["commit", "-qm", name]);
    git(path, &["rev-parse", "HEAD"])
}
struct World {
    _tmp: TempDir,
    w: Worker,
    up: PathBuf,
    mine: PathBuf,
    old: String,
    new: String,
}
fn local(root: &Path) -> Worker {
    fs::write(root.join("current.txt"), "previous").unwrap();
    fs::write(root.join(".yappr-update"), "main").unwrap();
    Worker {
        root: root.into(),
        plan: root.join("plan.json"),
        mutex: String::new(),
    }
}
impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let w = local(root);
        let up = root.join("up");
        let mine = root.join("mine");
        fs::create_dir(&up).unwrap();
        git(&up, &["init", "-qb", "main"]);
        let old = commit(&up, "tracked");
        git(root, &["clone", "-q", "up", "mine"]);
        fs::write(root.join("source.txt"), mine.to_str().unwrap()).unwrap();
        let new = commit(&up, "Read-aloud starts faster");
        Self {
            _tmp: tmp,
            w,
            up,
            mine,
            old,
            new,
        }
    }
    fn find(&self) -> String {
        self.w
            .find("main", Value::Null, self.up.to_str().unwrap())
            .unwrap()
    }
    fn head(&self) -> String {
        git(&self.mine, &["rev-parse", "HEAD"])
    }
    fn plan(&self) -> Value {
        assert!(self.find().starts_with("ready"));
        let mut p = self.w.plan().unwrap();
        assert_eq!(p["head"], self.old);
        p["wait_pid"] = json!(0);
        p["new"] = json!(ID);
        fs::write(&self.w.plan, p.to_string()).unwrap();
        p
    }
    fn release(&self) -> String {
        fs::write(self.w.root.join(".yappr-update"), "releases").unwrap();
        self.w
            .find(
                "releases",
                json!({"tag_name":"v9.0.0","body":"- Faster cleanup\n- New voice"}),
                self.up.to_str().unwrap(),
            )
            .unwrap()
    }
    fn skipped(&self, why: &str) {
        fixture(&self.w, "good");
        self.w.apply().unwrap();
        let r = result(&self.w);
        assert_eq!(r["skipped"], true);
        assert!(r["reason"].as_str().unwrap().contains(why));
        assert!(!self.w.state().join("bad-versions.json").exists());
        ran(&self.w, "old");
    }
}
#[test]
fn main_changes() {
    let a = World::new();
    assert_eq!(a.find(), format!("ready|main {}", &a.new[..7]));
    let p = a.plan();
    assert_eq!(p["target"], a.new);
    assert_eq!(p["branch"], "main");
    assert_eq!(p["notes"], "Read-aloud starts faster");
    assert_eq!(a.head(), a.old);
    a.w.switch(&p).unwrap();
    assert_eq!(a.find(), "current");
}
#[test]
fn releases_only() {
    let a = World::new();
    assert_eq!(a.w.find("releases", Value::Null, "").unwrap(), "current");
    git(&a.up, &["tag", "v9.0.0"]);
    assert_eq!(a.release(), "ready|9.0.0");
    let p = a.w.plan().unwrap();
    assert_eq!(p["commit"], a.new);
    assert_eq!(p["notes"], "Faster cleanup; New voice");
}
#[test]
fn ahead() {
    let a = World::new();
    git(&a.up, &["tag", "v9.0.0", &a.old]);
    commit(&a.mine, "mine");
    assert_eq!(a.release(), "current")
}
fn notify(change: &str, why: &str) {
    let a = World::new();
    match change {
        "edit" => fs::write(a.mine.join("tracked"), "edit").unwrap(),
        "branch" => {
            git(&a.mine, &["switch", "-qc", "feature"]);
        }
        "commit" => {
            commit(&a.mine, "mine");
        }
        _ => {
            fs::remove_file(a.w.root.join(".yappr-update")).unwrap();
            git(&a.up, &["tag", "v9.0.0"]);
        }
    }
    let head = a.head();
    let before = fs::read(a.mine.join("tracked")).unwrap();
    let s = if change == "missing" {
        a.w.find("", json!({"tag_name":"v9.0.0"}), a.up.to_str().unwrap())
            .unwrap()
    } else {
        a.find()
    };
    assert!(s.starts_with("notify|") && s.contains(why), "{s}");
    assert_eq!(a.head(), head);
    assert_eq!(before, fs::read(a.mine.join("tracked")).unwrap());
    assert!(!a.w.plan.exists())
}
#[test]
fn edited() {
    notify("edit", "this copy has local edits")
}
#[test]
fn diverged() {
    notify("commit", "this copy has changes of its own")
}
#[test]
fn feature() {
    notify("branch", "this copy is on the branch feature")
}
#[test]
fn unconfigured() {
    notify(
        "missing",
        "this copy isn't set up for automatic updates (run install.ps1 once)",
    )
}
#[test]
fn fork() {
    let a = World::new();
    git(&a.mine, &["remote", "set-url", "origin", "absent"]);
    assert_eq!(a.plan()["target"], a.new)
}
#[test]
fn off() {
    let t = tempfile::tempdir().unwrap();
    let w = local(t.path());
    fs::write(w.root.join(".yappr-update"), "off").unwrap();
    assert_eq!(w.check().unwrap(), "off");
    assert!(!w.plan.exists())
}
#[test]
fn zip_link() {
    let t = tempfile::tempdir().unwrap();
    let w = local(t.path());
    fs::remove_file(w.root.join("current.txt")).unwrap();
    let s = w
        .find(
            "",
            json!({"tag_name":"v9.0.0","html_url":"https://example.invalid/r"}),
            "",
        )
        .unwrap();
    assert!(
        s.starts_with("notify|9.0.0|")
            && s.contains("this copy was downloaded without git")
            && s.ends_with("https://example.invalid/r")
    );
    assert_eq!(
        w.find("", json!({"tag_name":"v0.0.1"}), "").unwrap(),
        "current"
    )
}
#[test]
fn skip_bad() {
    let a = World::new();
    let p = a.plan();
    a.w.switch(&p).unwrap();
    a.w.rollback(&p, "bad").unwrap();
    assert!(a
        .find()
        .contains("didn't work here before; waiting for the next one"));
    let next = commit(&a.up, "next");
    assert_eq!(a.plan()["target"], next)
}
#[test]
fn late_edit() {
    let a = World::new();
    a.plan();
    fs::write(a.mine.join("tracked"), "edit").unwrap();
    a.skipped("local edits");
    assert_eq!(a.head(), a.old);
    assert_eq!(fs::read(a.mine.join("tracked")).unwrap(), b"edit")
}
#[test]
fn late_commit() {
    let a = World::new();
    a.plan();
    let mine = commit(&a.mine, "mine");
    a.skipped("changed since");
    assert_eq!(a.head(), mine);
    assert!(a.mine.join("mine").exists())
}
#[test]
fn late_branch() {
    let a = World::new();
    a.plan();
    git(&a.mine, &["switch", "-qc", "feature"]);
    a.skipped("branch changed");
    assert_eq!(a.head(), a.old);
    assert_eq!(git(&a.mine, &["branch", "--show-current"]), "feature");
    assert_eq!(git(&a.mine, &["rev-parse", "main"]), a.old)
}
#[test]
fn commit_before_staging() {
    let a = World::new();
    a.plan();
    let mine = commit(&a.mine, "mine");
    assert!(a
        .w
        .stage()
        .unwrap_err()
        .to_string()
        .contains("changed since"));
    assert_eq!(a.head(), mine);
    assert!(!a.w.root.join("bad-versions.json").exists())
}
#[test]
fn fast_forward_only() {
    let a = World::new();
    let mut p = a.plan();
    let mine = commit(&a.mine, "mine");
    p["head"] = json!(mine);
    fs::write(&a.w.plan, p.to_string()).unwrap();
    a.skipped("changes of its own");
    assert_eq!(a.head(), mine)
}
#[test]
fn versions() {
    assert_eq!(worker::version("v0.4.10-beta2"), [0, 4, 10]);
    assert_eq!(worker::version("0.5rc1"), [0, 5]);
    assert!(worker::version("v1.2.3") > worker::version("1.2"))
}

fn fixture(w: &Worker, mode: &str) {
    static BIN: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let bytes=BIN.get_or_init(||{
 let dir=tempfile::tempdir().unwrap();let path=dir.path().join("fixture.exe");
 fs::write(dir.path().join("fixture.rs"),r#"
 use std::{env,fs,process,thread,time::Duration};
 fn main(){
 let mode=fs::read_to_string("mode").unwrap_or_else(|_|"old".into());
 if env::args().any(|a|a=="--selfcheck"){process::exit(i32::from(mode=="badcheck"))}
 if mode=="crash"{process::exit(2)}
 if mode=="hang"{fs::write("pid",process::id().to_string()).unwrap();thread::sleep(Duration::from_secs(300));return}
 if mode=="old"{fs::write("ran",mode).unwrap();return}
 fs::write("../../ran",mode).unwrap();
 let nonce=env::var("YAPPR_UPDATE_NONCE").unwrap();
 fs::write(std::path::PathBuf::from(env::var_os("YAPPR_UPDATE_STATE").unwrap()).join(format!("healthy-{nonce}")),"ok").unwrap();
 }
 "#).unwrap();
 assert!(Command::new("rustc").current_dir(dir.path()).args(["fixture.rs","-o","fixture.exe"]).status().unwrap().success());fs::read(path).unwrap()
 });
    let dir = w.root.join("versions").join(ID);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("mode"), mode).unwrap();
    fs::write(dir.join("yappr.exe"), bytes).unwrap();
    fs::write(w.root.join("yappr.exe"), bytes).unwrap()
}
fn ran(w: &Worker, s: &str) {
    let start = Instant::now();
    while fs::read_to_string(w.root.join("ran")).unwrap_or_default() != s {
        assert!(start.elapsed() < Duration::from_secs(60), "expected {s}");
        thread::sleep(Duration::from_millis(50))
    }
}
fn result(w: &Worker) -> Value {
    serde_json::from_slice(&fs::read(w.state().join("last-update.json")).unwrap()).unwrap()
}
fn success(detached: bool) {
    let a = World::new();
    if detached {
        git(&a.mine, &["checkout", "--detach", "-q"]);
    }
    a.plan();
    fixture(&a.w, "new");
    a.w.apply().unwrap();
    assert_eq!(result(&a.w)["ok"], true);
    ran(&a.w, "new");
    assert_eq!(a.head(), a.new);
    assert_eq!(
        git(&a.mine, &["branch", "--show-current"]),
        if detached { "" } else { "main" }
    )
}
#[test]
fn fixes1_rollback_metadata_failure() {
    let a = World::new();
    a.plan();
    fixture(&a.w, "badcheck");
    fs::create_dir(a.w.state().join("bad-versions.json")).unwrap();
    assert!(a.w.apply().is_err());
    assert_eq!(a.head(), a.old);
    ran(&a.w, "old");
}
#[test]
fn fixes1_update_launcher() {
    let a = World::new();
    a.plan();
    fixture(&a.w, "new");
    let versions = a.w.root.join("versions");
    let stale = versions.join("b".repeat(32));
    fs::create_dir(&stale).unwrap();
    fs::write(versions.join(ID).join("launcher.exe"), "fresh").unwrap();
    a.w.apply().unwrap();
    assert_eq!(fs::read(a.w.root.join("yappr.exe")).unwrap().len(), 5);
    assert!(!stale.exists());
}
#[test]
fn starts_new() {
    success(false)
}
#[test]
fn detached() {
    success(true)
}
fn failure(mode: &str, why: &str) {
    let a = World::new();
    a.plan();
    fixture(&a.w, mode);
    a.w.apply().unwrap();
    let r = result(&a.w);
    assert_eq!(r["ok"], false);
    assert_eq!(r["rolled_back"], true);
    assert!(r["reason"].as_str().unwrap().contains(why), "{r}");
    assert_eq!(a.head(), a.old);
    ran(&a.w, "old");
    let log = fs::read_to_string(a.w.state().join("helper.log")).unwrap();
    let mut from = 0;
    for step in [
        "waiting for exit",
        "switching version",
        "running self-check",
        "rolling back",
    ] {
        from += log[from..]
            .find(step)
            .unwrap_or_else(|| panic!("no {step} in {log}"));
    }
    assert_eq!(
        fs::read_to_string(a.w.root.join("current.txt")).unwrap(),
        "previous"
    );
    assert_eq!(
        fs::read_to_string(a.w.root.join("bad-versions.json")).unwrap(),
        json!([a.new]).to_string()
    );
    if mode == "hang" {
        let pid = fs::read_to_string(a.w.root.join("versions").join(ID).join("pid"))
            .unwrap()
            .parse()
            .unwrap();
        use windows_sys::Win32::System::Threading::*;
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() {
                assert_eq!(WaitForSingleObject(h, 0), 0);
                windows_sys::Win32::Foundation::CloseHandle(h);
            }
        }
    }
}
#[test]
fn selfcheck_failure() {
    failure("badcheck", "Self-check")
}
#[test]
fn crash() {
    failure("crash", "closed right after starting")
}
#[test]
fn hang() {
    failure("hang", "didn't finish starting")
}
fn concurrent(before: bool) {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let mut a = World::new();
    let p = a.plan();
    fixture(&a.w, "new");
    a.w.mutex = format!("Local\\test-{}", rand::random::<u128>());
    let name: Vec<_> = a.w.mutex.encode_utf16().chain([0]).collect();
    if !before {
        a.w.switch(&p).unwrap();
    }
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    assert!(!h.is_null());
    if before {
        a.w.apply().unwrap();
        assert_eq!(result(&a.w)["skipped"], true);
        assert_eq!(a.head(), a.old)
    } else {
        a.w.try_new(&a.w.root.join("versions").join(ID)).unwrap();
        assert_eq!(a.head(), a.new)
    }
    unsafe {
        windows_sys::Win32::Foundation::CloseHandle(h);
    }
    assert!(!a.w.root.join("ran").exists());
    assert!(!a.w.root.join("bad-versions.json").exists())
}
#[test]
fn already_running() {
    concurrent(true)
}
#[test]
fn started_during_install() {
    concurrent(false)
}

struct Reporter(mpsc::Sender<String>);
impl App for Reporter {
    fn busy(&self) -> bool {
        true
    }
    fn idle_for(&self) -> Duration {
        Duration::ZERO
    }
    fn auto_update(&self) -> bool {
        true
    }
    fn log_update(&self, msg: &str) {
        let _ = self.0.send(format!("log|{msg}"));
    }
    fn notify(&self, title: &str, body: &str) {
        let _ = self.0.send(format!("{title}|{body}"));
    }
    fn begin_update(&self) -> bool {
        panic!("busy")
    }
    fn cancel_update(&self) {
        panic!("busy")
    }
    fn finish_for_update(&self) {
        panic!("busy")
    }
}
#[test]
fn initial_check() {
    let tmp = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let _u = Updater::schedule(
        Reporter(tx.clone()),
        local(tmp.path()),
        Duration::from_millis(5),
        move |_| {
            tx.send("checked".into()).unwrap();
            Ok("current".into())
        },
    )
    .unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "checked");
}
#[test]
fn manual_during_background() {
    let tmp = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let (go, wait) = mpsc::channel();
    let mut first = true;
    let u = Updater::schedule(
        Reporter(tx.clone()),
        local(tmp.path()),
        Duration::ZERO,
        move |_| {
            if first {
                first = false;
                tx.send("checking".into()).unwrap();
                wait.recv_timeout(Duration::from_secs(5)).unwrap();
            }
            Ok("ready|9.0".into())
        },
    )
    .unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "checking");
    assert_eq!(MANUAL_WAIT, Duration::from_secs(5 * 60));
    u.0.send(Instant::now() - MANUAL_WAIT).unwrap();
    u.check_now();
    go.send(()).unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        "Yappr 9.0 is ready|It installs as soon as you're not dictating, reading aloud or taking notes."
    );
    drop(u);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}
#[test]
fn result_consumed_once() {
    let tmp = tempfile::tempdir().unwrap();
    let w = local(tmp.path());
    let (tx, rx) = mpsc::channel();
    let app = Reporter(tx);
    w.save(&json!({"label":"9"}), true, "", false, false)
        .unwrap();
    w.result(&app);
    w.result(&app);
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        ["Yappr updated to 9|Enjoy!"]
    );
}
#[test]
fn rollback_keeps_later_commit() {
    let a = World::new();
    let p = a.plan();
    a.w.switch(&p).unwrap();
    let mine = commit(&a.mine, "mine");
    a.w.rollback(&p, "failure").unwrap();
    assert_eq!(a.head(), mine);
    assert!(a.mine.join("mine").exists())
}
#[test]
fn changed_channel() {
    let a = World::new();
    a.plan();
    fs::write(a.w.root.join(".yappr-update"), "off").unwrap();
    a.skipped("channel changed");
    assert_eq!(a.head(), a.old)
}
#[test]
fn changed_pointer() {
    let a = World::new();
    a.plan();
    fs::write(a.w.root.join("current.txt"), "other").unwrap();
    a.skipped("install changed");
    assert_eq!(
        fs::read_to_string(a.w.root.join("current.txt")).unwrap(),
        "other"
    )
}
#[test]
fn notes_format() {
    assert_eq!(worker::notes("# Heading\n* A\n- B"), "A; B");
    assert_eq!(
        worker::notes(&"x".repeat(161)),
        format!("{}…", "x".repeat(159))
    )
}

#[test]
#[ignore = "run via tools/e2e_update_main.ps1 with a disposable workspace"]
fn daily_build() {
    let root = PathBuf::from(env::var_os("YAPPR_UPDATE_ROOT").unwrap());
    let w = Worker {
        plan: root.join("plan.json"),
        root,
        mutex: String::new(),
    };
    let mine = PathBuf::from(
        fs::read_to_string(w.root.join("source.txt"))
            .unwrap()
            .trim(),
    );
    let old = git(&mine, &["rev-parse", "HEAD"]);
    assert!(w.check().unwrap().starts_with("ready|main "));
    w.stage().unwrap();
    assert_eq!(git(&mine, &["rev-parse", "HEAD"]), old);
    let p = w.plan().unwrap();
    w.switch(&p).unwrap();
    assert_eq!(git(&mine, &["rev-parse", "HEAD"]), p["commit"]);
    assert!(w
        .root
        .join("versions")
        .join(p["new"].as_str().unwrap())
        .join("yappr.exe")
        .is_file());
    println!(
        "PASS staged cargo build, main advanced {old} -> {}",
        p["commit"]
    );
    w.rollback(&p, "forced rollback").unwrap();
}
#[test]
fn handoff_exclusion() {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    struct Gate(AtomicBool);
    impl App for Gate {
        fn busy(&self) -> bool {
            self.0.load(SeqCst)
        }
        fn idle_for(&self) -> Duration {
            Duration::ZERO
        }
        fn auto_update(&self) -> bool {
            true
        }
        fn notify(&self, _: &str, _: &str) {}
        fn begin_update(&self) -> bool {
            !self.0.swap(true, SeqCst)
        }
        fn cancel_update(&self) {
            self.0.store(false, SeqCst)
        }
        fn finish_for_update(&self) {
            assert!(self.busy())
        }
    }
    let app = Gate(AtomicBool::new(false));
    assert!(handoff(&app, true, || {
        assert!(!ready(&app, true));
        assert!(!handoff(&app, true, || panic!("second launch")).unwrap());
        Err(io::Error::other("fixture"))
    })
    .is_err());
    assert!(!app.busy());
    assert!(handoff(&app, true, || {
        assert!(app.busy());
        Ok(())
    })
    .unwrap());
    assert!(app.busy());
}

#[test]
fn fixes2_timeout() {
    assert_eq!(SELF_CHECK, Duration::from_secs(300));
}
#[test]
fn fixes2_current() {
    let d = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let u = Updater::schedule(
        Reporter(tx),
        local(d.path()),
        Duration::from_secs(60),
        |_| Ok("current".into()),
    )
    .unwrap();
    u.check_now();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        format!("Yappr is up to date|You have {}.", env!("YAPPR_VERSION"))
    );
}
#[test]
fn fixes2_python_state() {
    use sha1::{Digest, Sha1};
    let d = tempfile::tempdir().unwrap();
    let root = install_root().unwrap();
    let name = root.to_string_lossy().to_lowercase();
    let state = d
        .path()
        .join("update")
        .join(&hex::encode(Sha1::digest(name.as_bytes()))[..10]);
    let mut h = DefaultHasher::new();
    name.hash(&mut h);
    let old = d.path().join("update").join(format!("{:016x}", h.finish()));
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("bad-versions.json"), r#"["broken"]"#).unwrap();
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join("last-update.json"),
        r#"{"ok":true,"label":"9","notes":"Welcome"}"#,
    )
    .unwrap();
    let w = Worker::new(d.path(), String::new()).unwrap();
    assert_eq!(w.state(), state);
    assert_eq!(w.bad(), ["broken"]);
    let (tx, rx) = mpsc::channel();
    let app = Reporter(tx);
    w.result(&app);
    w.result(&app);
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        ["Yappr updated to 9|Welcome"]
    );
    // Both folders hold a list and one is damaged: updates keep working.
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("bad-versions.json"), "{damaged").unwrap();
    let w = Worker::new(d.path(), String::new()).unwrap();
    assert_eq!(w.bad(), ["broken"]);
}
#[test]
fn python_helper_result_is_shown() {
    use sha1::{Digest, Sha1};
    let d = tempfile::tempdir().unwrap();
    let mut w = Worker::new(d.path(), String::new()).unwrap();
    w.root = d.path().join("install");
    fs::create_dir_all(&w.root).unwrap();
    let clone = r"C:\Users\Someone\Yappr";
    fs::write(w.root.join("source.txt"), clone).unwrap();
    let digest = Sha1::digest(clone.to_lowercase().as_bytes());
    let python = d.path().join("update").join(&hex::encode(digest)[..10]);
    fs::create_dir_all(&python).unwrap();
    let (tx, rx) = mpsc::channel();
    let app = Reporter(tx);
    // The helper writes this after the new app has started.
    w.result(&app);
    fs::write(
        python.join("last-update.json"),
        r#"{"ok":true,"label":"9","notes":"Welcome"}"#,
    )
    .unwrap();
    w.result(&app);
    w.result(&app);
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        ["Yappr updated to 9|Welcome"]
    );
}
#[test]
fn fixes2_helper_log() {
    let d = tempfile::tempdir().unwrap();
    let w = local(d.path());
    for reason in ["first failure", "second failure"] {
        w.save(&json!({}), false, reason, true, false).unwrap();
    }
    let log = fs::read_to_string(d.path().join("helper.log")).unwrap();
    assert!(log.contains("first failure") && log.contains("second failure"));
}

#[test]
fn fixes2_notices() {
    let d = tempfile::tempdir().unwrap();
    let w = local(d.path());
    let (tx, rx) = mpsc::channel();
    let app = Reporter(tx);
    for (skip, back, expected) in [
        (true, false, "log|update skipped: busy"),
        (false, false, "Yappr couldn't update to 9|Please run install.ps1 again to repair it."),
        (false, true, "Yappr couldn't update to 9|So it went back to the version you had, which is running now. It will try the next one."),
    ] {
        w.save(&json!({"label":"9"}),false,"busy",skip,back).unwrap();
        w.result(&app);
        w.result(&app);
        assert_eq!(rx.try_iter().collect::<Vec<_>>(),[expected]);
    }
    let reply = json!({"tag_name":"v9.0.0"});
    assert!(w
        .find("foo", reply, "")
        .unwrap()
        .contains("this copy isn't set up for automatic updates (run install.ps1 once)"));
}
