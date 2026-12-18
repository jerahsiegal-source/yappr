//! The process-wide ONNX Runtime environment and session construction.

use std::path::Path;

use anyhow::{anyhow, Context, Result};
use once_cell::sync::OnceCell;
use ort::environment::Environment;
use ort::logging::LogLevel;
use ort::session::builder::{GraphOptimizationLevel, SessionBuilder};
use ort::session::Session;

static ENV: OnceCell<Environment> = OnceCell::new();

/// The one ONNX Runtime environment of the process (ort allows only one). Shared with yappr-tts.
pub fn ort_env() -> Result<&'static Environment> {
    ENV.get_or_try_init(|| {
        ort::init()
            .with_name("yappr")
            .with_telemetry(false)
            .build()
            .map_err(|e| anyhow!("ONNX Runtime init failed: {e}"))
    })
}

fn b(r: std::result::Result<SessionBuilder, ort::Error<SessionBuilder>>) -> Result<SessionBuilder> {
    r.map_err(|e| anyhow!("{e}"))
}

/// A CPU session with the app's options: no CPU memory arena (keeps RSS ~40% lower, same speed),
/// `threads` intra-op threads, no spinning between operations (far less CPU stolen from other apps).
pub fn cpu_session(path: &Path, threads: usize) -> Result<Session> {
    let env = ort_env()?;
    let mut sb = Session::builder(env).map_err(|e| anyhow!("{e}"))?;
    sb = b(sb.with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()]))?;
    sb = b(sb.with_optimization_level(GraphOptimizationLevel::All))?;
    sb = b(sb.with_intra_threads(threads))?;
    sb = b(sb.with_config_entry("session.intra_op.allow_spinning", "0"))?;
    sb = b(sb.with_log_level(LogLevel::Error))?;
    sb.commit_from_file(path)
        .map_err(|e| anyhow!("{e}"))
        .with_context(|| format!("loading {}", path.display()))
}
