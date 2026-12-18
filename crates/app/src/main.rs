#![windows_subsystem = "windows"]

fn main() -> anyhow::Result<()> {
    if let Some(code) = yappr::update::dispatch_helper() {
        std::process::exit(code)
    }
    unsafe {
        use windows_sys::Win32::UI::{HiDpi::*, Shell::SetCurrentProcessExplicitAppUserModelID};
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        SetCurrentProcessExplicitAppUserModelID(windows_sys::w!("Yappr.Dictation"));
    }
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--window") => yappr::window::run(&args.next().unwrap_or_else(|| "today".into())),
        Some("--selfcheck") => {
            anyhow::ensure!(
                !yappr::window::build_html("today").is_empty(),
                "Missing window assets"
            );
            yappr_ort::environment()?;
            let bin = std::env::current_exe()?;
            if bin
                .parent()
                .and_then(|p| p.parent())
                .is_some_and(|p| p.ends_with("versions"))
            {
                let root = yappr::update::launcher()?.parent().unwrap().to_owned();
                for path in [
                    root.join("espeak-ng.dll"),
                    root.join("espeak-ng-data/phontab"),
                    bin.with_file_name("libportaudio64bit.dll"),
                    bin.with_file_name("update-assets.exe"),
                ] {
                    anyhow::ensure!(path.is_file(), "Missing {}", path.display());
                }
            }
            println!("selfcheck ok");
            Ok(())
        }
        _ => yappr::runtime::run(),
    }
}
