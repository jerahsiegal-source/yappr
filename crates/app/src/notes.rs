use anyhow::{ensure, Result};
use chrono::{DateTime, Local, Utc};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
use yappr_core::{calendar_watch::Event, storage, Store};
pub fn folder(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        Path::new(id).file_name().is_some_and(|name| name == id),
        "No such meeting"
    );
    let root = root.canonicalize()?;
    let d = root.join(id).canonicalize()?;
    ensure!(
        d.parent() == Some(root.as_path()) && d.is_dir(),
        "No such meeting"
    );
    Ok(d)
}
pub fn markdown(d: &Path, name: &str) -> String {
    fs::read_to_string(d.join(name))
        .unwrap_or_default()
        .replace("\r\n", "\n")
}
pub fn parse(md: &str) -> Value {
    let mut lines = md.lines();
    let title = lines
        .next()
        .filter(|l| l.starts_with('#'))
        .map(|l| l.trim_start_matches(['#', ' ']).trim())
        .unwrap_or("Meeting");
    let mut data = json!({"title":title,"when":""});
    let mut sections: Vec<Value> = vec![];
    let mut started = false;
    for l in lines.map(str::trim) {
        if l.is_empty() || l == "---" || l.starts_with("Full transcript:") {
            continue;
        }
        if let Some(h) = l.strip_prefix("## ") {
            started = true;
            sections.push(json!({"heading":h.trim(),"items":[]}));
            continue;
        }
        if !started {
            if let Some((k, v)) = l
                .strip_prefix("**")
                .and_then(|v| v.split_once(":**"))
                .filter(|(k, _)| matches!(*k, "With" | "Calendar" | "Call"))
            {
                let v = v.trim();
                data[k.to_lowercase()] = json!(v
                    .split_once("](")
                    .and_then(|(_, s)| s.strip_suffix(')'))
                    .unwrap_or(v));
                continue;
            }
            if data["when"] == "" && !l.starts_with('_') {
                data["when"] = json!(l)
            } else {
                sections.push(json!({"heading":"","items":[{"text":l.trim_matches('_')}]}))
            }
            continue;
        }
        let mut item = json!({"text":l});
        if let Some(t) = l
            .strip_prefix(['-', '*'])
            .filter(|s| s.starts_with(char::is_whitespace))
        {
            let t = t.trim_start();
            item["text"] = json!(t);
            if matches!(t.get(..3), Some("[ ]" | "[x]" | "[X]"))
                && t[3..].starts_with(char::is_whitespace)
            {
                item = json!({"text":t[3..].trim_start(),"done":!t.starts_with("[ ]")})
            }
        }
        sections.last_mut().unwrap()["items"]
            .as_array_mut()
            .unwrap()
            .push(item);
    }
    data["sections"] = json!(sections);
    data
}
pub fn detail(d: &Path, id: &str) -> Value {
    let mut data = if d.join("summary.md").exists() {
        parse(&markdown(d, "summary.md"))
    } else {
        json!({"title":id.get(16..).filter(|t|!t.is_empty()).unwrap_or("Meeting"),"when":"","sections":[{"heading":"","items":[{"text":"Notes are still being written…"}]}]})
    };
    data["id"] = json!(id);
    data["has_transcript"] = json!(d.join("transcript.md").exists());
    data
}
fn minutes(t: &str) -> Option<u64> {
    let mut parts = t.lines().rev().find(|s| s.starts_with('['))?[1..]
        .split_once(']')?
        .0
        .split(':')
        .map(|x| x.parse::<f64>().ok());
    Some(
        ((parts.next()?? * 60. + parts.next()?? + parts.next()?? / 60.).round_ties_even() as u64)
            .max(1),
    )
}
pub fn list(root: &Path, limit: usize) -> Vec<Value> {
    let mut dirs: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|p| p.path())
        .filter(|d| d.is_dir())
        .collect();
    dirs.sort();
    let name = regex::Regex::new(r"^(\d{4}-\d\d-\d\d) (\d\d)(\d\d) ?(.*)").unwrap();
    let check = regex::Regex::new(r"(?m)^\s*[-*]\s+\[[ xX]\]").unwrap();
    dirs.into_iter().rev().take(limit).filter_map(|d|{
 let id=d.file_name()?.to_str()?;
 let m=name.captures(id)?;
 Some(json!({"id":id,"date":&m[1],"time":format!("{}:{}",&m[2],&m[3]),"title":if m[4].is_empty(){"Meeting"}else{&m[4]},"steps":check.find_iter(&markdown(&d,"summary.md")).count(),"ready":d.join("summary.md").exists(),"minutes":minutes(&markdown(&d,"transcript.md"))}))
 }).collect()
}
pub fn dictations(store: &Store, limit: usize) -> Vec<Value> {
    storage::read_history(&store.root,limit).into_iter().enumerate().filter_map(|(i,h)|{
 let dt=DateTime::parse_from_rfc3339(h["ts"].as_str()?).ok()?.with_timezone(&Local);
 Some(json!({"i":i,"date":dt.date_naive().to_string(),"time":dt.format("%H:%M").to_string(),"text":h["text"].as_str().unwrap_or(""),"raw":h["raw"].as_str().unwrap_or(""),"ai":h["method"]=="llm","pasted":h["pasted"].as_bool().unwrap_or(true)}))
 }).collect()
}
pub fn today(store: &Store, next: Option<Event>) -> Value {
    let now = Local::now();
    let date = now.date_naive().to_string();
    let hist: Vec<_> = dictations(store, 500)
        .into_iter()
        .filter(|v| v["date"] == date)
        .collect();
    let calls: Vec<_> = list(Path::new(&store.settings().meetings_dir), 50)
        .into_iter()
        .filter(|v| v["date"] == date)
        .collect();
    let mut timeline:Vec<_>=hist.iter().take(30).map(|h|json!({"kind":"said","time":h["time"],"text":h["text"]})).chain(calls.iter().map(|m|json!({"kind":"notes","time":m["time"],"text":m["title"],"id":m["id"],"steps":m["steps"],"minutes":m["minutes"]}))).collect();
    timeline.sort_by(|a, b| b["time"].as_str().cmp(&a["time"].as_str()));
    json!({"words":hist.iter().map(|h|h["text"].as_str().unwrap_or("").split_whitespace().count()).sum::<usize>(),"dictations":hist.len(),"meetings":calls.len(),"timeline":timeline,"next_meeting":next.map(|e|json!({"title":e.title,"start":e.start.with_timezone(&Local).format("%H:%M").to_string(),"in_min":(e.start-Utc::now()).num_minutes().max(0)}))})
}
