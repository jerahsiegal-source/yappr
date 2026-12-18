//! One process-wide CPU runtime. Model sessions belong to their respective engines.
use anyhow::{ensure, Result};
use once_cell::sync::OnceCell;
pub use ort;
use ort::environment::Environment;
use std::{env, path::PathBuf};

pub fn dll() -> Result<PathBuf> {
    Ok(match env::var_os("ORT_DYLIB_PATH") {
        Some(path) => PathBuf::from(path),
        None => env::current_exe()?.with_file_name("onnxruntime.dll"),
    })
}

pub fn environment() -> Result<&'static Environment> {
    static ENV: OnceCell<Environment> = OnceCell::new();
    ENV.get_or_try_init(|| {
        let path = dll()?;
        ensure!(
            path.is_absolute() && path.is_file(),
            "Expected absolute ONNX Runtime DLL path, got {}",
            path.display()
        );
        Ok(ort::init_from(path)?.with_telemetry(false).build()?)
    })
}

pub mod hub;

/// Record only session configuration, and only for the isolated window driver.
pub fn trace_session(name: &str, threads: usize, arena: bool, spinning: &str) {
    use std::io::Write;
    if let (Some(dir), Some(_)) = (
        env::var_os("YAPPR_WINDOW_TEST_DIR"),
        env::var_os("YAPPR_TEST_VAULT"),
    ) {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(PathBuf::from(dir).join("sessions.txt"))
        {
            let _ = writeln!(
                f,
                "{name} threads={threads} CPU arena={arena} intra_op.allow_spinning={spinning}"
            );
        }
    }
}
