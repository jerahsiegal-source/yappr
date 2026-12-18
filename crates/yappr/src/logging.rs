//! yappr.log in the data folder: 1 MB, then rotated to yappr.log.1 and yappr.log.2 (as the Python app did with
//! RotatingFileHandler(maxBytes=1_000_000, backupCount=2)). Lines look like "2026-12-17 20:49:42 INFO message".

use parking_lot::Mutex;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 1_000_000;
const BACKUPS: usize = 2;

struct FileLog {
    path: PathBuf,
    file: Mutex<Option<File>>,
}

impl FileLog {
    fn rotate(&self, slot: &mut Option<File>) {
        *slot = None;
        for i in (1..BACKUPS).rev() {
            let _ = std::fs::rename(self.path.with_extension(format!("log.{i}")), self.path.with_extension(format!("log.{}", i + 1)));
        }
        let _ = std::fs::rename(&self.path, self.path.with_extension("log.1"));
        *slot = OpenOptions::new().create(true).append(true).open(&self.path).ok();
    }
}

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info || m.target().starts_with("yappr")
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        // other crates' chatter (ort, wry, ureq) stays out unless it is a warning or worse
        if !r.target().starts_with("yappr") && r.level() > log::Level::Warn {
            return;
        }
        let line = format!("{} {} {}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), r.level(), r.args());
        let mut slot = self.file.lock();
        if slot.is_none() {
            *slot = OpenOptions::new().create(true).append(true).open(&self.path).ok();
        }
        let too_big = slot.as_ref().and_then(|f| f.metadata().ok()).is_some_and(|m| m.len() + line.len() as u64 > MAX_BYTES);
        if too_big {
            self.rotate(&mut slot);
        }
        if let Some(f) = slot.as_mut() {
            let _ = f.write_all(line.as_bytes());
        }
        if cfg!(debug_assertions) || yappr_core::config::getenv("YAPPR_DEBUG").is_some() {
            eprint!("{line}");
        }
    }

    fn flush(&self) {
        if let Some(f) = self.file.lock().as_mut() {
            let _ = f.flush();
        }
    }
}

/// Send `log` output to <dir>/yappr.log. Safe to call once; later calls are ignored.
pub fn init(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let logger = FileLog { path: dir.join("yappr.log"), file: Mutex::new(None) };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(log::LevelFilter::Debug);
        // A crash in any thread lands in the log, not only on a console nobody sees.
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let thread = std::thread::current().name().unwrap_or("?").to_string();
            log::error!("crash in thread {thread}: {info}\n{}", std::backtrace::Backtrace::force_capture());
            log::logger().flush();
            default(info);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use log::Log;

    #[test]
    fn rotates_at_one_megabyte() {
        let dir = std::env::temp_dir().join(format!("yappr-log-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lg = FileLog { path: dir.join("yappr.log"), file: Mutex::new(None) };
        let msg = "x".repeat(1000);
        for _ in 0..2500 {
            lg.log(&log::Record::builder().target("yappr").level(log::Level::Info).args(format_args!("{msg}")).build());
        }
        lg.flush();
        assert!(dir.join("yappr.log.1").exists());
        assert!(dir.join("yappr.log.2").exists());
        assert!(!dir.join("yappr.log.3").exists());
        assert!(std::fs::metadata(dir.join("yappr.log")).unwrap().len() <= MAX_BYTES);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
