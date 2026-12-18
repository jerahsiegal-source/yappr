//! Speed/memory benchmark (compare with tools/python_bench.py, same fixtures and settings).
//!
//! cargo run --release -p yappr-asr --example asr_bench [-- <runs>]

#[path = "../tests/common/mod.rs"]
mod common;

use std::time::Instant;

use common::*;
use yappr_asr::Transcriber;

#[cfg(windows)]
fn memory_mb() -> (f64, f64, f64) {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
    let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: the EX struct starts with PROCESS_MEMORY_COUNTERS and cb says how big it is.
    unsafe {
        GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, cb).expect("GetProcessMemoryInfo");
    }
    let mb = |b: usize| b as f64 / 1048576.0;
    (mb(c.WorkingSetSize), mb(c.PrivateUsage), mb(c.PeakWorkingSetSize))
}

#[cfg(not(windows))]
fn memory_mb() -> (f64, f64, f64) {
    (0.0, 0.0, 0.0)
}

#[cfg(windows)]
fn cpu_s() -> f64 {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: out-pointers to local FILETIMEs.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u).expect("GetProcessTimes") };
    let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e7;
    f(k) + f(u)
}

#[cfg(not(windows))]
fn cpu_s() -> f64 {
    0.0
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let runs: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(5);
    let threads: usize = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let files = model_files().expect("model files");
    let short = fixture("short");
    let dictation = fixture("dictation");
    let long5 = fixture("long5");
    let (ws0, pb0, _) = memory_mb();

    let t = Transcriber::new(Box::new(move || Ok(files.clone())), threads, 0.0);
    let t0 = Instant::now();
    t.ensure_loaded().unwrap();
    let load_s = t0.elapsed().as_secs_f64();
    let (ws, pb, _) = memory_mb();

    // wall seconds (median over runs) + process CPU seconds per run (median), less sensitive to machine load
    let cpu = std::cell::RefCell::new(Vec::new());
    let time = |f: &dyn Fn()| {
        let (t0, c0) = (Instant::now(), cpu_s());
        f();
        cpu.borrow_mut().push(cpu_s() - c0);
        t0.elapsed().as_secs_f64()
    };
    let cpu_med = || median(std::mem::take(&mut *cpu.borrow_mut()));
    let s3 = median((0..runs).map(|_| time(&|| drop(t.transcribe(&short).unwrap()))).collect());
    let c3 = cpu_med();
    let s12 = median((0..runs).map(|_| time(&|| drop(t.transcribe(&dictation).unwrap()))).collect());
    let c12 = cpu_med();
    let (ws_act, pb_act, _) = memory_mb();
    let seg = median((0..runs.clamp(1, 3)).map(|_| time(&|| drop(t.transcribe_segments(&long5).unwrap()))).collect());
    let cseg = cpu_med();
    let (ws_end, pb_end, peak) = memory_mb();
    println!(
        "RUST load_s={load_s:.2} short_s={s3:.3} dictation_s={s12:.3} long5_segments_s={seg:.2} cpu_short_s={c3:.2} cpu_dictation_s={c12:.2} cpu_long5_s={cseg:.1} \
         ws_start_mb={ws0:.0} private_start_mb={pb0:.0} ws_loaded_mb={ws:.0} private_loaded_mb={pb:.0} \
         ws_after_dictation_mb={ws_act:.0} private_after_dictation_mb={pb_act:.0} \
         ws_after_segments_mb={ws_end:.0} private_after_segments_mb={pb_end:.0} peak_ws_mb={peak:.0} \
         (audio: short {:.1}s, dictation {:.1}s, long5 {:.1}s)",
        short.len() as f64 / 16000.0,
        dictation.len() as f64 / 16000.0,
        long5.len() as f64 / 16000.0
    );
}
