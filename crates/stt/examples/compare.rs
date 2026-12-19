use anyhow::Result;
use serde_json::json;
use std::{fs, time::Instant};
use yappr_stt::{Transcriber, MODEL};
fn memory() -> [usize; 4] {
    use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        assert_ne!(
            GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&raw mut m).cast(),
                std::mem::size_of_val(&m) as u32
            ),
            0
        );
        [
            m.WorkingSetSize,
            m.PrivateUsage,
            m.PeakWorkingSetSize,
            m.PeakPagefileUsage,
        ]
    }
}
fn main() -> Result<()> {
    let t = Transcriber::new(MODEL, "int8", 4, 0.);
    let mut result = json!({"before":memory()});
    let start = Instant::now();
    t.ensure_loaded()?;
    result["load"] = json!(start.elapsed().as_secs_f64());
    let mut paths = fs::read_dir("target/corpus")?
        .map(|p| p.map(|p| p.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    for path in paths {
        let id = path.file_stem().unwrap().to_str().unwrap();
        if std::env::var_os("BENCH").is_some() && !matches!(id, "005" | "030" | "300") {
            continue;
        }
        let x: Vec<_> = fs::read(&path)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let start = Instant::now();
        if id == "300" {
            let segments = t.transcribe_segments(&x)?;
            result[id] = json!([start.elapsed().as_secs_f64(), segments]);
        } else {
            let text = t.transcribe(&x)?;
            result[id] = json!([start.elapsed().as_secs_f64(), text]);
        }
    }
    t.unload();
    result["after"] = json!(memory());
    println!("{result}");
    Ok(())
}
