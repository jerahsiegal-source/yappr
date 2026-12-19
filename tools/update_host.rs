//! Integration fixture. Uses the production scheduler, helper and health handshake.
#[path = "../crates/app/src/update/mod.rs"]
mod update;
use std::{env, fs, path::PathBuf, process, thread, time::Duration};
struct Host(PathBuf);
impl update::App for Host {
    fn busy(&self) -> bool {
        self.0.join("busy").exists()
    }
    fn idle_for(&self) -> Duration {
        Duration::from_secs(240)
    }
    fn auto_update(&self) -> bool {
        !self.0.join("manual").exists()
    }
    fn notify(&self, title: &str, text: &str) {
        fs::write(self.0.join("notice"), format!("{title} {text}")).unwrap()
    }
    fn begin_update(&self) -> bool {
        !self.busy()
    }
    fn cancel_update(&self) {}
    fn finish_for_update(&self) {
        process::exit(0)
    }
}
fn main() {
    if let Some(code) = update::dispatch_helper() {
        process::exit(code)
    }
    let data = PathBuf::from(env::var_os("YAPPR_DATA_DIR").unwrap());
    let dir = env::current_exe().unwrap().parent().unwrap().to_owned();
    let mode = fs::read_to_string(dir.join("mode")).unwrap();
    if env::args().any(|x| x == "--selfcheck") {
        process::exit(i32::from(mode == "badcheck"))
    }
    if mode == "crash" {
        process::exit(3)
    }
    if mode == "hang" {
        thread::sleep(Duration::from_secs(600))
    }
    fs::write(data.join("ran"), &mode).unwrap();
    if update::mark_healthy().unwrap() {
        thread::sleep(Duration::from_secs(3));
        return;
    }
    if data.join("stop").exists() {
        fs::write(data.join("restarted"), &mode).unwrap();
        return;
    }
    let u = update::Updater::start(Host(data.clone()), &data).unwrap();
    if data.join("manual").exists() {
        u.check_now()
    }
    thread::sleep(Duration::from_secs(120));
}
