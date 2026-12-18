//! cargo run -p yappr --example platform -- <mode> [page]
use serde_json::json;
use std::{
    env,
    path::PathBuf,
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};
use yappr::{
    audio,
    bar::{Action, Bar, Command, State},
    hotkeys::Hook,
    paste,
    pipe::Server,
    window,
};
fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(env::var("YAPPR_DATA_DIR")?);
    std::fs::create_dir_all(&root)?;
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_default();
    let page = args.next().unwrap_or_else(|| "today".into());
    match mode.as_str() {
        "--window" => window::run(&page)?,
        "window" | "pipe" => {
            let s = Server::start(fixture)?;
            if mode == "window" {
                s.spawn_window(&page)?.wait()?;
            } else {
                let status = std::process::Command::new(page)
                    .env("YAPPR_WINDOW_PIPE", &s.address)
                    .env("YAPPR_WINDOW_KEY", hex::encode(s.key))
                    .args(["-c", PYTHON_PROBE])
                    .status()?;
                anyhow::ensure!(status.success(), "Python RPC failed");
            }
        }
        "mic" => {
            let mut mic =
                audio::MicRecorder::start(String::new(), |v| println!("RMS {v}"), |_| {})?;
            sleep(Duration::from_secs(10));
            println!("{} samples", mic.stop()?.len())
        }
        "capture" => {
            let dir = root.join("audio");
            let mut m = audio::Meeting::start(dir, String::new(), 300, |e| {
                if !matches!(e, audio::MeetingEvent::Level(_)) {
                    println!("{e:?}")
                }
            })?;
            sleep(Duration::from_secs(10));
            m.stop()?
        }
        "paste" | "copy" => {
            println!("Focus a disposable Notepad document within 4 seconds");
            sleep(Duration::from_secs(4));
            let target = paste::foreground();
            anyhow::ensure!(paste::class(target) == "Notepad", "Notepad required");
            let before = paste::snapshot().unwrap();
            if mode == "paste" {
                anyhow::ensure!(
                    paste::paste_text("Yappr clipboard test", Some(target)),
                    "paste failed"
                );
                sleep(Duration::from_millis(1300));
            } else {
                let text = paste::copy_selection(None);
                println!(
                    "Selected {} characters",
                    text.unwrap_or_default().chars().count()
                )
            }
            anyhow::ensure!(
                paste::snapshot().as_ref() == Some(&before),
                "clipboard differs"
            );
            println!("clipboard restored")
        }
        "hotkeys" | "tray" | "idle" | "bar" => {
            anyhow::ensure!(
                env::var("YAPPR_TEST_CHORD").as_deref() == Ok("ctrl+shift"),
                "set YAPPR_TEST_CHORD=ctrl+shift"
            );
            let _hook = Hook::start(|event| println!("{event}"))?;
            if mode == "hotkeys" {
                std::io::stdin().read_line(&mut String::new())?;
                return Ok(());
            }
            let (bar, events) = Bar::start(None, true)?;
            if mode == "bar" {
                bar.level(0.04);
                for (label, state) in [
                    ("idle", State::Idle),
                    ("listening", State::Listening),
                    ("handsfree", State::Handsfree),
                    ("processing", State::Processing),
                    ("meeting", State::Meeting(Instant::now())),
                    ("countdown", State::Idle),
                ] {
                    if label == "countdown" {
                        bar.send(Command::Next(Some((
                            "Design sync".into(),
                            SystemTime::now() + Duration::from_secs(330),
                        ))))
                    }
                    bar.send(Command::State(state));
                    sleep(Duration::from_millis(950));
                    println!("{label}");
                    sleep(Duration::from_millis(1400))
                }
            } else if mode == "idle" {
                sleep(Duration::from_secs(75))
            } else {
                bar.send(Command::Balloon("Yappr".into(), "Ready".into()));
                for a in events {
                    println!("{a:?}");
                    if a == Action::Quit {
                        break;
                    }
                }
            }
        }
        _ => anyhow::bail!("see examples/README.md for modes"),
    }
    Ok(())
}

const PYTHON_PROBE: &str = r#"from multiprocessing.connection import Client
import os
with Client(os.environ['YAPPR_WINDOW_PIPE'],family='AF_PIPE',authkey=bytes.fromhex(os.environ['YAPPR_WINDOW_KEY'])) as c:
 c.send(('echo',['Yappr', {'x': True}]))
 assert c.recv()==('ok',['Yappr', {'x': True}])
 print('Python AF_PIPE interoperability passed')"#;

fn fixture(method: &str, args: Vec<serde_json::Value>) -> Result<serde_json::Value, String> {
    Ok(match method {
        "state" => json!({
            "settings":{"llm_provider":"claude","read_speed":1.0,"retention_days":30},
            "has_key":{},"voices":{},"onboarded":true,"dictionary":[],"google":{}
        }),
        "take_page" => json!(""),
        "today" => json!({"timeline":[],"words":0,"dictations":0,"meetings":0,"minutes":0}),
        "meetings" | "microphones" | "dictations" => json!([]),
        "usage" => json!({"calls":0,"usd":0,"projected_month_usd":0}),
        "echo" => json!(args),
        _ => json!(null),
    })
}
