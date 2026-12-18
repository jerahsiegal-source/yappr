use super::*;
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
#[test]
fn real_git_and_release_checks() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/update_checks.ps1");
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
