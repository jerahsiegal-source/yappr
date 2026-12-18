//! Where things are kept, and when they are deleted (port of yappr/storage.py).
//!
//! - Dictation history: <data>/history.jsonl (local only; used for "paste last", review, cost checks)
//! - Meetings: <meetings_dir>/<YYYY-MM-DD HHMM> <title>/{summary.md, transcript.md}
//!   Plain Markdown so it can be searched, copied, exported, or synced (e.g. a Google Drive folder).
//! - Retention: anything older than `retention_days` is deleted (history lines, meeting folders,
//!   leftover audio).

use crate::pyfmt;
use chrono::NaiveDateTime;
use parking_lot::Mutex;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

static LOCK: Mutex<()> = Mutex::new(());

/// Only folders with this file are ever auto-deleted.
pub const MEETING_MARKER: &str = ".yappr-meeting";
/// Written by Murmur, the app's old name.
pub const LEGACY_MEETING_MARKER: &str = ".murmur-meeting";

/// The marker file that says Yappr (or Murmur) created this meeting folder, if any.
pub fn meeting_marker(d: &Path) -> Option<PathBuf> {
    [MEETING_MARKER, LEGACY_MEETING_MARKER].iter().map(|n| d.join(n)).find(|p| p.exists())
}

/// Append one record (a JSON object) to history.jsonl, with "ts" (UTC, seconds) first.
pub fn append_history(data_dir: &Path, rec: Value) -> anyhow::Result<()> {
    let mut out = Map::new();
    out.insert("ts".into(), Value::String(pyfmt::utc_now_iso()));
    let Value::Object(rec) = rec else { anyhow::bail!("a history record must be a JSON object") };
    for (k, v) in rec {
        out.insert(k, v);
    }
    let line = pyfmt::dumps(&Value::Object(out), false) + "\n";
    let _g = LOCK.lock();
    pyfmt::append_text(&data_dir.join("history.jsonl"), &line)?;
    Ok(())
}

/// The last `limit` history records, newest first (unreadable lines skipped).
pub fn read_history(data_dir: &Path, limit: usize) -> Vec<Value> {
    let Ok(text) = pyfmt::read_text(&data_dir.join("history.jsonl")) else { return vec![] };
    let lines = pyfmt::splitlines(&text);
    let from = lines.len().saturating_sub(limit);
    let mut out: Vec<Value> = lines[from..].iter().filter_map(|l| serde_json::from_str(l).ok()).collect();
    out.reverse();
    out
}

/// A folder-name-safe version of a meeting title (at most 60 characters, never empty).
pub fn safe_name(title: &str) -> String {
    let t: String = title.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\x1f')).collect();
    let t = t.trim().trim_end_matches('.');
    let mut out = String::new();
    let mut in_ws = false;
    for c in t.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
            }
            in_ws = true;
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    let out: String = out.chars().take(60).collect();
    if out.is_empty() { "Meeting".into() } else { out }
}

/// Create `<meetings_dir>/<YYYY-MM-DD HHMM> <title>` (now, local time) with its marker.
pub fn new_meeting_dir(meetings_dir: &Path, title: &str) -> anyhow::Result<PathBuf> {
    new_meeting_dir_at(meetings_dir, title, None)
}

/// `new_meeting_dir` at a given local time (or "... (2)", "... (3)" if taken).
pub fn new_meeting_dir_at(meetings_dir: &Path, title: &str, when: Option<NaiveDateTime>) -> anyhow::Result<PathBuf> {
    let when = when.unwrap_or_else(|| chrono::Local::now().naive_local());
    let base = meetings_dir.join(format!("{} {}", when.format("%Y-%m-%d %H%M"), safe_name(title)));
    let mut p = base.clone();
    let mut i = 2;
    while p.exists() {
        p = PathBuf::from(format!("{} ({i})", base.display()));
        i += 1;
    }
    fs::create_dir_all(p.parent().unwrap_or(meetings_dir))?;
    fs::create_dir(&p)?;
    pyfmt::write_text(&p.join(MEETING_MARKER), &when.format("%Y-%m-%dT%H:%M:%S").to_string())?;
    Ok(p)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Removed {
    pub history: usize,
    pub meetings: usize,
}

/// Delete history lines and meeting folders older than retention_days. Returns counts.
pub fn purge(data_dir: &Path, meetings_dir: &Path, retention_days: i64) -> Removed {
    purge_at(data_dir, meetings_dir, retention_days, None)
}

/// `purge` as of `now` (a Unix time; default: now).
pub fn purge_at(data_dir: &Path, meetings_dir: &Path, retention_days: i64, now: Option<f64>) -> Removed {
    let now = now.filter(|n| *n != 0.0).unwrap_or_else(unix_now);
    let retention_days = retention_days.max(1); // never "0 = delete everything"
    let cutoff = now - retention_days as f64 * 86400.0;
    let mut removed = Removed::default();

    let hist = data_dir.join("history.jsonl");
    if hist.exists() {
        let _g = LOCK.lock();
        if let Ok(text) = pyfmt::read_text(&hist) {
            let mut keep = Vec::new();
            for line in pyfmt::splitlines(&text) {
                let ts = serde_json::from_str::<Value>(line)
                    .ok()
                    .and_then(|v| v.get("ts").and_then(Value::as_str).map(str::to_string))
                    .and_then(|s| pyfmt::fromisoformat(&s));
                // a naive time can't be compared with the aware cutoff: Python keeps the line
                if let Some(pyfmt::IsoDateTime::Aware(t)) = ts {
                    let t = t.timestamp() as f64 + t.timestamp_subsec_micros() as f64 / 1e6;
                    if t < cutoff {
                        removed.history += 1;
                        continue;
                    }
                }
                keep.push(line);
            }
            if removed.history > 0 {
                let body = keep.join("\n") + if keep.is_empty() { "" } else { "\n" };
                let _ = pyfmt::write_text(&hist, &body);
            }
        }
    }

    if meetings_dir.exists() {
        if let Ok(rd) = fs::read_dir(meetings_dir) {
            for d in rd.flatten().map(|e| e.path()) {
                let marker = if d.is_dir() { meeting_marker(&d) } else { None };
                let Some(marker) = marker else { continue }; // never touch folders we didn't create
                let created = pyfmt::read_text(&marker)
                    .ok()
                    .and_then(|s| pyfmt::fromisoformat(s.trim()))
                    .and_then(|t| t.timestamp())
                    .or_else(|| mtime(&marker));
                let Some(created) = created else { continue };
                if created < cutoff {
                    if unfinished(&d) && created > cutoff - 30.0 * 86400.0 {
                        continue; // a call still recording / awaiting recovery: 30 extra days to finish it
                    }
                    let _ = fs::remove_dir_all(&d);
                    removed.meetings += 1;
                }
            }
        }
    }
    if removed.history > 0 || removed.meetings > 0 {
        log::info!("retention purge: {{'history': {}, 'meetings': {}}}", removed.history, removed.meetings);
    }
    removed
}

fn unix_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn mtime(p: &Path) -> Option<f64> {
    let m = fs::metadata(p).ok()?.modified().ok()?;
    Some(m.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64())
}

/// state.json says the call isn't finished (still recording or awaiting recovery).
pub fn unfinished(d: &Path) -> bool {
    pyfmt::read_text(&d.join("state.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().and_then(|o| o.get("finished").cloned()))
        == Some(Value::Bool(false))
}

/// Total size of the files under `path` (0 if it doesn't exist).
pub fn disk_usage(path: &Path) -> u64 {
    fn walk(p: &Path) -> u64 {
        let Ok(rd) = fs::read_dir(p) else { return 0 };
        let mut n = 0;
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                n += walk(&e.path());
            } else if let Ok(m) = fs::metadata(e.path()) {
                if m.is_file() {
                    n += m.len();
                }
            }
        }
        n
    }
    if path.exists() { walk(path) } else { 0 }
}

#[cfg(test)]
pub(crate) fn tmp_dir(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("yappr-{tag}-{}-{}", std::process::id(), rand::random::<u32>()));
    fs::create_dir_all(&p).unwrap();
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Local, Utc};
    use serde_json::json;

    #[test]
    fn purge_removes_old_history_and_meetings_only() {
        let t = tmp_dir("st");
        let (data, meetings) = (t.join("data"), t.join("meetings"));
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&meetings).unwrap();
        let now = Utc::now();
        let lines = [
            json!({"ts": (now - Duration::days(100)).to_rfc3339(), "text": "old"}),
            json!({"ts": (now - Duration::days(5)).to_rfc3339(), "text": "new"}),
        ];
        fs::write(data.join("history.jsonl"), lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n") + "\n").unwrap();
        let old = new_meeting_dir_at(&meetings, "Old call", Some(Local::now().naive_local() - Duration::days(91))).unwrap();
        let new = new_meeting_dir_at(&meetings, "New call", Some(Local::now().naive_local() - Duration::days(2))).unwrap();
        let mine = meetings.join("my own folder"); // not created by Yappr: must never be deleted
        fs::create_dir(&mine).unwrap();
        fs::write(old.join("transcript.md"), "x").unwrap();

        let removed = purge(&data, &meetings, 90);

        assert_eq!(removed, Removed { history: 1, meetings: 1 });
        assert!(!old.exists() && new.exists() && mine.exists());
        let left: Vec<String> = fs::read_to_string(data.join("history.jsonl"))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap()["text"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(left, vec!["new"]);
    }

    #[test]
    fn meeting_dir_names_are_safe_and_unique() {
        let t = tmp_dir("st");
        let a = new_meeting_dir(&t, "Client: \"Q4\" plan / review?").unwrap();
        let b = new_meeting_dir(&t, "Client: \"Q4\" plan / review?").unwrap();
        assert!(a != b && a.exists() && b.exists());
        let name: Vec<char> = a.file_name().unwrap().to_string_lossy().chars().collect();
        let tail: String = name[16..].iter().collect();
        assert!(!tail.contains(':') && !name.contains(&'?') && !name.contains(&'/'));
        assert!(a.join(MEETING_MARKER).exists());
    }

    #[test]
    fn history_roundtrip() {
        let t = tmp_dir("st");
        for text in ["one", "two"] {
            append_history(&t, json!({"text": text})).unwrap();
        }
        let h: Vec<_> = read_history(&t, 200).iter().map(|h| h["text"].as_str().unwrap().to_string()).collect();
        assert_eq!(h, vec!["two", "one"]);
        // Python's json.dumps(rec, ensure_ascii=False) layout, ts first
        let raw = pyfmt::read_text(&t.join("history.jsonl")).unwrap();
        assert!(raw.starts_with("{\"ts\": \"") && raw.contains("+00:00\", \"text\": \"one\"}\n"));
    }

    #[test]
    fn zero_retention_is_clamped_and_unfinished_calls_survive() {
        let t = tmp_dir("st");
        let (data, meetings) = (t.join("data"), t.join("meetings"));
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&meetings).unwrap();
        let today = new_meeting_dir(&meetings, "Today").unwrap();
        let recording = new_meeting_dir_at(&meetings, "Still recording", Some(Local::now().naive_local() - Duration::days(2))).unwrap();
        fs::write(recording.join("state.json"), r#"{"finished": false}"#).unwrap();
        let removed = purge(&data, &meetings, 0); // 0 must not mean "delete everything"
        assert!(today.exists() && removed.meetings == 0);
        let _ = purge(&data, &meetings, 1);
        assert!(recording.exists()); // unfinished: kept for recovery even though past retention
    }

    #[test]
    fn safe_name_rules() {
        assert_eq!(safe_name("  a  \u{a0} b.. "), "a b");
        assert_eq!(safe_name("a\tb"), "ab"); // control characters are removed, like Python
        assert_eq!(safe_name("???"), "Meeting");
        assert_eq!(safe_name(&"x".repeat(80)).len(), 60);
    }

    #[test]
    fn disk_usage_counts_files() {
        let t = tmp_dir("st");
        fs::create_dir_all(t.join("a/b")).unwrap();
        fs::write(t.join("a/b/x"), "12345").unwrap();
        fs::write(t.join("y"), "12").unwrap();
        assert_eq!(disk_usage(&t), 7);
        assert_eq!(disk_usage(&t.join("nope")), 0);
    }

    #[test]
    fn murmur_meeting_folders_still_recognised() {
        let t = tmp_dir("st");
        let d = t.join("2026-01-01 0900 Old call");
        fs::create_dir(&d).unwrap();
        fs::write(d.join(".murmur-meeting"), "2026-01-01T09:00:00").unwrap();
        fs::write(d.join("state.json"), r#"{"finished": false}"#).unwrap();
        assert_eq!(meeting_marker(&d), Some(d.join(".murmur-meeting")));
        assert_eq!(crate::meeting_text::unfinished_meetings(&t), vec![d]);
    }
}
