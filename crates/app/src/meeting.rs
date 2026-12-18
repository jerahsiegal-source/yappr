use crate::{
    audio::{Meeting, MeetingEvent},
    engine::{Segment, Speech},
    runtime::App,
};
use anyhow::Result;
use chrono::Local;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    thread,
};
use yappr_core::{
    calendar_watch::{attendee_names, event_block, Event},
    cleanup::apply_dictionary,
    config::atomic_write,
    llm::{self, System},
    storage, Store,
};

type Row = (f32, &'static str, String);
fn matches(a: &[char], b: &[char]) -> usize {
    let mut best = (0, 0, 0);
    let mut lens = vec![0; b.len() + 1];
    for (i, x) in a.iter().enumerate() {
        let mut prev = 0;
        for (j, y) in b.iter().enumerate() {
            let n = if x == y { prev + 1 } else { 0 };
            prev = std::mem::replace(&mut lens[j + 1], n);
            if n > best.2 {
                best = (i + 1 - n, j + 1 - n, n)
            }
        }
    }
    let (i, j, n) = best;
    if n == 0 {
        0
    } else {
        n + matches(&a[..i], &b[..j]) + matches(&a[i + n..], &b[j + n..])
    }
}
pub(crate) fn merge([me, others]: [Vec<Segment>; 2]) -> Vec<Row> {
    let mut rows: Vec<_> = me
        .into_iter()
        .filter(|(s, e, t)| {
            !others.iter().any(|(a, b, u)| {
                if *a >= e + 1. || *b <= s - 1. {
                    return false;
                }
                let x: Vec<_> = t.to_lowercase().chars().collect();
                let y: Vec<_> = u.to_lowercase().chars().collect();
                10 * matches(&x, &y) > 3 * (x.len() + y.len())
            })
        })
        .map(|(s, e, t)| (s, e, "Me", t))
        .collect();
    rows.extend(others.into_iter().map(|(s, e, t)| (s, e, "Others", t)));
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Row> = vec![];
    let mut last = 0.;
    for (s, e, w, t) in rows {
        if let Some((_, _, text)) = out
            .last_mut()
            .filter(|(start, who, _)| *who == w && s - last <= 1.5 && e - *start <= 45.)
        {
            text.push(' ');
            text.push_str(&t)
        } else {
            out.push((s, w, t))
        }
        last = e;
    }
    out
}
pub fn client(store: &Store) -> llm::LlmClient {
    let s = store.settings();
    llm::make_llm(
        &s,
        store.vault.get_api_key(&s.llm_provider),
        store.root.join("usage.jsonl"),
    )
}
pub(crate) fn state(d: &Path) -> Value {
    fs::read(d.join("state.json"))
        .ok()
        .and_then(|x| serde_json::from_slice::<Value>(&x).ok())
        .filter(Value::is_object)
        .unwrap_or(json!({}))
}
pub(crate) fn summary_prompt(store: &Store, info: &Value) -> String {
    let mut terms = vec![];
    for name in store
        .dictionary()
        .into_iter()
        .map(|e| e.word)
        .chain(attendee_names(info))
    {
        if !terms.contains(&name) {
            terms.push(name)
        }
    }
    let mut prompt = include_str!("summary.txt").to_owned();
    if !terms.is_empty() {
        prompt += &format!("\nCorrect spellings of names/terms: {}", terms.join(", "))
    }
    prompt
}
pub fn summarize(d: &Path, store: &Store) -> Result<()> {
    let text = fs::read_to_string(d.join("transcript.md"))?.replace("\r\n", "\n");
    let info = &state(d)["event"];
    let head = format!(
        "{}\n\n{}",
        text.split("\n\n").take(2).collect::<Vec<_>>().join("\n\n"),
        event_block(info)
    );
    let lines = text
        .lines()
        .filter(|l| l.starts_with('['))
        .collect::<Vec<_>>();
    let llm = client(store);
    let body = if lines.is_empty() {
        "_No speech was captured._\n".into()
    } else if !llm.available() {
        "_No AI key set, so there's no summary yet. The full transcript is in transcript.md._\n"
            .into()
    } else {
        let prompt = summary_prompt(store, info);
        let model = store.settings().llm_summary_model;
        let result = llm.chat(
            System::Text(&prompt),
            &lines.join("\n").replace("**", ""),
            "meeting-summary",
            120.,
            (!model.is_empty()).then_some(model.as_str()),
            None,
        )?;
        format!(
            "{}\n\n---\nFull transcript: [transcript.md](transcript.md)\n",
            result.trim()
        )
    };
    atomic_write(&d.join("summary.md"), (head + &body).replace('\n', "\r\n"))?;
    Ok(())
}
fn background() {
    unsafe {
        use windows_sys::Win32::System::Threading::*;
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}
fn read(p: &Path) -> Result<Vec<f32>> {
    if !p.exists() {
        return Ok(vec![]);
    }
    Ok(claxon::FlacReader::open(p)?
        .samples()
        .map(|v| v.map(|n| n as f32 / 32768.))
        .collect::<Result<_, _>>()?)
}
pub(crate) struct Notes<'a> {
    dir: PathBuf,
    st: Value,
    store: &'a Store,
    engine: &'a dyn Speech,
    notes: Vec<Row>,
    carry: [(Vec<f32>, f32); 2],
}
impl<'a> Notes<'a> {
    pub(crate) fn new(dir: PathBuf, store: &'a Store, engine: &'a dyn Speech) -> Self {
        Self {
            st: state(&dir),
            dir,
            store,
            engine,
            notes: vec![],
            carry: Default::default(),
        }
    }
    fn save(&self) -> Result<()> {
        atomic_write(&self.dir.join("state.json"), serde_json::to_vec(&self.st)?)?;
        Ok(())
    }
    fn append(&self, mut rows: Vec<Row>) -> Result<()> {
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let dict = self.store.dictionary();
        let mut buf = String::new();
        for (s, w, t) in rows {
            let s = s as usize;
            let t = if w == "Note" {
                t
            } else {
                apply_dictionary(&t, &dict)
            };
            buf += &format!(
                "[{}:{:02}:{:02}] **{w}:** {t}\r\n\r\n",
                s / 3600,
                s / 60 % 60,
                s % 60
            );
        }
        fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.dir.join("transcript.md"))?
            .write_all(buf.as_bytes())?;
        Ok(())
    }
    fn piece(&mut self, i: usize, recover: bool, flush: bool) -> Result<[usize; 2]> {
        let mut counts = [0; 2];
        let dur = self.st["chunk_s"].as_f64().unwrap_or(300.) as f32;
        let start = i as f32 * dur;
        let paths = ["mic", "sys"].map(|name| self.dir.join(format!("audio/{name}_{i:04}.flac")));
        let done = self.st["chunks_done"].as_u64().unwrap_or(0) as usize;
        let mut failed: Vec<usize> =
            serde_json::from_value(self.st["failed_chunks"].clone()).unwrap_or_default();
        if flush || i >= done || failed.contains(&i) {
            let mut tracks = [vec![], vec![]];
            let mut next: [(Vec<f32>, f32); 2] = Default::default();
            for k in 0..2 {
                let mut audio = if flush {
                    vec![]
                } else if recover {
                    read(&paths[k]).unwrap_or_default()
                } else {
                    read(&paths[k])?
                };
                let mut base = start;
                let (prev, offset) = &self.carry[k];
                if !prev.is_empty() {
                    base = *offset;
                    audio.splice(..0, prev.iter().copied());
                }
                if audio.iter().any(|v| v.abs() > 0.003) {
                    let mut seg = self.engine.transcribe_segments(&audio)?;
                    if !recover
                        && !flush
                        && seg
                            .last()
                            .is_some_and(|v| v.1 > audio.len() as f32 / 16000. - 0.6)
                    {
                        let cs = seg.pop().unwrap().0;
                        next[k] = (
                            audio.split_off(((cs * 16000.) as usize).min(audio.len())),
                            base + cs,
                        );
                    }
                    tracks[k] = seg
                        .into_iter()
                        .map(|(a, b, t)| (base + a, base + b, t))
                        .collect();
                }
            }
            counts = tracks.each_ref().map(Vec::len);
            let mut rows = std::mem::take(&mut self.notes);
            rows.extend(merge(tracks));
            self.append(rows)?;
            self.carry = next;
            if flush {
                return Ok(counts);
            }
            failed.retain(|n| *n != i);
            self.st["failed_chunks"] = json!(failed);
            self.st["chunks_done"] = json!(done.max(i + 1));
            self.save()?;
        }
        for p in paths {
            if p.exists() {
                fs::remove_file(p)?
            }
        }
        Ok(counts)
    }
    fn complete(&mut self) -> Result<()> {
        if self.piece(0, false, true).is_err() {
            self.st["error"] = json!("final transcription failed");
            self.notes.push((
                self.carry[0].1.max(self.carry[1].1),
                "Note",
                "_(the last part could not be transcribed)_".into(),
            ));
            let rows = std::mem::take(&mut self.notes);
            self.append(rows)?;
        }
        self.finish(false)
    }
    fn finish(&mut self, recovered: bool) -> Result<()> {
        let result = summarize(&self.dir, self.store);
        let _ = fs::remove_dir(self.dir.join("audio"));
        self.st["finished"] = json!(true);
        if recovered {
            self.st["recovered"] = json!(true)
        } else if self.st["error"] != "final transcription failed" {
            self.st["error"] = json!(result
                .as_ref()
                .err()
                .map(|e| format!("summary failed: {e}")))
        }
        self.save()?;
        if recovered {
            Ok(())
        } else {
            result
        }
    }
    pub(crate) fn recover(&mut self) -> Result<()> {
        let ids: BTreeSet<usize> = fs::read_dir(self.dir.join("audio"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|p| {
                let name = p.file_name();
                let (track, n) = name.to_str()?.strip_suffix(".flac")?.split_once('_')?;
                if !matches!(track, "mic" | "sys") {
                    return None;
                }
                n.parse().ok()
            })
            .collect();
        let crashed = self.st["finished"] == false;
        let why = if crashed {
            "Yappr was closed during the call"
        } else {
            "a transcription error; retried"
        };
        let mut first = true;
        for i in ids {
            if first
                && (i >= self.st["chunks_done"].as_u64().unwrap_or(0) as usize
                    || self.st["failed_chunks"]
                        .as_array()
                        .is_some_and(|v| v.contains(&json!(i))))
            {
                self.notes.push((
                    i as f32 * self.st["chunk_s"].as_f64().unwrap_or(300.) as f32,
                    "Note",
                    format!("_(the part below was recovered after {why})_"),
                ));
                first = false;
            }
            self.piece(i, true, false)?;
        }
        self.finish(true)
    }
}
pub fn recover(app: &App, dirs: Vec<PathBuf>) {
    background();
    recover_each(&app.store, &*app.stt, dirs, |e| {
        app.error(format!("meeting recovery failed: {e}"))
    });
}
fn recover_each(
    store: &Store,
    stt: &dyn Speech,
    dirs: Vec<PathBuf>,
    on_error: impl Fn(anyhow::Error),
) {
    for dir in dirs {
        stt.pin();
        if let Err(e) = Notes::new(dir, store, stt).recover() {
            on_error(e)
        }
        stt.unpin();
    }
}
#[test]
fn recovery_isolates_failure_and_excludes_new_recordings() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::with_vault(
        root.path(),
        yappr_core::Vault(format!("AppTest-{}", rand::random::<u64>())),
    )
    .unwrap();
    let create = |name| {
        let dir = storage::new_meeting_dir(root.path(), name, None).unwrap();
        fs::write(dir.join("state.json"), r#"{"finished":false}"#).unwrap();
        fs::write(dir.join("transcript.md"), "# Meeting\n\nToday\n\n").unwrap();
        dir
    };
    let bad = create("A bad");
    let good = create("B good");
    let audio = bad.join("audio");
    fs::create_dir(&audio).unwrap();
    let mut t = crate::audio::track::Track::new(&audio, "mic", 1);
    t.write(&[0.2; 16000]).unwrap();
    t.close().unwrap();
    let done = create("Already transcribed");
    fs::write(
        done.join("state.json"),
        r#"{"finished":false,"chunks_done":1}"#,
    )
    .unwrap();
    fs::create_dir(done.join("audio")).unwrap();
    fs::copy(
        audio.join("mic_0000.flac"),
        done.join("audio/mic_0000.flac"),
    )
    .unwrap();
    fs::write(done.join("audio/mic_0001.flac"), b"broken").unwrap();
    let dirs = storage::unfinished_meetings(root.path());
    let live = create("Live");
    let errors = std::cell::Cell::new(0);
    recover_each(&store, &crate::engine::Fixture::default(), dirs, |_| {
        errors.set(errors.get() + 1)
    });
    assert_eq!(errors.get(), 1);
    assert_eq!(state(&done)["finished"], true);
    assert!(!done.join("audio").exists());
    assert!(!root.path().join("usage.jsonl").exists());
    assert!(audio.join("mic_0000.flac").exists());
    assert_eq!(state(&bad)["finished"], false);
    assert_eq!(state(&good)["finished"], true);
    assert_eq!(state(&live)["finished"], false);
    assert!(fs::read_to_string(good.join("summary.md"))
        .unwrap()
        .contains("_No speech was captured._"));
}
pub(crate) fn device_error(app: &App) {
    app.toast(
        "Your speakers or mic changed, and Yappr couldn't follow",
        6.,
    );
}
pub fn start(app: Arc<App>, event: Option<Event>) -> Result<Meeting> {
    let s = app.store.settings();
    let title = event
        .as_ref()
        .map(|e| e.title.as_str())
        .filter(|t| !t.is_empty())
        .unwrap_or("Meeting");
    let dir = storage::new_meeting_dir(Path::new(&s.meetings_dir), title, None)?;
    let now = Local::now();
    let mut st = json!({"title":title,"finished":false,"chunk_s":300,"failed_chunks":[],"started":now.format("%Y-%m-%dT%H:%M:%S").to_string()});
    if let Some(e) = &event {
        st["event"] = e.event_info()
    }
    fs::write(
        dir.join("transcript.md"),
        format!(
            "# {title}\r\n\r\n{}\r\n\r\n",
            now.format("%A, %B %d, %Y at %H:%M")
        ),
    )?;
    atomic_write(&dir.join("state.json"), serde_json::to_vec(&st)?)?;
    let (tx, rx) = mpsc::channel();
    let ui = app.clone();
    app.stt.pin();
    let capture = Meeting::start(dir.join("audio"), s.mic_device, 300, move |ev| match ev {
        MeetingEvent::Level(v) => {
            if !ui.recording() {
                ui.bar.level(v / 6.)
            }
        }
        MeetingEvent::WriteError => {
            ui.warn("meeting audio write failed, continuing capture");
            ui.toast(
                "Couldn't save some meeting audio. Check your disk space",
                6.,
            );
        }
        MeetingEvent::DeviceError => device_error(&ui),
        _ => {
            let _ = tx.send(ev);
        }
    });
    let capture = match capture {
        Ok(c) => c,
        Err(e) => {
            app.stt.unpin();
            let _ = fs::remove_dir_all(dir);
            return Err(e);
        }
    };
    let work = crate::runtime::Work::start(&app.finishing);
    thread::spawn(move || {
        background();
        let mut n = Notes::new(dir, &app.store, &*app.stt);
        for event in rx {
            match event {
                MeetingEvent::Note(t, msg) => n.notes.push((t as f32, "Note", msg)),
                MeetingEvent::Chunk(i) => match n.piece(i, false, false) {
                    Err(e) => {
                        n.st["failed_chunks"].as_array_mut().unwrap().push(json!(i));
                        n.st["chunks_done"] = json!(i + 1);
                        let _ = n.save();
                        let _=n.append(vec![(i as f32*300.,"Note",format!("_(this part could not be transcribed: {e}; its audio is kept and Yappr retries it next time it starts)_"))]);
                    }
                    Ok([me, others]) => app.log(format!(
                        "meeting chunk {i} transcribed ({me}+{others} segments)"
                    )),
                },
                _ => {}
            }
        }
        app.toast("Writing your meeting notes…", 6.);
        match n.complete() {
            Ok(()) => app.toast("✓ Meeting notes ready. Open Yappr to read them", 4.),
            Err(e) => {
                app.error(format!(
                    "meeting processing failed: {}",
                    yappr_core::llm::diagnostic(&e)
                ));
                app.toast("Couldn't finish the notes. Try again in Yappr → Notes", 5.)
            }
        }
        app.stt.unpin();
        drop(work);
    });
    Ok(capture)
}

#[test]
fn incremental_carry_and_silence() -> Result<()> {
    let d = tempfile::tempdir()?;
    let store = Store::with_vault(
        d.path(),
        yappr_core::Vault(format!("AppTest-{}", rand::random::<u64>())),
    )?;
    let dir = d.path().join("call");
    let audio = dir.join("audio");
    fs::create_dir_all(&audio)?;
    fs::write(dir.join("state.json"), r#"{"chunk_s":1}"#)?;
    fs::write(dir.join("transcript.md"), "# Call\n\nToday\n\n")?;
    let mut t = crate::audio::track::Track::new(&audio, "mic", 1);
    t.write(&[0.001; 16000])?;
    t.write(&[0.2; 16000])?;
    t.write(&[0.1; 16000])?;
    t.close()?;
    let engine = crate::engine::Fixture("hello".into(), Default::default());
    let mut n = Notes::new(dir.clone(), &store, &engine);
    for i in 0..3 {
        n.piece(i, false, false)?;
        assert_eq!(state(&dir)["chunks_done"], i + 1);
        assert!(!audio.join(format!("mic_{i:04}.flac")).exists());
        assert_eq!(n.carry[0].0.len(), i * 16000);
        assert!(!fs::read_to_string(dir.join("transcript.md"))?.contains("hello"));
    }
    assert_eq!(n.piece(3, false, true)?, [1, 0]);
    n.finish(false)?;
    let text = fs::read_to_string(dir.join("transcript.md"))?;
    assert_eq!(text.matches("hello").count(), 1);
    assert!(text.contains("[0:00:01] **Me:** hello"));
    assert!(!audio.exists());
    assert!(fs::read_to_string(dir.join("summary.md"))?.contains("No AI key set"));
    Ok(())
}

#[test]
fn fixes2_tail() -> Result<()> {
    let d = tempfile::tempdir()?;
    let store = Store::with_vault(
        d.path(),
        yappr_core::Vault(format!("AppTest-{}", rand::random::<u64>())),
    )?;
    let dir = d.path().join("call");
    fs::create_dir(&dir)?;
    fs::write(dir.join("state.json"), "{}")?;
    fs::write(
        dir.join("transcript.md"),
        "# Call\n\nToday\n\nEarlier words\n",
    )?;
    let engine = crate::engine::Fixture::default();
    let mut n = Notes::new(dir.clone(), &store, &engine);
    n.carry[0] = (vec![0.3; 16000], 0.);
    let _ = n.complete();
    assert_eq!(state(&dir)["finished"], true);
    assert!(state(&dir)["error"]
        .as_str()
        .unwrap()
        .contains("transcription"));
    assert!(fs::read_to_string(dir.join("transcript.md"))?.contains("Earlier words"));
    assert!(dir.join("summary.md").exists());
    Ok(())
}

#[test]
fn fixes2_paragraph() {
    let rows = merge([
        (0..10)
            .map(|i| ((i * 5) as f32, (i * 5 + 5) as f32, "word".into()))
            .collect(),
        vec![],
    ]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].2.split_whitespace().count(), 9);
    assert_eq!(rows[1].0, 45.);
}
