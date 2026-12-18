//! Port of tests/test_audio.py (find_cut; trim_silence lives in yappr-core::dsp) plus recorder,
//! resampler, device-name and live device checks.
use super::*;
use std::process::Command;

/// A Python with the old Yappr's packages, for the interop checks (YAPPR_TEST_PYTHON); skipped without it.
fn py() -> String {
    std::env::var("YAPPR_TEST_PYTHON").unwrap_or_default()
}

/// Tests that read YAPPR_FAKE_MIC or open real devices run one at a time.
static AUDIO: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

fn tone(sec: f64, amp: f32) -> Vec<f32> {
    (0..(sec * SR as f64) as usize)
        .map(|i| amp * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / SR as f32).sin())
        .collect()
}
fn silence(sec: f64) -> Vec<f32> {
    vec![0.0; (sec * SR as f64) as usize]
}
fn cat(parts: &[Vec<f32>]) -> Vec<f32> {
    parts.concat()
}
fn cut(a: &[f32], min_len: usize) -> Option<usize> {
    find_cut(a, min_len, 2.5, 0.6, None)
}

#[test]
fn cuts_in_middle_of_real_pause() {
    let a = cat(&[tone(11.0, 0.3), silence(0.8), tone(1.0, 0.3)]);
    let c = cut(&a, 10 * SR).unwrap();
    assert!(11 * SR < c && (c as f64) < (11.8 * SR as f64));
}

#[test]
fn short_gap_is_not_a_pause() {
    let a = cat(&[tone(11.0, 0.3), silence(0.2), tone(1.0, 0.3)]);
    assert_eq!(cut(&a, 10 * SR), None);
}

#[test]
fn no_cut_before_min_len() {
    let a = cat(&[tone(3.0, 0.3), silence(1.0), tone(1.0, 0.3)]);
    assert_eq!(cut(&a, 10 * SR), None);
}

#[test]
fn prefers_longest_pause() {
    let a = cat(&[
        tone(10.5, 0.3),
        silence(0.5),
        tone(0.5, 0.3),
        silence(1.0),
        tone(0.3, 0.3),
    ]);
    let c = cut(&a, 10 * SR).unwrap() as f64;
    assert!((11.5 * SR as f64) < c && c < 12.5 * SR as f64);
}

#[test]
fn percentile_matches_numpy_linear() {
    assert_eq!(percentile(vec![1.0, 2.0, 3.0, 4.0], 50.0), 2.5);
    assert!((percentile((0..=100).map(|v| v as f32).collect(), 95.0) - 95.0).abs() < 1e-9);
    assert!((percentile(vec![0.0, 10.0], 95.0) - 9.5).abs() < 1e-6);
}

#[test]
fn recorder_hands_off_phrases_at_pauses_and_keeps_the_tail() {
    let segs: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let levels: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let (s2, l2) = (segs.clone(), levels.clone());
    let r = MicRecorder::new(
        move |l| l2.lock().push(l),
        move |seg| s2.lock().push(seg.len()),
        None,
        10.0,
    );
    let audio = cat(&[tone(11.0, 0.3), silence(0.8), tone(1.0, 0.3)]);
    for b in audio.chunks(BLOCK) {
        r.push_for_test(b);
    }
    let segs = segs.lock().clone();
    assert_eq!(segs.len(), 1);
    assert!(11 * SR < segs[0] && (segs[0] as f64) < (11.8 * SR as f64));
    assert!((r.duration() - 12.8).abs() < 1e-9);
    assert_eq!(r.full_audio().len(), audio.len());
    let tail = r.stop();
    assert_eq!(segs[0] + tail.len(), audio.len());
    let lv = levels.lock().clone();
    assert!((lv[0] - 0.3 / 2f32.sqrt()).abs() < 0.01);
    assert_eq!(*lv.last().unwrap(), 0.0); // stop reports silence
}

#[test]
fn recorder_cuts_a_breathless_run_anyway() {
    let n: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let n2 = n.clone();
    let r = MicRecorder::new(|_| {}, move |seg| n2.lock().push(seg.len()), None, 1.0);
    for b in tone(4.2, 0.3).chunks(BLOCK) {
        r.push_for_test(b);
    }
    assert_eq!(*n.lock(), vec![4 * SR + BLOCK]); // > 4 x segment_min without a pause
}

#[test]
fn resampler_passthrough_and_rate() {
    let mut p = Resampler::new(16_000);
    assert_eq!(p.process(&[0.1, 0.2]), vec![0.1, 0.2]);
    let mut r = Resampler::new(48_000);
    let x: Vec<f32> = (0..48_000)
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin())
        .collect();
    let y: Vec<f32> = x.chunks(4800).flat_map(|c| r.process(c)).collect();
    assert!((y.len() as i64 - 16_000).abs() <= 2, "{}", y.len());
    let amp = y[1000..15000].iter().fold(0f32, |m, v| m.max(v.abs()));
    assert!((amp - 1.0).abs() < 0.02, "{amp}");
}

/// The Rust Resampler gives the same samples as the Python one (skipped without the venv).
#[test]
fn resampler_matches_python() {
    if !std::path::Path::new(&py()).is_file() {
        return;
    }
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let code = "import numpy as np\nfrom yappr.meeting import Resampler\nfor rate in (44100, 48000):\n  r = Resampler(rate)\n  x = (np.sin(np.arange(rate) * 2*np.pi*997/rate) * 0.5 + np.sin(np.arange(rate)*0.37)*0.2).astype(np.float32)\n  out = np.concatenate([r.process(x[i:i+int(rate*0.1)+7]) for i in range(0, rate, int(rate*0.1)+7)])\n  print(rate, len(out), ' '.join(repr(float(v)) for v in out[::97]))\n";
    let out = Command::new(py())
        .args(["-c", code])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for line in String::from_utf8(out.stdout).unwrap().lines() {
        let mut parts = line.split(' ');
        let rate: u32 = parts.next().unwrap().parse().unwrap();
        let len: usize = parts.next().unwrap().parse().unwrap();
        let want: Vec<f32> = parts.map(|v| v.parse().unwrap()).collect();
        let x: Vec<f32> = (0..rate as usize)
            .map(|i| {
                let a = (i as f64 * 2.0 * std::f64::consts::PI * 997.0 / rate as f64).sin() * 0.5;
                let b = (i as f64 * 0.37).sin() * 0.2;
                (a + b) as f32
            })
            .collect();
        let step = (rate as f64 * 0.1) as usize + 7;
        let mut r = Resampler::new(rate);
        let got: Vec<f32> = x.chunks(step).flat_map(|c| r.process(c)).collect();
        assert_eq!(got.len(), len, "rate {rate}");
        let sampled: Vec<f32> = got.iter().step_by(97).copied().collect();
        let worst = sampled
            .iter()
            .zip(&want)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(worst < 2e-5, "rate {rate}: max diff {worst}");
    }
}

#[test]
fn saved_mme_names_match_wasapi_endpoints() {
    let devs = vec![
        ("Microphone (Realtek HD Audio Mic input)".to_string(), 1),
        (
            "Microphone Array (Intel® Smart Sound Technology for Digital Microphones)".to_string(),
            2,
        ),
    ];
    assert_eq!(
        match_mic("Microphone Array (Intel® Smart , MME", &devs).map(|d| d.1),
        Some(2)
    );
    assert_eq!(
        match_mic("Microphone (Realtek HD Audio Mi, MME", &devs).map(|d| d.1),
        Some(1)
    );
    assert_eq!(match_mic("", &devs).map(|d| d.1), None);
    assert_eq!(
        match_mic("Microsoft Sound Mapper - Input, MME", &devs).map(|d| d.1),
        None
    ); // = default
    assert_eq!(
        saved_device_name("Microphone (Realtek(R) Audio), MME"),
        "Microphone (Realtek(R) Audio)"
    );
}

/// input_devices() lists exactly what the Python app listed (skipped without the venv).
#[test]
fn input_devices_match_python_sounddevice() {
    let ours = input_devices();
    for d in &ours {
        assert!(d.ends_with(", MME") && d.chars().count() <= 31 + 5, "{d}");
    }
    if !std::path::Path::new(&py()).is_file() {
        return;
    }
    let code = "import json, sounddevice as sd\napi = next(i for i, a in enumerate(sd.query_hostapis()) if 'MME' in a['name'])\nprint(json.dumps(sorted({f\"{d['name']}, MME\" for d in sd.query_devices() if d['max_input_channels'] > 0 and d['hostapi'] == api})))";
    let out = Command::new(py()).args(["-c", code]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let want = String::from_utf8(out.stdout).unwrap();
    let ours_json = format!(
        "[{}]",
        ours.iter()
            .map(|s| json_str(s))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert_eq!(ours_json.trim(), want.trim());
    // and every real device name still finds its WASAPI endpoint
    let endpoints: Vec<(String, ())> = capture_endpoint_names()
        .into_iter()
        .map(|n| (n, ()))
        .collect();
    for d in ours
        .iter()
        .filter(|d| !d.starts_with("Microsoft Sound Mapper"))
    {
        assert!(match_mic(d, &endpoints).is_some(), "{d} has no endpoint");
    }
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    o.push_str(&format!("\\u{:04x}", u));
                }
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

#[test]
fn default_devices_signature_is_stable() {
    let a = default_devices_signature().unwrap();
    let b = default_devices_signature().unwrap();
    assert_eq!(a, b);
    // named exactly when Windows has such a device (build servers have no sound devices at all)
    let speakers = unsafe { windows::Win32::Media::Audio::waveOutGetNumDevs() } > 0;
    assert_eq!(
        (a.0.is_some(), a.1.is_some()),
        (speakers, !input_devices().is_empty()),
        "{a:?}"
    );
}

fn write_wav(path: &std::path::Path, audio: &[f32], rate: u32) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for v in audio {
        w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
}

fn tmpdir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("yappr-win-cap-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn fake_mic_plays_the_file_in_real_time_then_silence() {
    let _g = AUDIO.lock();
    let d = tmpdir("fakemic");
    let wav = d.join("mic.wav");
    write_wav(&wav, &tone(0.5, 0.3), 16_000);
    std::env::set_var("YAPPR_FAKE_MIC", &wav);
    let r = MicRecorder::new(|_| {}, |_| {}, None, 10.0);
    let t0 = std::time::Instant::now();
    r.start().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(900));
    let tail = r.stop();
    std::env::remove_var("YAPPR_FAKE_MIC");
    let dt = t0.elapsed().as_secs_f64();
    assert!(dt >= 0.9);
    assert!(
        r.duration() >= 0.6 && r.duration() <= 1.1,
        "{}",
        r.duration()
    );
    assert!(rms(&tail[..8000]) > 0.15 && rms(&tail[8000..]) == 0.0);
    // a file at another rate is refused
    write_wav(&wav, &tone(0.5, 0.3), 8_000);
    std::env::set_var("YAPPR_FAKE_MIC", &wav);
    assert!(r.start().is_err());
    std::env::remove_var("YAPPR_FAKE_MIC");
}

struct Collect(Mutex<Vec<f32>>);
impl TrackSink for Collect {
    fn write(&self, s: &[f32]) {
        self.0.lock().extend_from_slice(s);
    }
}

#[test]
fn file_capture_plays_both_tracks() {
    let d = tmpdir("filecap");
    write_wav(&d.join("mic.wav"), &tone(1.0, 0.3), 16_000);
    write_wav(&d.join("sys.wav"), &tone(1.5, 0.2), 16_000);
    let (m, s) = (
        Arc::new(Collect(Mutex::new(vec![]))),
        Arc::new(Collect(Mutex::new(vec![]))),
    );
    let mut fc = FileCapture::new(m.clone(), s.clone(), &d, 10.0).unwrap();
    assert_eq!(fc.devices()["mic"], "test recording");
    fc.start().unwrap();
    let t0 = std::time::Instant::now();
    while !fc.finished() && t0.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    fc.stop();
    assert_eq!(m.0.lock().len(), 16_000);
    assert_eq!(s.0.lock().len(), 24_000);
    assert!(t0.elapsed().as_secs_f64() < 1.0); // 10x speed
}

/// Manual check: records 3 s from the default microphone (opens the real mic).
#[test]
#[ignore = "records from the real microphone; run manually with --ignored"]
fn live_mic_records_three_seconds() {
    let _g = AUDIO.lock();
    let levels: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let l2 = levels.clone();
    let r = MicRecorder::new(move |l| l2.lock().push(l), |_| {}, None, 10.0);
    r.start().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(3));
    let tail = r.stop();
    let lv = levels.lock().clone();
    eprintln!(
        "live mic: {:.2} s recorded, {} level blocks, tail {} samples, RMS {:.5}, peak block RMS {:.5}",
        r.duration(),
        lv.len(),
        tail.len(),
        rms(&tail),
        lv.iter().fold(0f32, |a, b| a.max(*b))
    );
    assert!(r.duration() > 2.5 && r.duration() < 3.5);
    assert!(lv.len() >= 25);
    assert_eq!(tail.len() % BLOCK, 0); // whole 100 ms blocks
    assert!(!r.running());
}

/// Manual check: plays a 1 kHz tone on the default speakers and captures it through loopback.
#[test]
#[ignore = "plays a tone on the real speakers and opens the mic; run manually with --ignored"]
fn live_loopback_captures_a_played_tone() {
    let _g = AUDIO.lock();
    let d = tmpdir("loop");
    let wav = d.join("tone.wav");
    let rate = 48_000u32;
    let tone_1k: Vec<f32> = (0..rate as usize * 2)
        .map(|i| 0.3 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / rate as f32).sin())
        .collect();
    write_wav(&wav, &tone_1k, rate);
    let (m, s) = (
        Arc::new(Collect(Mutex::new(vec![]))),
        Arc::new(Collect(Mutex::new(vec![]))),
    );
    let mut cap = MeetingCapture::new(m.clone(), s.clone(), "");
    cap.start().unwrap();
    assert!(cap.healthy());
    let status = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "(New-Object Media.SoundPlayer '{}').PlaySync()",
                wav.display()
            ),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(cap.healthy());
    let devices = cap.devices();
    cap.stop();
    let sys = s.0.lock().clone();
    // Goertzel power at 1 kHz vs 700 Hz over the loudest second
    let goertzel = |x: &[f32], f: f32| {
        let w = 2.0 * std::f32::consts::PI * f / SR as f32;
        let (mut s1, mut s2) = (0f32, 0f32);
        for v in x {
            let s0 = v + 2.0 * w.cos() * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2).sqrt() / x.len() as f32
    };
    let best = sys
        .chunks(SR)
        .max_by(|a, b| rms(a).total_cmp(&rms(b)))
        .unwrap_or(&[]);
    eprintln!(
        "loopback: devices {:?}; sys {:.2} s, loudest-second RMS {:.4}, 1 kHz {:.4} vs 700 Hz {:.4}; mic {:.2} s",
        devices,
        sys.len() as f64 / SR as f64,
        rms(best),
        goertzel(best, 1000.0),
        goertzel(best, 700.0),
        m.0.lock().len() as f64 / SR as f64
    );
    assert!(rms(best) > 0.01, "no sound captured (speakers muted?)");
    assert!(goertzel(best, 1000.0) > 10.0 * goertzel(best, 700.0));
}

#[test]
fn another_microphone_than_the_chosen_one_is_noticed() {
    let chosen = "Microphone Array (Intel® Smart , MME";
    assert!(!is_another_mic(chosen, "Microphone Array (Intel® Smart Sound Technology)"));
    assert!(is_another_mic(chosen, "Headset (USB Audio)"));
    assert!(!is_another_mic("", "Headset (USB Audio)")); // "Windows default" is whatever it is
    assert!(!is_another_mic("Microsoft Sound Mapper - Input, MME", "Headset (USB Audio)"));
}
