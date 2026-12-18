#![windows_subsystem = "windows"]
mod update;
fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--window") {
        yappr::window::run(&args.next().unwrap_or_else(|| "today".into()))?
    }
    Ok(())
}
