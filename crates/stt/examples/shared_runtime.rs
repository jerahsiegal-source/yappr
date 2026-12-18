//! Offline smoke test. Set KOKORO and ESPEAK_DIR as documented in crates/tts.
use anyhow::{ensure, Result};
use std::{env, sync::Barrier, thread, time::Instant};
use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
use yappr_stt::{Transcriber, MODEL};
use yappr_tts::{Voice, DEFAULT_VOICE};

fn memory(step: &str) -> Result<(usize, usize)> {
    // SAFETY: the EX buffer is writable for the full size passed to Windows.
    let mut m: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of_val(&m) as u32;
    if unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), size) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    println!(
        "{step}: working_set_bytes={} private_bytes={}",
        m.WorkingSetSize, m.PrivateUsage
    );
    Ok((m.WorkingSetSize, m.PrivateUsage))
}

fn speak(voice: &Voice, text: &str) -> Result<Vec<f32>> {
    let samples = voice.synth(text, DEFAULT_VOICE, 1.)?;
    ensure!(
        samples.len() > 2400
            && samples.iter().all(|x| x.is_finite())
            && samples.iter().any(|x| x.abs() > 0.01),
        "Invalid speech"
    );
    println!("{text:?} samples={}", samples.len());
    Ok(samples)
}

fn main() -> Result<()> {
    memory("start")?;
    let voice = Voice::new(env::var("KOKORO")?, env::var("ESPEAK_DIR")?);
    voice.ensure_loaded()?;
    memory("tts ready")?;
    // Generate a reproducible clip without a microphone or a separate corpus.
    // Linear interpolation from 24 kHz to 16 kHz.
    let clip: Vec<_> = speak(&voice, "The quick brown fox jumps over the lazy dog.")?
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|x| [x[0], (x[1] + x[2]) * 0.5])
        .collect();
    memory("clip ready")?;
    let stt = Transcriber::new(MODEL, "int8", 4, 0.);
    stt.ensure_loaded()?;
    memory("both ready")?;
    let barrier = Barrier::new(2);
    thread::scope(|scope| -> Result<()> {
        let worker = scope.spawn(|| {
            barrier.wait();
            let start = Instant::now();
            let text = stt.transcribe(&clip);
            (start, Instant::now(), text)
        });
        barrier.wait();
        let start = Instant::now();
        speak(&voice, "The weather is beautiful today.")?;
        let end = Instant::now();
        let (a, b, text) = worker.join().unwrap();
        let text = text?;
        let overlap = end.min(b).saturating_duration_since(start.max(a));
        println!("transcript={text:?} overlap={overlap:?}");
        ensure!(!overlap.is_zero() && text.to_lowercase().contains("fox"));
        Ok(())
    })?;
    let before = memory("concurrent inference complete")?;
    stt.unload();
    let after = memory("stt unloaded")?;
    ensure!(!stt.loaded() && voice.loaded());
    ensure!(
        after.0 < before.0 && after.1 < before.1,
        "STT memory did not fall"
    );
    speak(&voice, "Reading continues after transcription.")?;
    memory("tts reused")?;
    Ok(())
}
