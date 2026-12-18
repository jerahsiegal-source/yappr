//! Developer tool for yappr-tts: phonemes, audio comparison with Python, sample rendering, playback.
//!
//!   tts_tool phonemes [--g2p espeak|misaki] [--voice V] <text>
//!   tts_tool compare-audio <dir-from-py_ref_audio.py>
//!   tts_tool render --out file.wav [--voice V] [--speed S] [--g2p M] [--opener N] <text-file>
//!   tts_tool speak [--speed S] [--voice V] <text>      (real speakers)
//!   tts_tool mem [--g2p M]                              (RAM: voice ready, after a long read)
//!   tts_tool clean-bench

use std::sync::Arc;
use std::time::Instant;
use yappr_tts::voice::default_files;
use yappr_tts::{clean_for_speech, G2pMode, Voice};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 2;
    while i < args.len() {
        if args[i].starts_with("--") {
            i += 2;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }
    out
}

fn voice(args: &[String]) -> Arc<Voice> {
    let v = Voice::new(Box::new(default_files), 6);
    match arg(args, "--g2p").as_deref() {
        Some("espeak") => v.set_g2p(G2pMode::Espeak),
        Some("misaki") | None => v.set_g2p(G2pMode::Misaki),
        Some(x) => panic!("unknown g2p {x}"),
    }
    v
}

fn mb(b: u64) -> f64 {
    b as f64 / 1048576.0
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).cloned().unwrap_or_default();
    match cmd.as_str() {
        "clean-bench" => {
            for text in ["*a ".repeat(30_000), "a. ".repeat(50_000), "x".repeat(300_000)] {
                let t = Instant::now();
                clean_for_speech(&text);
                println!("{:.3}", t.elapsed().as_secs_f64());
            }
        }
        "phonemes" => {
            let v = voice(&args);
            let vn = arg(&args, "--voice").unwrap_or("af_heart".into());
            for t in positional(&args) {
                println!("{}", v.phonemes(&t, &vn)?);
            }
        }
        "misaki-file" => {
            // misaki-file <texts.json> <out.json>: [{"us": .., "gb": ..}] per text, raw misaki output
            let f = default_files()?;
            let es = yappr_tts::espeak::Espeak::global(&f.espeak_dll, &f.espeak_data)?;
            let g = yappr_tts::misaki::G2p::load(f.lexicon_dir.as_ref().expect("lexicon dir"))?;
            let p = positional(&args);
            let texts: Vec<String> = serde_json::from_str(&std::fs::read_to_string(&p[0])?)?;
            let t0 = std::time::Instant::now();
            let mut out = Vec::new();
            for t in &texts {
                out.push(serde_json::json!({"us": g.phonemize(t, false, es)?, "gb": g.phonemize(t, true, es)?}));
            }
            eprintln!("{} texts in {:.3}s", texts.len(), t0.elapsed().as_secs_f64());
            std::fs::write(&p[1], serde_json::to_string_pretty(&out)?)?;
        }
        "synth-time" => {
            // synth-time <text>...: median of 5 synth times per text (af_heart, 1.3x)
            let v = voice(&args);
            v.ensure_loaded()?;
            for t in positional(&args) {
                let mut ts: Vec<f64> = (0..5)
                    .map(|_| {
                        let t0 = std::time::Instant::now();
                        v.synth(&t, "af_heart", 1.3).ok();
                        t0.elapsed().as_secs_f64()
                    })
                    .collect();
                ts.sort_by(|a, b| a.partial_cmp(b).unwrap());
                println!("{:>3} chars  {:.3}s  {}", t.chars().count(), ts[2], t);
            }
        }
        "compare-audio" => compare_audio(&args)?,
        "render" => render(&args)?,
        "speak" => speak(&args)?,
        "mem" => mem(&args)?,
        "raw" => {
            // raw model output (no trim) for a text, espeak G2P, af_heart, speed 1.0
            let f = default_files()?;
            let es = yappr_tts::espeak::Espeak::global(&f.espeak_dll, &f.espeak_data)?;
            let p = positional(&args);
            let ph = yappr_tts::g2p::espeak_phonemes(es, &p[0], "en-us")?;
            let toks = yappr_tts::kokoro::tokenize(&ph)?;
            let st = yappr_tts::kokoro::Style::load(&f.voices_dir.join("af_heart.bin"))?;
            let threads: usize = arg(&args, "--threads").map(|s| s.parse().unwrap()).unwrap_or(6);
            let m = yappr_tts::kokoro::Model::load(&f.model, threads)?;
            let o = ort::session::RunOptions::new()?;
            let a = m.infer(&toks, st.row(toks.len()), 1.0, &o)?;
            let b = m.infer(&toks, st.row(toks.len()), 1.0, &o)?;
            println!("len {} {} same={}", a.len(), b.len(), a == b);
            let bytes: Vec<u8> = a.iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(&p[1], bytes)?;
            println!("{:?}", yappr_tts::kokoro::trim_bounds(&a));
        }
        _ => eprintln!("usage: see the header of src/bin/tts_tool.rs"),
    }
    Ok(())
}

fn compare_audio(args: &[String]) -> anyhow::Result<()> {
    let dir = std::path::PathBuf::from(&positional(args)[0]);
    let idx: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("index.json"))?)?;
    let v = Voice::new(Box::new(default_files), 6);
    v.set_g2p(G2pMode::Espeak);
    v.ensure_loaded()?;
    let (mut corrs, mut maxd, mut same_len, mut n) = (Vec::new(), 0f32, 0, 0);
    let mut worst = (1.0f64, String::new());
    for row in idx.as_array().unwrap() {
        let text = row["text"].as_str().unwrap();
        let bytes = std::fs::read(dir.join(row["file"].as_str().unwrap()))?;
        let py: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let rs = v.synth(text, row["voice"].as_str().unwrap(), row["speed"].as_f64().unwrap()).map_err(|e| anyhow::anyhow!("{e}"))?;
        let rsb: Vec<u8> = rs.iter().flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(dir.join(format!("rs_{}", row["file"].as_str().unwrap())), rsb)?;
        n += 1;
        if rs.len() == py.len() {
            same_len += 1;
        }
        // trim boundaries move in 512-sample steps: compare at the best of a few such offsets
        let mut c = -1f64;
        for lag in -4i64..=4 {
            let off = lag * 512;
            let (a, b): (&[f32], &[f32]) = if off >= 0 {
                (&rs[(off as usize).min(rs.len())..], &py[..])
            } else {
                (&rs[..], &py[((-off) as usize).min(py.len())..])
            };
            let m = a.len().min(b.len());
            if m < 2400 {
                continue;
            }
            let (a, b) = (&a[..m], &b[..m]);
            let ma = a.iter().map(|x| *x as f64).sum::<f64>() / m as f64;
            let mb_ = b.iter().map(|x| *x as f64).sum::<f64>() / m as f64;
            let (mut sab, mut saa, mut sbb, mut md) = (0f64, 0f64, 0f64, 0f32);
            for i in 0..m {
                let (x, y) = (a[i] as f64 - ma, b[i] as f64 - mb_);
                sab += x * y;
                saa += x * x;
                sbb += y * y;
                md = md.max((a[i] - b[i]).abs());
            }
            let cc = sab / (saa.sqrt() * sbb.sqrt()).max(1e-12);
            if cc > c {
                c = cc;
                if lag == 0 || cc > 0.9 {
                    maxd = maxd.max(md);
                }
            }
        }
        if c < worst.0 {
            worst = (c, text.to_string());
        }
        corrs.push(c);
    }
    corrs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = corrs.iter().sum::<f64>() / corrs.len() as f64;
    println!(
        "{{\"clips\": {n}, \"same_length\": {same_len}, \"corr_mean\": {mean:.6}, \"corr_min\": {:.6}, \"corr_median\": {:.6}, \"max_abs_diff\": {maxd:.6}, \"worst\": {:?}}}",
        corrs[0],
        corrs[corrs.len() / 2],
        worst.1
    );
    Ok(())
}

/// Renders text like the app reads it: clean -> chunks -> synth each chunk + its pause (scaled by speed).
fn render(args: &[String]) -> anyhow::Result<()> {
    let out = arg(args, "--out").expect("--out");
    let speed: f64 = arg(args, "--speed").map(|s| s.parse().unwrap()).unwrap_or(1.0);
    let vn = arg(args, "--voice").unwrap_or("af_heart".into());
    let text = std::fs::read_to_string(&positional(args)[0])?;
    let v = voice(args);
    v.ensure_loaded()?;
    let cleaned = clean_for_speech(&text);
    let mut audio: Vec<f32> = Vec::new();
    // shipped Reader chunking (natural opener) unless --plain (Python's chunking)
    let cs = if args.iter().any(|a| a == "--plain") { yappr_tts::chunks(&cleaned) } else { yappr_tts::chunks_natural(&cleaned) };
    for ch in cs {
        let a = v.synth(&ch.text, &vn, speed).map_err(|e| anyhow::anyhow!("{e}"))?;
        audio.extend(a);
        let pad = (yappr_tts::SR as f64 * ch.pause / speed.max(0.5)) as usize;
        audio.extend(std::iter::repeat(0f32).take(pad));
    }
    write_wav(&out, &audio)?;
    println!("{out}: {:.2}s", audio.len() as f64 / yappr_tts::SR as f64);
    Ok(())
}

pub fn write_wav(path: &str, audio: &[f32]) -> anyhow::Result<()> {
    let spec = hound::WavSpec { channels: 1, sample_rate: yappr_tts::SR, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(path, spec)?;
    for s in audio {
        w.write_sample(*s)?;
    }
    w.finalize()?;
    Ok(())
}

fn speak(args: &[String]) -> anyhow::Result<()> {
    let speed: f64 = arg(args, "--speed").map(|s| s.parse().unwrap()).unwrap_or(1.0);
    let vn = arg(args, "--voice").unwrap_or("af_heart".into());
    let v = voice(args);
    v.ensure_loaded()?;
    let r = yappr_tts::Reader::new(
        v,
        Box::new(move || vn.clone()),
        Box::new(move || speed),
        Box::new(|m| eprintln!("ERROR: {m}")),
        Box::new(|| false),
    );
    let text = positional(args).join(" ");
    let t0 = Instant::now();
    let ok = r.speak(&clean_for_speech(&text), Some(t0));
    while r.active() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let s = r.stats();
    println!(
        "{{\"ok\": {ok}, \"first_audio_s\": {:?}, \"first_synth_s\": {:?}, \"gaps\": {}, \"played_s\": {:.2}}}",
        s.first_audio_s,
        s.first_synth_s,
        s.underruns,
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}

fn mem(args: &[String]) -> anyhow::Result<()> {
    let (ws0, pv0) = yappr_tts::procmem::process_memory();
    let v = voice(args);
    v.ensure_loaded()?;
    let (ws1, pv1) = yappr_tts::procmem::process_memory();
    let text = (0..40).map(|i| format!("Sentence number {i} is an ordinary sentence of normal length for a reply, with a few clauses.")).collect::<Vec<_>>().join(" ");
    for ch in yappr_tts::chunks(&text) {
        v.synth(&ch.text, "af_heart", 1.3).map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    let (ws2, pv2) = yappr_tts::procmem::process_memory();
    println!(
        "{{\"g2p\": \"{:?}\", \"start_ws_mb\": {:.1}, \"start_private_mb\": {:.1}, \"ready_ws_mb\": {:.1}, \"ready_private_mb\": {:.1}, \"after_read_ws_mb\": {:.1}, \"after_read_private_mb\": {:.1}}}",
        v.g2p(),
        mb(ws0),
        mb(pv0),
        mb(ws1),
        mb(pv1),
        mb(ws2),
        mb(pv2)
    );
    Ok(())
}
