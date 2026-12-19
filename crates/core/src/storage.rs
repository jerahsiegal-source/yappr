use crate::config::{atomic_write, load};
use chrono::{DateTime, Local, NaiveDateTime, SecondsFormat, Utc};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
static LOG: Mutex<()> = Mutex::new(());
pub const MEETING_MARKER: &str = ".yappr-meeting";
pub fn meeting_marker(dir: &Path) -> Option<PathBuf> {
    [MEETING_MARKER, ".murmur-meeting"]
        .map(|s| dir.join(s))
        .into_iter()
        .find(|p| p.exists())
}
pub fn append_record(path: &Path, mut rec: Value) -> io::Result<()> {
    // The Python JSONL format always places the timestamp first.
    #[derive(serde::Serialize)]
    struct Record {
        ts: Value,
        #[serde(flatten)]
        fields: Value,
    }
    let ts = rec
        .as_object_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "expected a JSON object"))?
        .remove("ts")
        .unwrap_or_else(|| json!(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false)));
    let rec = serde_json::to_string(&Record { ts, fields: rec })?;
    let _guard = LOG.lock().unwrap();
    writeln!(
        fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)?,
        "{rec}\r"
    )
}
pub fn append_history(root: &Path, rec: Value) -> io::Result<()> {
    append_record(&root.join("history.jsonl"), rec)
}
pub fn read_history(root: &Path, limit: usize) -> Vec<Value> {
    let Ok(f) = fs::File::open(root.join("history.jsonl")) else {
        return vec![];
    };
    let mut lines = VecDeque::new();
    for l in BufReader::new(f).lines().map_while(Result::ok) {
        if limit > 0 && lines.len() == limit {
            lines.pop_front();
        }
        lines.push_back(l)
    }
    lines
        .into_iter()
        .rev()
        .filter_map(|l| serde_json::from_str(&l).ok())
        .collect()
}
pub fn safe_name(title: &str) -> String {
    let clean = re!(r#"[<>:"/\\|?*\x00-\x1f]"#).replace_all(title, "");
    let name: String = re!(r"\s+")
        .replace_all(clean.trim().trim_end_matches('.'), " ")
        .chars()
        .take(60)
        .collect();
    if name.is_empty() {
        "Meeting".into()
    } else {
        name
    }
}
pub fn new_meeting_dir(
    root: &Path,
    title: &str,
    when: Option<NaiveDateTime>,
) -> io::Result<PathBuf> {
    let dt = when.unwrap_or_else(|| Local::now().naive_local());
    let base = format!("{} {}", dt.format("%Y-%m-%d %H%M"), safe_name(title));
    fs::create_dir_all(root)?;
    for n in 1.. {
        let p = root.join(if n == 1 {
            base.clone()
        } else {
            format!("{base} ({n})")
        });
        match fs::create_dir(&p) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            r => r?,
        }
        fs::write(
            p.join(MEETING_MARKER),
            dt.format("%Y-%m-%dT%H:%M:%S").to_string(),
        )?;
        return Ok(p);
    }
    unreachable!()
}
fn unfinished(d: &Path) -> bool {
    load(&d.join("state.json")).is_some_and(|v| v["finished"] == false)
}
fn children(p: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
}
pub fn unfinished_meetings(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<_> = children(root)
        .filter(|d| {
            meeting_marker(d).is_some()
                && (unfinished(d)
                    || children(&d.join("audio")).any(|p| {
                        p.extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("flac"))
                    }))
        })
        .collect();
    dirs.sort();
    dirs
}
fn created(p: &Path) -> Option<DateTime<Utc>> {
    if let Ok(s) = fs::read_to_string(p) {
        let s = s.trim();
        if let Ok(d) = DateTime::parse_from_rfc3339(s) {
            return Some(d.to_utc());
        }
        if let Ok(d) = s.parse::<NaiveDateTime>() {
            return d.and_local_timezone(Local).earliest().map(|d| d.to_utc());
        }
    }
    Some(p.metadata().ok()?.modified().ok()?.into())
}
pub fn purge(
    data: &Path,
    meetings: &Path,
    days: i32,
    now: Option<DateTime<Utc>>,
) -> io::Result<Value> {
    let now = now.unwrap_or_else(Utc::now);
    let age = i64::from(days.max(1)) * 86400;
    let mut h = 0;
    let mut m = 0;
    let hist = data.join("history.jsonl");
    {
        let _guard = LOG.lock().unwrap();
        if hist.exists() {
            let mut keep = String::new();
            for line in fs::read_to_string(&hist)?.lines() {
                let ts = serde_json::from_str::<Value>(line)
                    .ok()
                    .and_then(|v| DateTime::parse_from_rfc3339(v["ts"].as_str()?).ok());
                if ts.is_some_and(|t| {
                    now.timestamp_micros() - t.timestamp_micros() > age.saturating_mul(1000000)
                }) {
                    h += 1
                } else {
                    keep.push_str(line);
                    keep.push_str("\r\n")
                }
            }
            if h > 0 {
                atomic_write(&hist, keep)?
            }
        }
    }
    for d in children(meetings) {
        if d.is_symlink() {
            continue;
        }
        if let Some(t) = meeting_marker(&d).and_then(|p| created(&p)) {
            let secs = (now - t).num_milliseconds();
            if secs > age * 1000
                && (secs >= (age + 30 * 86400) * 1000 || !unfinished(&d))
                && fs::remove_dir_all(d).is_ok()
            {
                m += 1
            }
        }
    }
    Ok(json!({"history":h,"meetings":m}))
}
pub fn disk_usage(p: &Path) -> u64 {
    children(p)
        .filter(|p| !p.is_symlink())
        .map(|p| {
            if p.is_dir() {
                disk_usage(&p)
            } else {
                p.metadata().map_or(0, |m| m.len())
            }
        })
        .sum()
}
