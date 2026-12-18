#![windows_subsystem = "windows"]
use std::{env, fs, io, process::Command};

fn main() -> io::Result<()> {
    let mut root = env::current_exe()?;
    root.pop();
    let version = fs::read_to_string(root.join("current.txt"))?;
    let id = version.trim();
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("Invalid Yappr version pointer"));
    }
    let dir = root.join("versions").join(id);
    let mut cmd = Command::new(dir.join("yappr.exe"));
    cmd.current_dir(dir).args(env::args_os().skip(1));
    if env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--selfcheck")
    {
        std::process::exit(cmd.status()?.code().unwrap_or(1));
    }
    cmd.spawn()?;
    Ok(())
}
