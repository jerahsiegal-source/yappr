#![windows_subsystem = "windows"]
mod update;
fn main() -> anyhow::Result<()> {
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
            println!("selfcheck ok");
            Ok(())
        }
        _ => yappr::runtime::run(),
    }
}
