//! Time read-aloud without making sound: real Kokoro voice, a fake speaker that consumes audio at
//! real-time pace (10 ms blocks), so first-audio time and gaps are what you'd hear.
//! Rust port of tools/read_bench.py (same texts, same rows), plus process RAM.
//!
//!   tts_bench [--idle-min N] [--speed S] [--long-listen S] [--g2p espeak|misaki] [--out results.jsonl]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use yappr_tts::reader::{FillFn, FinishedFn};
use yappr_tts::voice::default_files;
use yappr_tts::{clean_for_speech, G2pMode, OutputStream, Reader, ReaderOptions, Voice, SR};

const SHORT: &str = "Done. I fixed the paste bug in `yappr/paste.py:214` and reran the tests: all 74 pass. \
See D:\\home\\me\\Documents\\Projects\\Voice-to-text\\loop\\progress.md for the log.";

fn long_reply() -> String {
    (1..31)
        .map(|i| {
            format!(
                "## Step {i}: update the module\n\n\
                 In step {i}, I changed `yappr/module_{i}.py` so it reads settings from \
                 D:\\home\\me\\AppData\\Local\\Yappr\\settings.json before it starts. **Why:** the old code \
                 loaded them twice, which made startup slower by about {} milliseconds, and it ignored \
                 changes you made while it was running. I also added a test in tests/test_module_{i}.py that \
                 fails on the old code and passes now, and I checked the docs at https://docs.python.org/3/library/json.html \
                 to make sure the encoding is right. Nothing else changed in this step.",
                i * 10
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Stands in for the sound card: pulls 10 ms of audio every 10 ms of wall time.
struct RealTimeSink {
    stopped: Arc<AtomicBool>,
}

impl OutputStream for RealTimeSink {
    fn abort(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
    }
    fn close(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
    }
}

fn sink(fill: FillFn, finished: FinishedFn) -> anyhow::Result<Box<dyn OutputStream>> {
    let stopped = Arc::new(AtomicBool::new(false));
    let s2 = stopped.clone();
    std::thread::spawn(move || {
        let block = 240usize;
        let mut t = Instant::now();
        let mut buf = vec![0f32; block];
        while !s2.load(Ordering::SeqCst) {
            if !fill(&mut buf) {
                finished();
                return;
            }
            t += Duration::from_secs_f64(block as f64 / SR as f64);
            let now = Instant::now();
            if t > now {
                std::thread::sleep(t - now);
            }
        }
    });
    Ok(Box::new(RealTimeSink { stopped }))
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn mem() -> (f64, f64) {
    let (ws, pv) = yappr_tts::procmem::process_memory();
    (ws as f64 / 1048576.0, pv as f64 / 1048576.0)
}

fn run_read(reader: &Reader, text: &str, label: &str, max_s: f64, rows: &mut Vec<String>) {
    let t0 = Instant::now();
    let cleaned = clean_for_speech(text);
    let t_clean = t0.elapsed().as_secs_f64();
    reader.speak(&cleaned, Some(t0));
    let end = Instant::now() + Duration::from_secs_f64(max_s);
    while reader.active() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    let played = t0.elapsed().as_secs_f64();
    reader.stop();
    let st = reader.stats();
    let (ws, pv) = mem();
    let row = format!(
        "{{\"label\": {:?}, \"words\": {}, \"clean_s\": {:.3}, \"first_audio_s\": {}, \"first_synth_s\": {}, \"gaps\": {}, \"gap_s\": {:.3}, \"listened_s\": {:.1}, \"chunks\": {}, \"speed\": {}, \"ws_mb\": {:.1}, \"private_mb\": {:.1}}}",
        label,
        text.split_whitespace().count(),
        t_clean,
        st.first_audio_s.map_or("null".into(), |x| format!("{x}")),
        st.first_synth_s.map_or("null".into(), |x| format!("{x}")),
        st.underruns,
        st.underrun_s,
        played,
        st.chunks,
        reader.speed(),
        ws,
        pv
    );
    println!("{row}");
    rows.push(row);
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let speed: f64 = arg(&args, "--speed").map(|s| s.parse().unwrap()).unwrap_or(1.3);
    let idle_min: f64 = arg(&args, "--idle-min").map(|s| s.parse().unwrap()).unwrap_or(0.0);
    let long_listen: f64 = arg(&args, "--long-listen").map(|s| s.parse().unwrap()).unwrap_or(900.0);
    let voice = Voice::new(Box::new(default_files), 6);
    match arg(&args, "--g2p").as_deref() {
        Some("espeak") => voice.set_g2p(G2pMode::Espeak),
        _ => voice.set_g2p(G2pMode::Misaki),
    }
    let (ws0, pv0) = mem();
    let t = Instant::now();
    voice.ensure_loaded()?;
    let (ws1, pv1) = mem();
    println!(
        "{{\"model_load_s\": {:.2}, \"g2p\": \"{:?}\", \"start_ws_mb\": {ws0:.1}, \"start_private_mb\": {pv0:.1}, \"ready_ws_mb\": {ws1:.1}, \"ready_private_mb\": {pv1:.1}}}",
        t.elapsed().as_secs_f64(),
        voice.g2p()
    );
    let reader = Reader::with_options(
        voice,
        Box::new(|| "af_heart".into()),
        Box::new(move || speed),
        ReaderOptions { output: Some(Arc::new(sink)), ..Default::default() },
    );
    let mut rows = Vec::new();
    for i in 0..3 {
        run_read(&reader, SHORT, &format!("short warm {}", i + 1), 60.0, &mut rows);
    }
    run_read(&reader, &long_reply(), "long warm (2000+ words, full listen)", long_listen, &mut rows);
    if idle_min > 0.0 {
        println!("{{\"idling_min\": {idle_min}}}");
        std::thread::sleep(Duration::from_secs_f64(idle_min * 60.0));
        run_read(&reader, SHORT, &format!("short after {idle_min} min idle"), 60.0, &mut rows);
        run_read(&reader, &long_reply(), &format!("long after {idle_min} min idle (first 60 s)"), 60.0, &mut rows);
    }
    if let Some(out) = arg(&args, "--out") {
        std::fs::write(out, rows.join("\n") + "\n")?;
    }
    Ok(())
}
