use anyhow::Result;
use serde_json::{json, Value};
use std::{
    env::{args, var},
    io::Write,
    sync::Arc,
    time::Instant,
};
use yappr_tts::*;
fn main() -> Result<()> {
    let mut voice = Voice::new(var("KOKORO")?, var("ORT_DYLIB_PATH")?, var("ESPEAK_DIR")?);
    if let Ok(file) = var("KOKORO_MODEL") {
        voice.model_file = file.into()
    }
    if let Ok(n) = var("TTS_THREADS") {
        voice.threads = n.parse()?
    }
    let voice = Arc::new(voice);
    let t = Instant::now();
    voice.ensure_loaded()?;
    println!("{}", json!({"model_load_s":t.elapsed().as_secs_f64()}));
    if args().nth(1).as_deref() == Some("voices") {
        for (id, _) in VOICES {
            let samples = voice.synth("Good morning.", id, 1.3)?;
            anyhow::ensure!(
                samples.len() > 2400
                    && samples.iter().all(|x| x.is_finite())
                    && samples.iter().any(|x| x.abs() > 0.01)
            );
            println!("{}", json!({"voice":id,"samples":samples.len()}));
        }
        let worker = voice.clone();
        let read = std::thread::spawn(move || {
            worker.synth(
                &"A longer sentence to cancel. ".repeat(5),
                DEFAULT_VOICE,
                1.0,
            )
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        let now = Instant::now();
        voice.cancel();
        let error = read.join().unwrap().unwrap_err();
        println!(
            "{}",
            json!({"cancel_s":now.elapsed().as_secs_f64(),"error":error.to_string()})
        );
        anyhow::ensure!(!voice.synth("New read.", DEFAULT_VOICE, 1.3)?.is_empty());
    }
    if args().nth(1).as_deref() == Some("play") {
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = Reader::new(
            voice.clone(),
            var("PORTAUDIO_DLL")?.into(),
            move |e| {
                let _ = tx.send(e);
            },
            || false,
        );
        let speed = args().nth(2).unwrap_or("1.3".into()).parse()?;
        let text = std::io::read_to_string(std::io::stdin())?;
        let start = Instant::now();
        anyhow::ensure!(
            reader.speak_at(&clean_for_speech(&text), DEFAULT_VOICE, speed, start),
            "{:?}",
            reader.error()
        );
        rx.recv_timeout(std::time::Duration::from_secs(1800))??;
        println!("{:?}", reader.stats());
    }
    if args().nth(1).as_deref() == Some("render") {
        for job in serde_json::from_reader::<_, Vec<Value>>(std::io::stdin())? {
            let mut file =
                std::io::BufWriter::new(std::fs::File::create(job["file"].as_str().unwrap())?);
            let speed = job["speed"].as_f64().unwrap() as f32;
            for c in chunks(&clean_for_speech(job["text"].as_str().unwrap())) {
                let mut audio = voice.synth(&c.text, DEFAULT_VOICE, speed)?;
                audio.resize(audio.len() + (c.pause * SR as f32 / speed) as usize, 0.);
                for sample in audio {
                    file.write_all(&sample.to_le_bytes())?
                }
            }
        }
    }
    if args().nth(1).as_deref() == Some("bench") {
        let items: Vec<Value> = serde_json::from_reader(std::io::stdin())?;
        let reader = Reader::manual(voice);
        for job in items {
            let speed = job["speed"].as_f64().unwrap() as f32;
            let start = Instant::now();
            let text = clean_for_speech(job["text"].as_str().unwrap());
            let clean = start.elapsed().as_secs_f64();
            reader.speak_at(&text, DEFAULT_VOICE, speed, start);
            let mut tick = Instant::now();
            while start.elapsed().as_secs_f64() < job["limit"].as_f64().unwrap()
                && reader.fill(&mut [0.; 240])
            {
                tick += std::time::Duration::from_millis(10);
                std::thread::sleep(tick.saturating_duration_since(Instant::now()));
            }
            reader.stop();
            let st = reader.stats();
            println!(
                "{}",
                json!({"speed":speed,"label":job["label"],"clean_s":clean,"first_audio_s":st.first_audio_s,"first_synth_s":st.first_synth_s,"gaps":st.underruns,"gap_s":st.underrun_s,"chunks":st.chunks,"error":reader.error(),"listened_s":start.elapsed().as_secs_f64()})
            );
        }
    }
    Ok(())
}
