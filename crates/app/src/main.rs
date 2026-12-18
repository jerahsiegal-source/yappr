#![windows_subsystem = "windows"]
fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--window") => yappr::window::run(&args.next().unwrap_or_else(|| "today".into())),
        Some("--selfcheck") => Ok(()),
        _ => yappr::runtime::run(),
    }
}
