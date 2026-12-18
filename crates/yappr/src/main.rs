#![cfg_attr(not(test), windows_subsystem = "windows")]
//! yappr.exe: local-first hotkey dictation, meeting notes and read-aloud for Windows.
//!
//!     yappr.exe                         the app (bar, tray, hotkeys)
//!     yappr.exe --window <page>         the Yappr window (started by the app, only while open)
//!     yappr.exe --update-helper <plan>  installs an update after the app quits (see update_helper.rs)
//!     yappr.exe --selfcheck             can this version start? (run by the update helper)
//!     yappr.exe --version               prints the version (used by the Python-to-Rust bridge)

mod api;
mod app;
mod assets;
mod logging;
mod meeting;
mod models;
mod pipe;
mod platform;
mod ui;
mod update_helper;
mod updater;
mod window;

/// `--selfcheck`: what a start needs that can be checked without touching the user's session: the embedded
/// page and pictures decode and the data folder is writable.
fn selfcheck() -> i32 {
    let checks: Vec<(&str, Box<dyn Fn() -> anyhow::Result<()>>)> = vec![
        ("assets", Box::new(|| {
            anyhow::ensure!(assets::APP_HTML.len() > 100 && assets::APP_JS.len() > 100, "the window page is missing");
            anyhow::ensure!(assets::decode_png(assets::SKIP_BAR_PNG).is_some(), "skip-bar.png doesn't decode");
            anyhow::ensure!(assets::decode_png(assets::SKIP_BAR_LISTEN_PNG).is_some(), "skip-bar-listen.png doesn't decode");
            Ok(())
        })),
        ("data", Box::new(|| {
            let d = yappr_core::config::Store::new(None).root.clone();
            std::fs::create_dir_all(&d)?;
            let probe = d.join(".selfcheck");
            std::fs::write(&probe, "ok")?;
            std::fs::remove_file(&probe)?;
            Ok(())
        })),
        ("speech engine", Box::new(|| yappr_asr::ort_env().map(|_| ()))),
    ];
    for (name, check) in checks {
        if let Err(e) = check() {
            eprintln!("selfcheck {name}: {e:#}");
            return 1;
        }
    }
    println!("selfcheck ok");
    0
}

/// `--download-models` (install.ps1): fetch whatever model files are missing, with progress.
fn download_models() -> i32 {
    let data = yappr_core::config::Store::new(None).root.clone();
    let root = updater::install_root();
    let bar = |what: &'static str| {
        let last = std::cell::Cell::new(-1i64);
        move |done: u64, total: u64| {
            let pct = if total == 0 { 100 } else { (done * 100 / total) as i64 };
            if pct / 10 != last.get() / 10 {
                last.set(pct);
                println!("        {what}: {pct}%");
            }
        }
    };
    let steps: [(&str, Box<dyn Fn() -> anyhow::Result<()>>); 3] = [
        ("speech engine", Box::new(|| models::ensure(models::SPEECH_FILES, &bar("speech engine")))),
        ("voice", Box::new(|| models::ensure(models::VOICE_FILES, &bar("voice")))),
        ("pronunciation (espeak-ng)", Box::new(|| {
            if models::espeak_dir(&data, &root).is_none() {
                models::ensure_espeak(&data, &bar("pronunciation"))?;
            }
            Ok(())
        })),
    ];
    for (what, step) in steps {
        if let Err(e) = step() {
            eprintln!("        {what} download failed: {e:#}");
            return 1;
        }
    }
    println!("        all models ready");
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--window") => {
            let page = args.get(1).cloned().unwrap_or_else(|| "today".into());
            if let Err(e) = window::run(&page) {
                eprintln!("window: {e:#}");
                std::process::exit(1);
            }
        }
        Some("--update-helper") => std::process::exit(update_helper::main(args.get(1).map(String::as_str).unwrap_or(""))),
        Some("--selfcheck") => std::process::exit(selfcheck()),
        Some("--version") => {
            platform::attach_console();
            println!("{}", updater::VERSION)
        }
        Some("--download-models") => {
            platform::attach_console();
            std::process::exit(download_models())
        }
        _ => std::process::exit(app::run()),
    }
}
