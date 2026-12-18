#![cfg_attr(not(test), windows_subsystem = "windows")]
//! yappr.exe: local-first hotkey dictation, meeting notes and read-aloud for Windows.
//!
//!     yappr.exe                         the app (bar, tray, hotkeys)
//!     yappr.exe --window <page>         the Yappr window (started by the app, only while open)
//!     yappr.exe --update-helper <plan>  installs an update after the app quits (see update_helper.rs)
//!     yappr.exe --selfcheck             can this version start? (run by the update helper)

mod assets;
mod logging;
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
        _ => {}
    }
}
