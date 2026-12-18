//! Meeting-start prompts from your calendar (port of yappr/calendar_watch.py).
//!
//! Two sources, both read-only (nothing is ever sent back):
//! - Google Calendar, when you've clicked Connect (see google.rs). Also gives attendees and the Meet link.
//! - Otherwise a private iCal address (any calendar that offers one: Outlook, iCloud, Google...).
//!
//! Polls every few minutes, and asks — never starts recording by itself.
//!
//! The iCal expansion reproduces what the Python app got from icalendar 7 + recurring_ical_events 3
//! (+ dateutil's rrule): RRULE/RDATE/EXDATE, RECURRENCE-ID overrides (incl. RANGE=THISANDFUTURE),
//! TZID by IANA name, Windows name, "globally unique" /vendor/Olson names or the file's own VTIMEZONE,
//! floating times as local time, all-day events skipped, TRANSPARENT and CANCELLED skipped.

use anyhow::{anyhow, bail, Result};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use parking_lot::{Condvar, Mutex};
use serde::Serialize;
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

// ------------------------------------------------------------------------------------------- events

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Attendee {
    pub name: String,
    pub email: String,
    pub me: bool,
}

/// One meeting. Same keys as the Python dict; iCal events have no attendees and empty links.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub uid: String,
    pub title: String,
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
    pub attendees: Vec<Attendee>,
    pub meet_link: String,
    pub html_link: String,
}

pub const EVENTS_URL: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";
pub const SKIP_TYPES: &[&str] = &["outOfOffice", "focusTime", "workingLocation", "birthday"];

/// The Google account as the calendar needs it (implemented by google::GoogleAccount).
pub trait JsonGetter: Send + Sync {
    /// GET `url` with query `params`, parsed JSON.
    fn get_json(&self, url: &str, params: &[(String, String)]) -> Result<Value>;
    /// Whether the account is connected; the watcher uses Google instead of the iCal link only while it is.
    fn connected(&self) -> bool {
        true
    }
}

fn rfc3339(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Timed meetings from the primary Google Calendar that you haven't declined.
pub fn google_events(account: &dyn JsonGetter, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Vec<Event>> {
    let params: Vec<(String, String)> = [
        ("timeMin", rfc3339(start)),
        ("timeMax", rfc3339(end)),
        ("singleEvents", "true".to_string()),
        ("orderBy", "startTime".to_string()),
        ("maxResults", "50".to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let data = account.get_json(EVENTS_URL, &params)?;
    let items = match data.get("items") {
        Some(Value::Array(a)) => a.clone(),
        _ => vec![],
    };
    Ok(parse_google_events(&items))
}

/// Python truthiness of a JSON value (missing = false).
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// Python `str(value)` of a JSON value.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

fn get_str(o: &Value, key: &str) -> String {
    o.get(key).map(py_str).unwrap_or_default()
}

/// `datetime.isoformat()` of a wall time with a UTC offset in seconds.
fn isoformat(wall: NaiveDateTime, offset_s: i32) -> String {
    let mut s = wall.format("%Y-%m-%dT%H:%M:%S").to_string();
    let us = wall.and_utc().timestamp_subsec_micros();
    if us != 0 {
        s.push_str(&format!(".{us:06}"));
    }
    let sign = if offset_s < 0 { '-' } else { '+' };
    let a = offset_s.unsigned_abs();
    s.push_str(&format!("{sign}{:02}:{:02}", a / 3600, (a % 3600) / 60));
    let secs = a % 60;
    if secs != 0 {
        s.push_str(&format!(":{secs:02}"));
    }
    s
}

/// The local UTC offset (seconds) for a local wall time, like Python's `naive.astimezone()` (fold=0).
fn local_offset(wall: NaiveDateTime) -> i32 {
    use chrono::LocalResult;
    match chrono::Local.offset_from_local_datetime(&wall) {
        LocalResult::Single(o) => o.fix().local_minus_utc(),
        LocalResult::Ambiguous(a, b) => a.fix().local_minus_utc().max(b.fix().local_minus_utc()),
        LocalResult::None => chrono::Local
            .offset_from_local_datetime(&(wall - Duration::hours(3)))
            .earliest()
            .map(|o| o.fix().local_minus_utc())
            .unwrap_or(0),
    }
}

/// `datetime.fromisoformat(s.replace("Z", "+00:00")).astimezone(timezone.utc)`.
fn parse_iso_utc(s: &str) -> Option<DateTime<Utc>> {
    let s = s.replace('Z', "+00:00");
    if let Ok(d) = DateTime::parse_from_rfc3339(&s) {
        return Some(d.with_timezone(&Utc));
    }
    for f in ["%Y-%m-%dT%H:%M:%S%.f%:z", "%Y-%m-%d %H:%M:%S%.f%:z", "%Y-%m-%dT%H:%M%:z"] {
        if let Ok(d) = DateTime::parse_from_str(&s, f) {
            return Some(d.with_timezone(&Utc));
        }
    }
    for f in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(n) = NaiveDateTime::parse_from_str(&s, f) {
            return Some((n - Duration::seconds(local_offset(n) as i64)).and_utc());
        }
    }
    None
}

/// Google Calendar API items -> meetings: timed, not cancelled/free/declined/out-of-office, sorted by start.
pub fn parse_google_events(items: &[Value]) -> Vec<Event> {
    let mut out = Vec::new();
    let empty = Value::Object(Default::default());
    for it in items {
        let start_obj = it.get("start").filter(|v| truthy(Some(v))).unwrap_or(&empty);
        let st = start_obj.get("dateTime");
        if !truthy(st) {
            continue; // all-day
        }
        if it.get("status").and_then(Value::as_str) == Some("cancelled")
            || it.get("transparency").and_then(Value::as_str) == Some("transparent")
        {
            continue;
        }
        if let Some(t) = it.get("eventType").and_then(Value::as_str) {
            if SKIP_TYPES.contains(&t) {
                continue;
            }
        }
        let people: Vec<&Value> = match it.get("attendees") {
            Some(Value::Array(a)) => a.iter().filter(|a| !truthy(a.get("resource"))).collect(),
            _ => vec![],
        };
        if people.iter().any(|a| truthy(a.get("self")) && a.get("responseStatus").and_then(Value::as_str) == Some("declined")) {
            continue;
        }
        let Some(start) = st.map(py_str).as_deref().and_then(parse_iso_utc) else { continue };
        let end_obj = it.get("end").filter(|v| truthy(Some(v))).unwrap_or(&empty);
        let en = end_obj.get("dateTime");
        let end = if truthy(en) { en.map(py_str).as_deref().and_then(parse_iso_utc) } else { None };
        let meet = if truthy(it.get("hangoutLink")) {
            py_str(&it["hangoutLink"])
        } else {
            let eps = it.get("conferenceData").filter(|v| truthy(Some(v))).and_then(|c| c.get("entryPoints"));
            match eps {
                Some(Value::Array(a)) => a
                    .iter()
                    .find(|e| e.get("entryPointType").and_then(Value::as_str) == Some("video") && truthy(e.get("uri")))
                    .map(|e| py_str(&e["uri"]))
                    .unwrap_or_default(),
                _ => String::new(),
            }
        };
        let title = if truthy(it.get("summary")) { py_str(&it["summary"]) } else { "Meeting".to_string() };
        out.push(Event {
            uid: format!("g:{}{}", get_str(it, "id"), isoformat(start.naive_utc(), 0)),
            title,
            start,
            end,
            attendees: people
                .iter()
                .map(|a| Attendee { name: get_str(a, "displayName"), email: get_str(a, "email"), me: truthy(a.get("self")) })
                .collect(),
            meet_link: meet,
            html_link: get_str(it, "htmlLink"),
        });
    }
    out.sort_by_key(|e| e.start);
    out
}

/// Download an iCal file (`webcal://` means https), or read a local file (for testing).
pub fn fetch_ics(url: &str, timeout_s: f64) -> Result<Vec<u8>> {
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("webcal://") {
        let url = url.replacen("webcal://", "https://", 1);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs_f64(timeout_s.max(0.001))))
            .build()
            .into();
        let mut resp = agent.get(&url).call().map_err(|e| match e {
            ureq::Error::StatusCode(code) => {
                let reason = ureq::http::StatusCode::from_u16(code).ok().and_then(|c| c.canonical_reason()).unwrap_or("");
                anyhow!("HTTP Error {code}: {reason}")
            }
            other => anyhow!("{other}"),
        })?;
        return Ok(resp.body_mut().with_config().limit(256 * 1024 * 1024).read_to_vec()?);
    }
    let path = url.strip_prefix("file:///").unwrap_or(url);
    Ok(std::fs::read(path)?)
}

// ---------------------------------------------------------------------------------------- iCal parse

#[derive(Clone, Debug)]
struct Prop {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Prop {
    fn param(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, Debug, Default)]
struct Comp {
    name: String,
    props: Vec<Prop>,
    subs: Vec<Comp>,
}

impl Comp {
    fn get(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name == name)
    }
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Prop> + 'a {
        self.props.iter().filter(move |p| p.name == name)
    }
    fn walk<'a>(&'a self, name: &str, out: &mut Vec<&'a Comp>) {
        if self.name == name {
            out.push(self);
        }
        for s in &self.subs {
            s.walk(name, out);
        }
    }
}

/// Split one unfolded content line into (name, params, value), quotes respected.
fn split_content_line(line: &str) -> Option<Prop> {
    let mut in_q = false;
    let mut name_end = None;
    let mut value_start = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_q = !in_q,
            ';' | ':' if !in_q => {
                if name_end.is_none() {
                    name_end = Some(i);
                }
                if c == ':' {
                    value_start = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let (name_end, value_start) = (name_end?, value_start?);
    let name = line[..name_end].trim().to_uppercase();
    if name.is_empty() {
        return None;
    }
    let mut params = Vec::new();
    if name_end < value_start {
        let raw = &line[name_end + 1..value_start];
        let mut parts = Vec::new();
        let (mut cur, mut q) = (String::new(), false);
        for c in raw.chars() {
            match c {
                '"' => {
                    q = !q;
                    cur.push(c)
                }
                ';' if !q => parts.push(std::mem::take(&mut cur)),
                _ => cur.push(c),
            }
        }
        parts.push(cur);
        for p in parts {
            if p.is_empty() {
                continue;
            }
            let (k, v) = p.split_once('=').unwrap_or((p.as_str(), ""));
            let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
            params.push((k.trim().to_uppercase(), v.to_string()));
        }
    }
    Some(Prop { name, params, value: line[value_start + 1..].to_string() })
}

/// Parse iCal text into its top-level component (like `icalendar.Calendar.from_ical`).
fn parse_ics(text: &str) -> Result<Comp> {
    static FOLD: OnceLock<regex::Regex> = OnceLock::new();
    let fold = FOLD.get_or_init(|| regex::Regex::new(r"(\r?\n)+[ \t]").unwrap());
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let unfolded = fold.replace_all(text, "");
    let mut stack: Vec<Comp> = Vec::new();
    let mut done: Vec<Comp> = Vec::new();
    for line in unfolded.split(['\n', '\r']).filter(|l| !l.is_empty()) {
        let Some(p) = split_content_line(line) else {
            if stack.last().map(|c| c.name == "VEVENT").unwrap_or(false) {
                continue; // events ignore broken lines
            }
            bail!("Content line could not be parsed into parts: '{line}': Invalid content line");
        };
        match p.name.as_str() {
            "BEGIN" => stack.push(Comp { name: p.value.trim().to_uppercase(), ..Default::default() }),
            "END" => {
                let Some(c) = stack.pop() else { bail!("END encountered without an accompanying BEGIN!") };
                match stack.last_mut() {
                    Some(parent) => parent.subs.push(c),
                    None => done.push(c),
                }
            }
            _ => match stack.last_mut() {
                Some(c) => c.props.push(p),
                None => bail!("Content line could not be parsed into parts: '{line}': Invalid content line"),
            },
        }
    }
    if done.is_empty() {
        bail!("Found no components where exactly one is required");
    }
    if done.len() > 1 {
        bail!("Found multiple components where only one is allowed");
    }
    Ok(done.remove(0))
}

/// iCal TEXT unescaping (`\,` `\;` `\:` `\\` `\n`).
fn unescape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek().copied() {
                Some('n') | Some('N') => {
                    it.next();
                    out.push('\n')
                }
                Some(x @ ('\\' | ',' | ';' | ':')) => {
                    it.next();
                    out.push(x)
                }
                _ => out.push(c),
            }
        } else {
            out.push(c);
        }
    }
    out
}

// ------------------------------------------------------------------------------------- time zones

/// Windows time zone names -> IANA (sorted, for binary search).
#[rustfmt::skip]
const WINDOWS_TO_OLSON: &[(&str, &str)] = &[
    ("AUS Central Standard Time", "Australia/Darwin"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("Afghanistan Standard Time", "Asia/Kabul"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Aleutian Standard Time", "America/Adak"),
    ("Altai Standard Time", "Asia/Barnaul"),
    ("Arab Standard Time", "Asia/Riyadh"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Arabic Standard Time", "Asia/Baghdad"),
    ("Argentina Standard Time", "America/Buenos_Aires"),
    ("Astrakhan Standard Time", "Europe/Astrakhan"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Aus Central W. Standard Time", "Australia/Eucla"),
    ("Azerbaijan Standard Time", "Asia/Baku"),
    ("Azores Standard Time", "Atlantic/Azores"),
    ("Bahia Standard Time", "America/Bahia"),
    ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("Belarus Standard Time", "Europe/Minsk"),
    ("Bougainville Standard Time", "Pacific/Bougainville"),
    ("Canada Central Standard Time", "America/Regina"),
    ("Cape Verde Standard Time", "Atlantic/Cape_Verde"),
    ("Caucasus Standard Time", "Asia/Yerevan"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("Central America Standard Time", "America/Guatemala"),
    ("Central Asia Standard Time", "Asia/Bishkek"),
    ("Central Brazilian Standard Time", "America/Cuiaba"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Central Pacific Standard Time", "Pacific/Guadalcanal"),
    ("Central Standard Time", "America/Chicago"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("Chatham Islands Standard Time", "Pacific/Chatham"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Cuba Standard Time", "America/Havana"),
    ("Dateline Standard Time", "Etc/GMT+12"),
    ("E. Africa Standard Time", "Africa/Nairobi"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Easter Island Standard Time", "Pacific/Easter"),
    ("Eastern Standard Time", "America/New_York"),
    ("Eastern Standard Time (Mexico)", "America/Cancun"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("Ekaterinburg Standard Time", "Asia/Yekaterinburg"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("Fiji Standard Time", "Pacific/Fiji"),
    ("GMT Standard Time", "Europe/London"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Georgian Standard Time", "Asia/Tbilisi"),
    ("Greenland Standard Time", "America/Godthab"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("Haiti Standard Time", "America/Port-au-Prince"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("India Standard Time", "Asia/Calcutta"),
    ("Iran Standard Time", "Asia/Tehran"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Jordan Standard Time", "Asia/Amman"),
    ("Kaliningrad Standard Time", "Europe/Kaliningrad"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Libya Standard Time", "Africa/Tripoli"),
    ("Line Islands Standard Time", "Pacific/Kiritimati"),
    ("Lord Howe Standard Time", "Australia/Lord_Howe"),
    ("Magadan Standard Time", "Asia/Magadan"),
    ("Magallanes Standard Time", "America/Punta_Arenas"),
    ("Marquesas Standard Time", "Pacific/Marquesas"),
    ("Mauritius Standard Time", "Indian/Mauritius"),
    ("Middle East Standard Time", "Asia/Beirut"),
    ("Montevideo Standard Time", "America/Montevideo"),
    ("Morocco Standard Time", "Africa/Casablanca"),
    ("Mountain Standard Time", "America/Denver"),
    ("Mountain Standard Time (Mexico)", "America/Mazatlan"),
    ("Myanmar Standard Time", "Asia/Rangoon"),
    ("N. Central Asia Standard Time", "Asia/Novosibirsk"),
    ("Namibia Standard Time", "Africa/Windhoek"),
    ("Nepal Standard Time", "Asia/Katmandu"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("Norfolk Standard Time", "Pacific/Norfolk"),
    ("North Asia East Standard Time", "Asia/Irkutsk"),
    ("North Asia Standard Time", "Asia/Krasnoyarsk"),
    ("North Korea Standard Time", "Asia/Pyongyang"),
    ("Omsk Standard Time", "Asia/Omsk"),
    ("Pacific SA Standard Time", "America/Santiago"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Pacific Standard Time (Mexico)", "America/Tijuana"),
    ("Pakistan Standard Time", "Asia/Karachi"),
    ("Paraguay Standard Time", "America/Asuncion"),
    ("Qyzylorda Standard Time", "Asia/Qyzylorda"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Russia Time Zone 10", "Asia/Srednekolymsk"),
    ("Russia Time Zone 11", "Asia/Kamchatka"),
    ("Russia Time Zone 3", "Europe/Samara"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("SA Eastern Standard Time", "America/Cayenne"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("SA Western Standard Time", "America/La_Paz"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("Saint Pierre Standard Time", "America/Miquelon"),
    ("Sakhalin Standard Time", "Asia/Sakhalin"),
    ("Samoa Standard Time", "Pacific/Apia"),
    ("Sao Tome Standard Time", "Africa/Sao_Tome"),
    ("Saratov Standard Time", "Europe/Saratov"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("South Sudan Standard Time", "Africa/Juba"),
    ("Sri Lanka Standard Time", "Asia/Colombo"),
    ("Sudan Standard Time", "Africa/Khartoum"),
    ("Syria Standard Time", "Asia/Damascus"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("Tasmania Standard Time", "Australia/Hobart"),
    ("Tocantins Standard Time", "America/Araguaina"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Tomsk Standard Time", "Asia/Tomsk"),
    ("Tonga Standard Time", "Pacific/Tongatapu"),
    ("Transbaikal Standard Time", "Asia/Chita"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Turks And Caicos Standard Time", "America/Grand_Turk"),
    ("US Eastern Standard Time", "America/Indianapolis"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("UTC", "Etc/UTC"),
    ("UTC+12", "Etc/GMT-12"),
    ("UTC+13", "Etc/GMT-13"),
    ("UTC-02", "Etc/GMT+2"),
    ("UTC-08", "Etc/GMT+8"),
    ("UTC-09", "Etc/GMT+9"),
    ("UTC-11", "Etc/GMT+11"),
    ("Ulaanbaatar Standard Time", "Asia/Ulaanbaatar"),
    ("Venezuela Standard Time", "America/Caracas"),
    ("Vladivostok Standard Time", "Asia/Vladivostok"),
    ("Volgograd Standard Time", "Europe/Volgograd"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("W. Mongolia Standard Time", "Asia/Hovd"),
    ("West Asia Standard Time", "Asia/Tashkent"),
    ("West Bank Standard Time", "Asia/Hebron"),
    ("West Pacific Standard Time", "Pacific/Port_Moresby"),
    ("Yakutsk Standard Time", "Asia/Yakutsk"),
    ("Yukon Standard Time", "America/Whitehorse"),
];

/// A time zone from a VTIMEZONE block (what dateutil's tzical builds).
#[derive(Debug)]
struct VTz {
    comps: Vec<TzComp>,
}

#[derive(Debug)]
struct TzComp {
    offset_to: i32,
    isdst: bool,
    /// Onset wall times (sorted), expanded up to ONSET_LIMIT_YEAR.
    onsets: Vec<NaiveDateTime>,
}

const ONSET_LIMIT_YEAR: i32 = 2200;

#[derive(Clone, Debug)]
enum Zone {
    Utc,
    Iana(Tz),
    Custom(Arc<VTz>),
}

impl PartialEq for Zone {
    fn eq(&self, o: &Zone) -> bool {
        match (self, o) {
            (Zone::Utc, Zone::Utc) => true,
            (Zone::Iana(a), Zone::Iana(b)) => a == b,
            (Zone::Custom(a), Zone::Custom(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Zone {
    /// UTC offset (s) of a wall time, fold=0 (ambiguous: the first; gap: the offset before it).
    fn offset(&self, wall: NaiveDateTime) -> i32 {
        use chrono::LocalResult;
        match self {
            Zone::Utc => 0,
            Zone::Iana(tz) => match tz.offset_from_local_datetime(&wall) {
                LocalResult::Single(o) => o.fix().local_minus_utc(),
                LocalResult::Ambiguous(a, b) => a.fix().local_minus_utc().max(b.fix().local_minus_utc()),
                LocalResult::None => tz
                    .offset_from_local_datetime(&(wall - Duration::hours(3)))
                    .earliest()
                    .map(|o| o.fix().local_minus_utc())
                    .unwrap_or(0),
            },
            Zone::Custom(v) => {
                if v.comps.len() == 1 {
                    return v.comps[0].offset_to;
                }
                let mut best: Option<(NaiveDateTime, &TzComp)> = None;
                for c in &v.comps {
                    let idx = c.onsets.partition_point(|o| *o <= wall);
                    if idx == 0 {
                        continue;
                    }
                    let at = c.onsets[idx - 1];
                    if best.map(|(b, _)| b < at).unwrap_or(true) {
                        best = Some((at, c));
                    }
                }
                match best {
                    Some((_, c)) => c.offset_to,
                    None => v.comps.iter().find(|c| !c.isdst).or(v.comps.first()).map(|c| c.offset_to).unwrap_or(0),
                }
            }
        }
    }
}

fn parse_utc_offset(s: &str) -> Option<i32> {
    let s = s.trim();
    let (sign, rest) = match s.chars().next()? {
        '+' => (1, &s[1..]),
        '-' => (-1, &s[1..]),
        _ => (1, s),
    };
    if !(rest.len() == 4 || rest.len() == 6) || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let h: i32 = rest[0..2].parse().ok()?;
    let m: i32 = rest[2..4].parse().ok()?;
    let sec: i32 = if rest.len() == 6 { rest[4..6].parse().ok()? } else { 0 };
    Some(sign * (h * 3600 + m * 60 + sec))
}

/// dateutil's parser.parse(..., ignoretz=True) for the date forms iCal uses.
fn parse_naive(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim();
    let core = s.strip_suffix('Z').unwrap_or(s);
    if core.len() == 8 {
        return NaiveDate::parse_from_str(core, "%Y%m%d").ok().map(|d| d.and_time(NaiveTime::MIN));
    }
    NaiveDateTime::parse_from_str(core, "%Y%m%dT%H%M%S").ok()
}

fn build_vtimezone(c: &Comp) -> Option<VTz> {
    let mut comps = Vec::new();
    for sub in &c.subs {
        let isdst = match sub.name.as_str() {
            "STANDARD" => false,
            "DAYLIGHT" => true,
            _ => continue,
        };
        let dtstart = parse_naive(&sub.get("DTSTART")?.value)?;
        let _from = parse_utc_offset(&sub.get("TZOFFSETFROM")?.value)?;
        let offset_to = parse_utc_offset(&sub.get("TZOFFSETTO")?.value)?;
        let limit = NaiveDate::from_ymd_opt(ONSET_LIMIT_YEAR, 1, 1)?.and_time(NaiveTime::MIN);
        let mut onsets = vec![dtstart];
        for p in sub.all("RDATE") {
            for v in p.value.split(',') {
                if let Some(d) = parse_naive(v.split('/').next().unwrap_or(v)) {
                    onsets.push(d);
                }
            }
        }
        for p in sub.all("RRULE") {
            let Ok(raw) = RawRule::parse(&p.value) else { continue };
            let until = raw.until.as_deref().and_then(parse_naive);
            let Ok(rule) = Rule::build(&raw, dtstart) else { continue };
            let mut n = 0;
            let _ = rule.iterate(&mut |d| {
                if until.map(|u| d > u).unwrap_or(false) || d >= limit {
                    return false;
                }
                onsets.push(d);
                n += 1;
                n < 200_000
            });
        }
        onsets.sort();
        onsets.dedup();
        comps.push(TzComp { offset_to, isdst, onsets });
    }
    if comps.is_empty() {
        None
    } else {
        Some(VTz { comps })
    }
}

/// Resolves TZIDs the way icalendar's tzp.timezone() does: IANA name, a VTIMEZONE in the file (only
/// for ids the tz database doesn't know), Windows name, "globally unique" /vendor/Olson ids.
struct Zones {
    custom: HashMap<String, Arc<VTz>>,
    cache: std::cell::RefCell<HashMap<String, Option<Zone>>>,
}

fn known_tz(id: &str) -> Option<Tz> {
    id.parse::<Tz>().ok()
}

impl Zones {
    fn new(cal: &Comp) -> Zones {
        let mut custom = HashMap::new();
        let mut vtzs = Vec::new();
        cal.walk("VTIMEZONE", &mut vtzs);
        for c in vtzs {
            let Some(raw_id) = c.get("TZID").map(|p| p.value.clone()) else { continue };
            let id = raw_id.trim_matches('/').to_string();
            if known_tz(&id).is_some() || known_tz(&raw_id).is_some() || custom.contains_key(&id) {
                continue;
            }
            if let Some(v) = build_vtimezone(c) {
                custom.insert(id, Arc::new(v));
            }
        }
        Zones { custom, cache: Default::default() }
    }

    fn lookup_ids(tz_id: &str) -> Vec<String> {
        let cleaned = tz_id.trim_matches('/').to_string();
        let mut ids = vec![cleaned.clone()];
        if let Ok(i) = WINDOWS_TO_OLSON.binary_search_by(|(k, _)| (*k).cmp(cleaned.as_str())) {
            ids.push(WINDOWS_TO_OLSON[i].1.to_string());
        }
        if tz_id.starts_with('/') {
            let parts: Vec<&str> = cleaned.split('/').collect();
            for start in 1..parts.len() {
                ids.push(parts[start..].join("/"));
            }
        }
        ids.push(tz_id.to_string());
        ids
    }

    fn resolve(&self, tz_id: &str) -> Option<Zone> {
        if let Some(z) = self.cache.borrow().get(tz_id) {
            return z.clone();
        }
        let mut found = None;
        for id in Self::lookup_ids(tz_id) {
            if let Some(v) = self.custom.get(&id) {
                found = Some(Zone::Custom(v.clone()));
                break;
            }
            if let Some(tz) = known_tz(&id) {
                found = Some(Zone::Iana(tz));
                break;
            }
        }
        self.cache.borrow_mut().insert(tz_id.to_string(), found.clone());
        found
    }
}

// ------------------------------------------------------------------------------------- time values

/// A DTSTART-like value: a date, a floating (naive) time, or a wall time in a zone.
#[derive(Clone, Debug)]
enum T {
    Date(NaiveDate),
    Float(NaiveDateTime),
    Zoned(NaiveDateTime, Zone),
}

fn midnight(d: NaiveDate) -> NaiveDateTime {
    d.and_time(NaiveTime::MIN)
}

/// Python timedelta's `.days` (floor).
fn whole_days(d: Duration) -> i64 {
    d.num_seconds().div_euclid(86_400)
}

impl T {
    fn is_date(&self) -> bool {
        matches!(self, T::Date(_))
    }
    fn zone(&self) -> Option<&Zone> {
        match self {
            T::Zoned(_, z) => Some(z),
            _ => None,
        }
    }
    fn wall(&self) -> NaiveDateTime {
        match self {
            T::Date(d) => midnight(*d),
            T::Float(w) | T::Zoned(w, _) => *w,
        }
    }
    fn date(&self) -> NaiveDate {
        self.wall().date()
    }
    /// UTC instant for zoned values, the wall time otherwise.
    fn instant(&self) -> NaiveDateTime {
        match self {
            T::Zoned(w, z) => *w - Duration::seconds(z.offset(*w) as i64),
            other => other.wall(),
        }
    }
    /// recurring_ical_events.util.convert_to_datetime
    fn to_dt(&self, tz: Option<&Zone>) -> T {
        match (self, tz) {
            (T::Date(d), None) => T::Float(midnight(*d)),
            (T::Date(d), Some(z)) => T::Zoned(midnight(*d), z.clone()),
            (T::Float(w), Some(z)) => T::Zoned(*w, z.clone()),
            (T::Zoned(w, _), None) => T::Float(*w),
            (other, _) => other.clone(),
        }
    }
    fn add(&self, d: Duration) -> T {
        match self {
            T::Date(x) => T::Date(*x + Duration::days(whole_days(d))),
            T::Float(w) => T::Float(*w + d),
            T::Zoned(w, z) => T::Zoned(*w + d, z.clone()),
        }
    }
    /// Hashable identity like Python's datetime hashing (aware: UTC; naive: wall).
    fn key(&self) -> Key {
        match self {
            T::Date(d) => Key::D(*d),
            T::Float(w) => Key::N(*w),
            T::Zoned(..) => Key::A(self.instant()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    D(NaiveDate),
    N(NaiveDateTime),
    A(NaiveDateTime),
}

/// x_wr_timezone's UTCChangingWalker: UTC times are converted into `z`, floating times get `z`.
fn x_wr_convert(t: T, z: &Zone) -> T {
    match &t {
        T::Float(w) => T::Zoned(*w, z.clone()),
        T::Zoned(w, src) if is_utc_name(src, *w) => {
            let utc = t.instant();
            let wall = match z {
                Zone::Utc => utc,
                Zone::Iana(tz) => tz.from_utc_datetime(&utc).naive_local(),
                Zone::Custom(_) => {
                    let guess = utc + Duration::seconds(z.offset(utc) as i64);
                    utc + Duration::seconds(z.offset(guess) as i64)
                }
            };
            T::Zoned(wall, z.clone())
        }
        _ => t,
    }
}

/// `dt.tzname().upper() == "UTC"`.
fn is_utc_name(z: &Zone, wall: NaiveDateTime) -> bool {
    match z {
        Zone::Utc => true,
        Zone::Iana(tz) => {
            use chrono_tz::OffsetName;
            tz.offset_from_local_datetime(&wall)
                .earliest()
                .and_then(|o| o.abbreviation().map(|a| a.eq_ignore_ascii_case("UTC")))
                .unwrap_or(false)
        }
        Zone::Custom(_) => false,
    }
}

/// recurring_ical_events.util.make_comparable
fn make_comparable(ts: &[&T]) -> Vec<T> {
    if ts.iter().all(|t| t.is_date()) {
        return ts.iter().map(|t| (*t).clone()).collect();
    }
    let tz = ts.iter().find_map(|t| t.zone().cloned());
    ts.iter().map(|t| t.to_dt(tz.as_ref())).collect()
}

/// Compare values that are already comparable (Python rules: same zone -> wall time, else instant).
fn cmp_c(a: &T, b: &T) -> Ordering {
    match (a, b) {
        (T::Date(x), T::Date(y)) => x.cmp(y),
        (T::Zoned(x, zx), T::Zoned(y, zy)) if zx == zy => x.cmp(y),
        (T::Zoned(..), T::Zoned(..)) => a.instant().cmp(&b.instant()),
        _ => a.wall().cmp(&b.wall()),
    }
}

fn cmp_t(a: &T, b: &T) -> Ordering {
    let v = make_comparable(&[a, b]);
    cmp_c(&v[0], &v[1])
}

/// a - b (Python semantics: same zone -> wall difference, different zones -> real difference).
fn sub_t(a: &T, b: &T) -> Duration {
    let v = make_comparable(&[a, b]);
    match (&v[0], &v[1]) {
        (T::Date(x), T::Date(y)) => *x - *y,
        (T::Zoned(x, zx), T::Zoned(y, zy)) if zx == zy => *x - *y,
        (x @ T::Zoned(..), y @ T::Zoned(..)) => x.instant() - y.instant(),
        (x, y) => x.wall() - y.wall(),
    }
}

/// recurring_ical_events.util.to_recurrence_ids
fn recurrence_ids(t: &T) -> Vec<NaiveDateTime> {
    match t {
        T::Date(d) => vec![midnight(*d)],
        T::Float(w) => vec![*w],
        T::Zoned(w, _) => vec![t.instant(), *w],
    }
}

fn parse_duration(s: &str) -> Option<Duration> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r"^([-+]?)P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$").unwrap()
    });
    let c = re.captures(s.trim().to_uppercase().as_str())?.iter().map(|m| m.map(|m| m.as_str().to_string())).collect::<Vec<_>>();
    let n = |i: usize| c[i].as_deref().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let d = Duration::weeks(n(2)) + Duration::days(n(3)) + Duration::hours(n(4)) + Duration::minutes(n(5)) + Duration::seconds(n(6));
    Some(if c[1].as_deref() == Some("-") { -d } else { d })
}

enum PeriodEnd {
    End(T),
    Dur(Duration),
}

impl Zones {
    /// icalendar's vDDDTypes.from_ical for a date or date-time value.
    fn value(&self, v: &str, tzid: Option<&str>) -> Result<T> {
        let v = v.trim();
        let zone = tzid.and_then(|id| self.resolve(id));
        let bad = || anyhow!("Expected datetime, date, or time. Got: '{v}'");
        if v.len() == 15 || v.len() == 16 {
            let wall = NaiveDateTime::parse_from_str(&v[..15], "%Y%m%dT%H%M%S").map_err(|_| anyhow!("Wrong datetime format: {v}"))?;
            if let Some(z) = zone {
                return Ok(T::Zoned(wall, z));
            }
            return match &v[15..] {
                "" => Ok(T::Float(wall)),
                "Z" | "z" => Ok(T::Zoned(wall, Zone::Utc)),
                _ => Err(anyhow!("Wrong datetime format: {v}")),
            };
        }
        if v.len() == 8 {
            let d = NaiveDate::parse_from_str(v, "%Y%m%d").map_err(|_| bad())?;
            return Ok(match zone {
                Some(z) => T::Zoned(midnight(d), z),
                None => T::Date(d),
            });
        }
        Err(bad())
    }

    fn period(&self, v: &str, tzid: Option<&str>) -> Result<(T, PeriodEnd)> {
        let (a, b) = v.split_once('/').ok_or_else(|| anyhow!("Expected period format, got: {v}"))?;
        let start = self.value(a, tzid)?;
        let b = b.trim();
        let end = if b.starts_with(['P', 'p', '-', '+']) {
            PeriodEnd::Dur(parse_duration(b).ok_or_else(|| anyhow!("Invalid iCalendar duration: {b}"))?)
        } else {
            PeriodEnd::End(self.value(b, tzid)?)
        };
        Ok((start, end))
    }
}

// --------------------------------------------------------------------------------- RRULE (dateutil)

const YEARLY: u8 = 0;
const MONTHLY: u8 = 1;
const WEEKLY: u8 = 2;
const DAILY: u8 = 3;
const HOURLY: u8 = 4;
const MINUTELY: u8 = 5;
const SECONDLY: u8 = 6;

/// An RRULE as written (dateutil's rrulestr parsing; values upper-cased).
#[derive(Clone, Debug, Default)]
struct RawRule {
    freq: u8,
    interval: i64,
    count: Option<i64>,
    until: Option<String>,
    wkst: Option<u32>,
    bysetpos: Option<Vec<i64>>,
    bymonth: Option<Vec<i64>>,
    bymonthday: Option<Vec<i64>>,
    byyearday: Option<Vec<i64>>,
    byweekno: Option<Vec<i64>>,
    byday: Option<Vec<(u32, Option<i64>)>>,
    byhour: Option<Vec<i64>>,
    byminute: Option<Vec<i64>>,
    bysecond: Option<Vec<i64>>,
}

fn weekday_num(s: &str) -> Option<u32> {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|w| *w == s).map(|i| i as u32)
}

impl RawRule {
    fn parse(s: &str) -> Result<RawRule> {
        // recurring_ical_events drops negative COUNTs (Issue 128)
        static NEG: OnceLock<regex::Regex> = OnceLock::new();
        let s = NEG.get_or_init(|| regex::Regex::new(r"COUNT=-\d+;?").unwrap()).replace_all(s, "");
        let s = s.trim().to_uppercase();
        let s = s.strip_prefix("RRULE:").unwrap_or(&s).to_string();
        let mut r = RawRule { interval: 1, freq: 255, ..Default::default() };
        let ints = |v: &str| -> Result<Vec<i64>> {
            v.split(',').map(|x| x.trim().parse::<i64>().map_err(|_| anyhow!("invalid value: {v}"))).collect()
        };
        for pair in s.split(';').filter(|p| !p.is_empty()) {
            let (name, value) = pair.split_once('=').ok_or_else(|| anyhow!("invalid rrule part: {pair}"))?;
            match name {
                "FREQ" => {
                    r.freq = ["YEARLY", "MONTHLY", "WEEKLY", "DAILY", "HOURLY", "MINUTELY", "SECONDLY"]
                        .iter()
                        .position(|f| *f == value)
                        .ok_or_else(|| anyhow!("invalid 'FREQ': {value}"))? as u8
                }
                "INTERVAL" => r.interval = value.parse().map_err(|_| anyhow!("invalid 'INTERVAL': {value}"))?,
                "COUNT" => r.count = Some(value.parse().map_err(|_| anyhow!("invalid 'COUNT': {value}"))?),
                "UNTIL" => r.until = Some(value.to_string()),
                "WKST" => r.wkst = Some(weekday_num(value).ok_or_else(|| anyhow!("invalid 'WKST': {value}"))?),
                "BYSETPOS" => r.bysetpos = Some(ints(value)?),
                "BYMONTH" => r.bymonth = Some(ints(value)?),
                "BYMONTHDAY" => r.bymonthday = Some(ints(value)?),
                "BYYEARDAY" => r.byyearday = Some(ints(value)?),
                "BYWEEKNO" => r.byweekno = Some(ints(value)?),
                "BYHOUR" => r.byhour = Some(ints(value)?),
                "BYMINUTE" => r.byminute = Some(ints(value)?),
                "BYSECOND" => r.bysecond = Some(ints(value)?),
                "BYDAY" | "BYWEEKDAY" => {
                    let mut l = Vec::new();
                    for wd in value.split(',') {
                        if wd.is_empty() {
                            bail!("Invalid (empty) BYDAY specification.");
                        }
                        let (n, w) = if let Some((w, rest)) = wd.split_once('(') {
                            (Some(rest.trim_end_matches(')').parse::<i64>().map_err(|_| anyhow!("invalid 'BYDAY': {value}"))?), w)
                        } else {
                            let i = wd.find(|c: char| !"+-0123456789".contains(c)).unwrap_or(wd.len());
                            let n = if i > 0 { Some(wd[..i].parse::<i64>().map_err(|_| anyhow!("invalid 'BYDAY': {value}"))?) } else { None };
                            (n, &wd[i..])
                        };
                        l.push((weekday_num(w).ok_or_else(|| anyhow!("invalid 'BYDAY': {value}"))?, n));
                    }
                    r.byday = Some(l);
                }
                _ => bail!("unknown parameter '{name}'"),
            }
        }
        if r.freq == 255 {
            bail!("invalid rrule: no FREQ");
        }
        Ok(r)
    }
}

/// A dateutil `rrule` with its normalised by-sets (wall times; the caller handles zones and UNTIL).
#[derive(Clone, Debug)]
struct Rule {
    dtstart: NaiveDateTime,
    freq: u8,
    interval: i64,
    count: Option<i64>,
    wkst: u32,
    bysetpos: Vec<i64>,
    bymonth: Vec<i64>,
    bymonthday: Vec<i64>,
    bynmonthday: Vec<i64>,
    byyearday: Vec<i64>,
    byweekno: Vec<i64>,
    byweekday: Vec<u32>,
    bynweekday: Vec<(u32, i64)>,
    byhour: Vec<i64>,
    byminute: Vec<i64>,
    bysecond: Vec<i64>,
    timeset: Vec<NaiveTime>,
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}

fn sorted_unique(mut v: Vec<i64>) -> Vec<i64> {
    v.sort();
    v.dedup();
    v
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
    }
}

impl Rule {
    fn build(raw: &RawRule, dtstart: NaiveDateTime) -> Result<Rule> {
        let dtstart = dtstart.with_nanosecond(0).unwrap_or(dtstart);
        let freq = raw.freq;
        let interval = raw.interval;
        if let Some(p) = &raw.bysetpos {
            if p.iter().any(|&x| x == 0 || !(-366..=366).contains(&x)) {
                bail!("bysetpos must be between 1 and 366, or between -366 and -1");
            }
        }
        let mut bymonth = raw.bymonth.clone();
        let mut bymonthday = raw.bymonthday.clone();
        let mut byday = raw.byday.clone();
        if raw.byweekno.is_none() && raw.byyearday.is_none() && bymonthday.is_none() && byday.is_none() {
            match freq {
                YEARLY => {
                    if bymonth.is_none() {
                        bymonth = Some(vec![dtstart.month() as i64]);
                    }
                    bymonthday = Some(vec![dtstart.day() as i64]);
                }
                MONTHLY => bymonthday = Some(vec![dtstart.day() as i64]),
                WEEKLY => byday = Some(vec![(dtstart.weekday().num_days_from_monday(), None)]),
                _ => {}
            }
        }
        let bymonthday = bymonthday.map(sorted_unique).unwrap_or_default();
        let (mut byweekday, mut bynweekday) = (Vec::new(), Vec::new());
        if let Some(days) = &byday {
            for &(w, n) in days {
                match n {
                    Some(n) if n != 0 && freq <= MONTHLY => bynweekday.push((w, n)),
                    _ => byweekday.push(w),
                }
            }
            byweekday.sort();
            byweekday.dedup();
            bynweekday.sort();
            bynweekday.dedup();
            if !byweekday.is_empty() && bynweekday.is_empty() {
                // dateutil: _bynweekday = None
            }
        }
        let construct = |start: i64, byxxx: &[i64], base: i64| -> Result<Vec<i64>> {
            let g = gcd(interval, base);
            let v: Vec<i64> = byxxx.iter().copied().filter(|&n| g == 1 || (n - start).rem_euclid(g) == 0).collect();
            if v.is_empty() {
                bail!("Invalid rrule byxxx generates an empty set.");
            }
            Ok(sorted_unique(v))
        };
        let byhour = match &raw.byhour {
            None if freq < HOURLY => vec![dtstart.hour() as i64],
            None => vec![],
            Some(h) if freq == HOURLY => construct(dtstart.hour() as i64, h, 24)?,
            Some(h) => sorted_unique(h.clone()),
        };
        let byminute = match &raw.byminute {
            None if freq < MINUTELY => vec![dtstart.minute() as i64],
            None => vec![],
            Some(h) if freq == MINUTELY => construct(dtstart.minute() as i64, h, 60)?,
            Some(h) => sorted_unique(h.clone()),
        };
        let bysecond = match &raw.bysecond {
            None if freq < SECONDLY => vec![dtstart.second() as i64],
            None => vec![],
            Some(h) if freq == SECONDLY => construct(dtstart.second() as i64, h, 60)?,
            Some(h) => sorted_unique(h.clone()),
        };
        let mut timeset = Vec::new();
        if freq < HOURLY {
            for &h in &byhour {
                for &m in &byminute {
                    for &s in &bysecond {
                        timeset.push(NaiveTime::from_hms_opt(h as u32, m as u32, s as u32).ok_or_else(|| anyhow!("hour must be in 0..23"))?);
                    }
                }
            }
            timeset.sort();
        }
        Ok(Rule {
            dtstart,
            freq,
            interval,
            count: raw.count,
            wkst: raw.wkst.unwrap_or(0),
            bysetpos: raw.bysetpos.clone().unwrap_or_default(),
            bymonth: bymonth.map(sorted_unique).unwrap_or_default(),
            bynmonthday: bymonthday.iter().copied().filter(|&x| x < 0).collect(),
            bymonthday: bymonthday.iter().copied().filter(|&x| x > 0).collect(),
            byyearday: raw.byyearday.clone().map(sorted_unique).unwrap_or_default(),
            byweekno: raw.byweekno.clone().map(sorted_unique).unwrap_or_default(),
            byweekday,
            bynweekday,
            byhour,
            byminute,
            bysecond,
            timeset,
        })
    }

    fn mod_distance(&self, value: i64, byxxx: &[i64], base: i64) -> Result<(i64, i64)> {
        let (mut acc, mut value) = (0, value);
        for _ in 0..base {
            let s = value + self.interval;
            acc += s.div_euclid(base);
            value = s.rem_euclid(base);
            if byxxx.contains(&value) {
                return Ok((acc, value));
            }
        }
        bail!("Invalid rrule: no valid value found")
    }

    fn times(&self, hour: i64, minute: i64, second: i64) -> Vec<NaiveTime> {
        let t = |h: i64, m: i64, s: i64| NaiveTime::from_hms_opt(h as u32, m as u32, s as u32);
        let mut v: Vec<NaiveTime> = match self.freq {
            HOURLY => self.byminute.iter().flat_map(|&m| self.bysecond.iter().filter_map(move |&s| t(hour, m, s))).collect(),
            MINUTELY => self.bysecond.iter().filter_map(|&s| t(hour, minute, s)).collect(),
            _ => t(hour, minute, second).into_iter().collect(),
        };
        v.sort();
        v
    }

    /// dateutil rrule._iter: calls `f` with each occurrence (wall time) in order until it returns false.
    fn iterate(&self, f: &mut dyn FnMut(NaiveDateTime) -> bool) -> Result<()> {
        let ds = self.dtstart;
        let (mut year, mut month, mut day) = (ds.year(), ds.month() as i64, ds.day() as i64);
        let (mut hour, mut minute, mut second) = (ds.hour() as i64, ds.minute() as i64, ds.second() as i64);
        let mut weekday = ds.weekday().num_days_from_monday() as i64;
        let freq = self.freq;
        let interval = self.interval;
        let wkst = self.wkst as i64;
        let mut ii = IterInfo::new(self);
        ii.rebuild(year, month as u32);
        let mut timeset: Vec<NaiveTime> = if freq < HOURLY {
            self.timeset.clone()
        } else if (freq >= HOURLY && !self.byhour.is_empty() && !self.byhour.contains(&hour))
            || (freq >= MINUTELY && !self.byminute.is_empty() && !self.byminute.contains(&minute))
            || (freq >= SECONDLY && !self.bysecond.is_empty() && !self.bysecond.contains(&second))
        {
            vec![]
        } else {
            self.times(hour, minute, second)
        };
        let mut count = self.count;
        loop {
            let (all, start, end) = ii.dayset(freq, year, month as u32, day as u32);
            let mut filtered = false;
            let mut dayset: Vec<i64> = Vec::with_capacity(all.len());
            for i in all {
                if ii.excluded(self, i) {
                    filtered = true;
                } else {
                    dayset.push(i);
                }
            }
            let _ = (start, end);
            let mut emit = |res: NaiveDateTime, count: &mut Option<i64>| -> Option<bool> {
                // Some(false) = stop
                if res >= self.dtstart {
                    if let Some(c) = count {
                        *c -= 1;
                        if *c < 0 {
                            return Some(false);
                        }
                    }
                    if !f(res) {
                        return Some(false);
                    }
                }
                None
            };
            if !self.bysetpos.is_empty() && !timeset.is_empty() {
                let n = timeset.len() as i64;
                let mut poslist: Vec<NaiveDateTime> = Vec::new();
                for &pos in &self.bysetpos {
                    let (daypos, timepos) = if pos < 0 { (pos.div_euclid(n), pos.rem_euclid(n)) } else { ((pos - 1).div_euclid(n), (pos - 1).rem_euclid(n)) };
                    let len = dayset.len() as i64;
                    let idx = if daypos < 0 { len + daypos } else { daypos };
                    if idx < 0 || idx >= len {
                        continue;
                    }
                    let res = ii.date(dayset[idx as usize]).and_time(timeset[timepos as usize]);
                    if !poslist.contains(&res) {
                        poslist.push(res);
                    }
                }
                poslist.sort();
                for res in poslist {
                    if emit(res, &mut count) == Some(false) {
                        return Ok(());
                    }
                }
            } else {
                for &i in &dayset {
                    let date = ii.date(i);
                    for t in &timeset {
                        if emit(date.and_time(*t), &mut count) == Some(false) {
                            return Ok(());
                        }
                    }
                }
            }
            let mut fixday = false;
            match freq {
                YEARLY => {
                    year += interval as i32;
                    if year > 9999 {
                        return Ok(());
                    }
                    ii.rebuild(year, month as u32);
                }
                MONTHLY => {
                    month += interval;
                    if month > 12 {
                        let (div, m) = (month.div_euclid(12), month.rem_euclid(12));
                        month = m;
                        year += div as i32;
                        if month == 0 {
                            month = 12;
                            year -= 1;
                        }
                        if year > 9999 {
                            return Ok(());
                        }
                    }
                    ii.rebuild(year, month as u32);
                }
                WEEKLY => {
                    if wkst > weekday {
                        day += -(weekday + 1 + (6 - wkst)) + interval * 7;
                    } else {
                        day += -(weekday - wkst) + interval * 7;
                    }
                    weekday = wkst;
                    fixday = true;
                }
                DAILY => {
                    day += interval;
                    fixday = true;
                }
                HOURLY => {
                    if filtered {
                        hour += ((23 - hour) / interval) * interval;
                    }
                    let ndays;
                    if !self.byhour.is_empty() {
                        (ndays, hour) = self.mod_distance(hour, &self.byhour, 24)?;
                    } else {
                        let s = hour + interval;
                        (ndays, hour) = (s.div_euclid(24), s.rem_euclid(24));
                    }
                    if ndays != 0 {
                        day += ndays;
                        fixday = true;
                    }
                    timeset = self.times(hour, minute, second);
                }
                MINUTELY => {
                    if filtered {
                        minute += ((1439 - (hour * 60 + minute)) / interval) * interval;
                    }
                    let mut valid = false;
                    let rep = 24 * 60;
                    for _ in 0..(rep / gcd(interval, rep)) {
                        let nhours;
                        if !self.byminute.is_empty() {
                            (nhours, minute) = self.mod_distance(minute, &self.byminute, 60)?;
                        } else {
                            let s = minute + interval;
                            (nhours, minute) = (s.div_euclid(60), s.rem_euclid(60));
                        }
                        let s = hour + nhours;
                        let div = s.div_euclid(24);
                        hour = s.rem_euclid(24);
                        if div != 0 {
                            day += div;
                            fixday = true;
                            filtered = false;
                        }
                        if self.byhour.is_empty() || self.byhour.contains(&hour) {
                            valid = true;
                            break;
                        }
                    }
                    let _ = filtered;
                    if !valid {
                        bail!("Invalid combination of interval and byhour resulting in empty rule.");
                    }
                    timeset = self.times(hour, minute, second);
                }
                _ => {
                    if filtered {
                        second += ((86399 - (hour * 3600 + minute * 60 + second)) / interval) * interval;
                    }
                    let rep = 24 * 3600;
                    let mut valid = false;
                    for _ in 0..(rep / gcd(interval, rep)) {
                        let nminutes;
                        if !self.bysecond.is_empty() {
                            (nminutes, second) = self.mod_distance(second, &self.bysecond, 60)?;
                        } else {
                            let s = second + interval;
                            (nminutes, second) = (s.div_euclid(60), s.rem_euclid(60));
                        }
                        let s = minute + nminutes;
                        let div = s.div_euclid(60);
                        minute = s.rem_euclid(60);
                        if div != 0 {
                            hour += div;
                            let d2 = hour.div_euclid(24);
                            hour = hour.rem_euclid(24);
                            if d2 != 0 {
                                day += d2;
                                fixday = true;
                            }
                        }
                        if (self.byhour.is_empty() || self.byhour.contains(&hour))
                            && (self.byminute.is_empty() || self.byminute.contains(&minute))
                            && (self.bysecond.is_empty() || self.bysecond.contains(&second))
                        {
                            valid = true;
                            break;
                        }
                    }
                    if !valid {
                        bail!("Invalid combination of interval, byhour and byminute resulting in empty rule.");
                    }
                    timeset = self.times(hour, minute, second);
                }
            }
            if fixday && day > 28 {
                let mut dim = days_in_month(year, month as u32) as i64;
                if day > dim {
                    while day > dim {
                        day -= dim;
                        month += 1;
                        if month == 13 {
                            month = 1;
                            year += 1;
                            if year > 9999 {
                                return Ok(());
                            }
                        }
                        dim = days_in_month(year, month as u32) as i64;
                    }
                    ii.rebuild(year, month as u32);
                }
            }
        }
    }
}

/// dateutil's _iterinfo: per-year masks.
struct IterInfo<'a> {
    rr: &'a Rule,
    lastyear: Option<i32>,
    lastmonth: Option<u32>,
    yearlen: i64,
    nextyearlen: i64,
    yearstart: NaiveDate,
    yearweekday: i64,
    mrange: [i64; 13],
    wnomask: Option<Vec<bool>>,
    nwdaymask: Option<Vec<bool>>,
}

impl<'a> IterInfo<'a> {
    fn new(rr: &'a Rule) -> Self {
        IterInfo {
            rr,
            lastyear: None,
            lastmonth: None,
            yearlen: 365,
            nextyearlen: 365,
            yearstart: NaiveDate::from_ymd_opt(2000, 1, 1).unwrap(),
            yearweekday: 0,
            mrange: [0; 13],
            wnomask: None,
            nwdaymask: None,
        }
    }

    fn date(&self, i: i64) -> NaiveDate {
        self.yearstart + Duration::days(i)
    }
    fn wday(&self, i: i64) -> i64 {
        (self.yearweekday + i).rem_euclid(7)
    }
    fn mmask(&self, i: i64) -> i64 {
        self.date(i).month() as i64
    }
    fn mday(&self, i: i64) -> i64 {
        self.date(i).day() as i64
    }
    fn nmday(&self, i: i64) -> i64 {
        let d = self.date(i);
        d.day() as i64 - days_in_month(d.year(), d.month()) as i64 - 1
    }

    fn rebuild(&mut self, year: i32, month: u32) {
        let rr = self.rr;
        if self.lastyear != Some(year) {
            self.yearlen = 365 + is_leap(year) as i64;
            self.nextyearlen = 365 + is_leap(year + 1) as i64;
            self.yearstart = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
            self.yearweekday = self.yearstart.weekday().num_days_from_monday() as i64;
            let mut acc = 0;
            self.mrange[0] = 0;
            for m in 1..=12u32 {
                acc += days_in_month(year, m) as i64;
                self.mrange[m as usize] = acc;
            }
            if rr.byweekno.is_empty() {
                self.wnomask = None;
            } else {
                let wkst = rr.wkst as i64;
                let mut mask = vec![false; (self.yearlen + 7) as usize];
                let firstwkst = (7 - self.yearweekday + wkst).rem_euclid(7);
                let mut no1wkst = firstwkst;
                let wyearlen;
                if no1wkst >= 4 {
                    no1wkst = 0;
                    wyearlen = self.yearlen + (self.yearweekday - wkst).rem_euclid(7);
                } else {
                    wyearlen = self.yearlen - no1wkst;
                }
                let (div, md) = (wyearlen.div_euclid(7), wyearlen.rem_euclid(7));
                let numweeks = div + md / 4;
                let mark = |mask: &mut Vec<bool>, mut i: i64, s: &Self| {
                    for _ in 0..7 {
                        if i >= 0 && (i as usize) < mask.len() {
                            mask[i as usize] = true;
                        }
                        i += 1;
                        if s.wday(i) == wkst {
                            break;
                        }
                    }
                };
                for &n0 in &rr.byweekno {
                    let mut n = n0;
                    if n < 0 {
                        n += numweeks + 1;
                    }
                    if !(0 < n && n <= numweeks) {
                        continue;
                    }
                    let i = if n > 1 {
                        let mut i = no1wkst + (n - 1) * 7;
                        if no1wkst != firstwkst {
                            i -= 7 - firstwkst;
                        }
                        i
                    } else {
                        no1wkst
                    };
                    mark(&mut mask, i, self);
                }
                if rr.byweekno.contains(&1) {
                    let mut i = no1wkst + numweeks * 7;
                    if no1wkst != firstwkst {
                        i -= 7 - firstwkst;
                    }
                    if i < self.yearlen {
                        mark(&mut mask, i, self);
                    }
                }
                if no1wkst != 0 {
                    let lnumweeks;
                    if !rr.byweekno.contains(&-1) {
                        let lyearweekday = NaiveDate::from_ymd_opt(year - 1, 1, 1).unwrap().weekday().num_days_from_monday() as i64;
                        let mut lno1wkst = (7 - lyearweekday + wkst).rem_euclid(7);
                        let lyearlen = 365 + is_leap(year - 1) as i64;
                        if lno1wkst >= 4 {
                            lno1wkst = 0;
                            lnumweeks = 52 + (lyearlen + (lyearweekday - wkst).rem_euclid(7)).rem_euclid(7) / 4;
                        } else {
                            lnumweeks = 52 + (self.yearlen - no1wkst).rem_euclid(7) / 4;
                        }
                        let _ = lno1wkst;
                    } else {
                        lnumweeks = -1;
                    }
                    if rr.byweekno.contains(&lnumweeks) {
                        for i in 0..no1wkst {
                            mask[i as usize] = true;
                        }
                    }
                }
                self.wnomask = Some(mask);
            }
        }
        if !rr.bynweekday.is_empty() && (self.lastmonth != Some(month) || self.lastyear != Some(year)) {
            let mut ranges: Vec<(i64, i64)> = Vec::new();
            if rr.freq == YEARLY {
                if !rr.bymonth.is_empty() {
                    for &m in &rr.bymonth {
                        if (1..=12).contains(&m) {
                            ranges.push((self.mrange[(m - 1) as usize], self.mrange[m as usize]));
                        }
                    }
                } else {
                    ranges.push((0, self.yearlen));
                }
            } else if rr.freq == MONTHLY {
                ranges.push((self.mrange[(month - 1) as usize], self.mrange[month as usize]));
            }
            if !ranges.is_empty() {
                let mut mask = vec![false; self.yearlen as usize];
                for (first, last) in ranges {
                    let last = last - 1;
                    for &(wday, n) in &rr.bynweekday {
                        let wday = wday as i64;
                        let i = if n < 0 {
                            let i = last + (n + 1) * 7;
                            i - (self.wday(i) - wday).rem_euclid(7)
                        } else {
                            let i = first + (n - 1) * 7;
                            i + (7 - self.wday(i) + wday).rem_euclid(7)
                        };
                        if first <= i && i <= last {
                            mask[i as usize] = true;
                        }
                    }
                }
                self.nwdaymask = Some(mask);
            }
        }
        self.lastyear = Some(year);
        self.lastmonth = Some(month);
    }

    /// The day indexes of the current period: (indexes, start, end).
    fn dayset(&self, freq: u8, year: i32, month: u32, day: u32) -> (Vec<i64>, i64, i64) {
        match freq {
            YEARLY => ((0..self.yearlen).collect(), 0, self.yearlen),
            MONTHLY => {
                let (s, e) = (self.mrange[(month - 1) as usize], self.mrange[month as usize]);
                ((s..e).collect(), s, e)
            }
            WEEKLY => {
                let mut i = (NaiveDate::from_ymd_opt(year, month, day).unwrap() - self.yearstart).num_days();
                let start = i;
                let mut v = Vec::new();
                for _ in 0..7 {
                    v.push(i);
                    i += 1;
                    if self.wday(i) == self.rr.wkst as i64 {
                        break;
                    }
                }
                (v, start, i)
            }
            _ => {
                let i = (NaiveDate::from_ymd_opt(year, month, day).unwrap() - self.yearstart).num_days();
                (vec![i], i, i + 1)
            }
        }
    }

    fn excluded(&self, rr: &Rule, i: i64) -> bool {
        (!rr.bymonth.is_empty() && !rr.bymonth.contains(&self.mmask(i)))
            || (!rr.byweekno.is_empty() && !self.wnomask.as_ref().map(|m| m.get(i as usize).copied().unwrap_or(false)).unwrap_or(false))
            || (!rr.byweekday.is_empty() && !rr.byweekday.contains(&(self.wday(i) as u32)))
            || (self.nwdaymask.is_some() && !self.nwdaymask.as_ref().unwrap().get(i as usize).copied().unwrap_or(false))
            || ((!rr.bymonthday.is_empty() || !rr.bynmonthday.is_empty())
                && !rr.bymonthday.contains(&self.mday(i))
                && !rr.bynmonthday.contains(&self.nmday(i)))
            || (!rr.byyearday.is_empty()
                && ((i < self.yearlen && !rr.byyearday.contains(&(i + 1)) && !rr.byyearday.contains(&(-self.yearlen + i)))
                    || (i >= self.yearlen
                        && !rr.byyearday.contains(&(i + 1 - self.yearlen))
                        && !rr.byyearday.contains(&(-self.nextyearlen + i - self.yearlen)))))
    }
}

// ------------------------------------------------------------------- series (recurring_ical_events)

struct Adapter<'c> {
    comp: &'c Comp,
    start: T,
    end: T,
    sequence: i64,
    rid: Option<T>,
    this_and_future: bool,
    exdates: Vec<T>,
    rdates: Vec<(T, Option<PeriodEnd>)>,
    rrules: Vec<String>,
}

fn key_error(name: &str) -> anyhow::Error {
    anyhow!("'{name}'")
}

impl<'c> Adapter<'c> {
    /// `xwr`: the calendar's X-WR-TIMEZONE, applied to this event's times (x_wr_timezone.to_standard).
    fn new(comp: &'c Comp, zones: &Zones, xwr: Option<&Zone>) -> Result<Adapter<'c>> {
        let wr = |t: T| match xwr {
            Some(z) => x_wr_convert(t, z),
            None => t,
        };
        let val = |p: &Prop| zones.value(&p.value, p.param("TZID")).map(wr);
        let dtstart_p = comp.get("DTSTART").ok_or_else(|| key_error("DTSTART"))?;
        let raw_start = val(dtstart_p)?;
        let raw_end = if let Some(p) = comp.get("DTEND") {
            val(p)?
        } else if let Some(p) = comp.get("DURATION") {
            let d = parse_duration(&p.value).ok_or_else(|| anyhow!("Invalid iCalendar duration: {}", p.value))?;
            let mut s = raw_start.clone();
            if d.num_seconds().rem_euclid(86_400) != 0 && s.is_date() {
                s = s.to_dt(None);
            }
            s.add(d)
        } else if raw_start.is_date() {
            raw_start.add(Duration::days(1))
        } else {
            raw_start.clone()
        };
        let v = make_comparable(&[&raw_start, &raw_end]);
        let (start, end) = if cmp_c(&v[0], &v[1]) == Ordering::Greater { (v[1].clone(), v[0].clone()) } else { (v[0].clone(), v[1].clone()) };
        let sequence = match comp.get("SEQUENCE") {
            Some(p) => p.value.trim().parse::<i64>().unwrap_or(-1),
            None => -1,
        };
        let (rid, this_and_future) = match comp.get("RECURRENCE-ID") {
            Some(p) => (Some(val(p)?), p.param("RANGE") == Some("THISANDFUTURE")),
            None => (None, false),
        };
        let mut exdates = Vec::new();
        for p in comp.all("EXDATE") {
            for v in p.value.split(',') {
                exdates.push(wr(zones.value(v, p.param("TZID"))?));
            }
        }
        let mut rdates = Vec::new();
        for p in comp.all("RDATE") {
            for v in p.value.split(',') {
                if v.contains('/') {
                    let (s, e) = zones.period(v, p.param("TZID"))?;
                    rdates.push((s, Some(e)));
                } else {
                    rdates.push((wr(zones.value(v, p.param("TZID"))?), None));
                }
            }
        }
        let rrules = comp.all("RRULE").map(|p| p.value.clone()).filter(|s| !s.is_empty()).collect();
        Ok(Adapter { comp, start, end, sequence, rid, this_and_future, exdates, rdates, rrules })
    }

    fn duration(&self) -> Duration {
        sub_t(&self.end, &self.start)
    }
    fn recurrence_ids(&self) -> Vec<NaiveDateTime> {
        self.rid.as_ref().map(recurrence_ids).unwrap_or_default()
    }
    fn is_modification(&self) -> bool {
        self.rid.is_some()
    }
    fn has_recurrence_rules(&self) -> bool {
        self.comp.get("RRULE").is_some() || self.comp.get("RDATE").is_some() || self.comp.get("EXDATE").is_some()
    }
    fn extend_query_span_by(&self) -> (Duration, Duration) {
        let mut sub = self.duration();
        let mut add = Duration::zero();
        if let Some(rid) = &self.rid {
            let v = make_comparable(&[&self.start, &self.end, rid]);
            if cmp_c(&v[0], &v[2]) == Ordering::Less {
                add = sub_t(&v[2], &v[0]);
            }
            if cmp_c(&v[0], &v[2]) == Ordering::Greater {
                sub = sub_t(&v[1], &v[2]);
            }
        }
        (sub, add)
    }
    fn move_recurrences_by(&self) -> Duration {
        match (&self.rid, self.this_and_future) {
            (Some(rid), true) => sub_t(&self.start, rid),
            _ => Duration::zero(),
        }
    }
    fn is_in_span(&self, a: &T, b: &T) -> Result<bool> {
        span_contains(a, b, &self.start, &self.end)
    }
}

/// recurring_ical_events.util.time_span_contains_event (stops exclusive, starts inclusive).
fn span_contains(span_start: &T, span_stop: &T, ev_start: &T, ev_stop: &T) -> Result<bool> {
    let v = make_comparable(&[span_start, span_stop, ev_start, ev_stop]);
    let (ss, se, es, ee) = (&v[0], &v[1], &v[2], &v[3]);
    if cmp_c(es, ee) == Ordering::Greater {
        bail!("the event must start before it ends");
    }
    if cmp_c(ss, se) == Ordering::Greater {
        bail!("the time span must start before it ends");
    }
    let eq = |a: &T, b: &T| cmp_c(a, b) == Ordering::Equal;
    let lt = |a: &T, b: &T| cmp_c(a, b) == Ordering::Less;
    let le = |a: &T, b: &T| cmp_c(a, b) != Ordering::Greater;
    Ok(if eq(es, ee) {
        if eq(ss, se) {
            eq(es, ss)
        } else {
            le(ss, es) && lt(es, se)
        }
    } else if eq(ss, se) {
        le(es, ss) && lt(ss, ee)
    } else {
        lt(es, se) && lt(ss, ee)
    })
}

/// One RRULE ready to expand: the dateutil rule plus its UNTIL in comparable form.
struct SeriesRule {
    rule: Rule,
    until: Option<T>,
}

struct Core<'c, 'a> {
    core: &'a Adapter<'c>,
    tz: Option<Zone>,
    original_all_dates: bool,
    check_ex_dt: HashSet<NaiveDateTime>,
    check_ex_date: HashSet<NaiveDate>,
    replace_ends: HashMap<NaiveDateTime, Duration>,
    rdate_set: Vec<T>,
    rules: Vec<SeriesRule>,
}

impl<'c, 'a> Core<'c, 'a> {
    fn new(core: &'a Adapter<'c>) -> Result<Self> {
        let mut check_ex_dt = HashSet::new();
        let mut check_ex_date = HashSet::new();
        for ex in &core.exdates {
            check_ex_dt.extend(recurrence_ids(ex));
            if let T::Date(d) = ex {
                check_ex_date.insert(*d);
            }
        }
        let mut replace_ends = HashMap::new();
        let mut rdates: Vec<T> = Vec::new();
        for (r, period) in &core.rdates {
            rdates.push(r.clone());
            if let Some(pe) = period {
                let d = match pe {
                    PeriodEnd::Dur(d) => *d,
                    PeriodEnd::End(e) => sub_t(e, r),
                };
                for id in recurrence_ids(r) {
                    replace_ends.insert(id, d);
                }
            }
        }
        // make_all_dates_comparable
        let mut all: Vec<&T> = vec![&core.start, &core.end];
        all.extend(core.exdates.iter());
        all.extend(rdates.iter());
        let is_all_dates = all.iter().all(|t| t.is_date());
        let tz = all.iter().find_map(|t| t.zone().cloned());
        let start = core.start.to_dt(tz.as_ref());
        let rdates: Vec<T> = rdates.iter().map(|r| r.to_dt(tz.as_ref())).collect();
        for ex in &core.exdates {
            // converted exdates only matter where they are naive (floating series)
            if tz.is_none() {
                check_ex_dt.insert(ex.to_dt(None).wall());
            }
        }
        let mut rules = Vec::new();
        let mut last_until: Option<T> = None;
        for s in &core.rrules {
            let raw = RawRule::parse(s)?;
            let until = match &raw.until {
                None => None,
                Some(u) => {
                    let s = u.trim();
                    let wall = parse_naive(s).ok_or_else(|| anyhow!("invalid until date"))?;
                    // dateutil + recurring_ical_events' fallback: all-day -> the date; floating -> the wall
                    // time (a Z is dropped); zoned -> UTC (a time without Z, or a date, is taken as UTC)
                    Some(if is_all_dates {
                        T::Float(midnight(wall.date()))
                    } else {
                        match &tz {
                            None => T::Float(wall),
                            Some(_) => T::Zoned(wall, Zone::Utc),
                        }
                    })
                }
            };
            let rule = Rule::build(&raw, start.wall())?;
            if let Some(u) = &until {
                if last_until.as_ref().map(|l| cmp_t(u, l) == Ordering::Greater).unwrap_or(true) {
                    last_until = Some(u.clone());
                }
            }
            rules.push(SeriesRule { rule, until });
        }
        let mut rdate_set = rdates;
        if last_until.as_ref().map(|l| cmp_t(&start, l) != Ordering::Greater).unwrap_or(true) {
            rdate_set.push(start.clone());
        }
        let original_all_dates = core.start.is_date() && core.end.is_date();
        Ok(Core { core, tz, original_all_dates, check_ex_dt, check_ex_date, replace_ends, rdate_set, rules })
    }

    fn make(&self, wall: NaiveDateTime) -> T {
        match &self.tz {
            Some(z) => T::Zoned(wall, z.clone()),
            None => T::Float(wall),
        }
    }

    /// RecurrenceRules.rrule_between: every start in [a, b] (both inclusive), rule by rule.
    fn rrule_between(&self, a: &T, b: &T) -> Result<Vec<T>> {
        let a = a.to_dt(self.tz.as_ref());
        let b = b.to_dt(self.tz.as_ref());
        let mut out = Vec::new();
        // the rruleset of RDATEs (+ DTSTART): sorted, de-duplicated
        let mut set = self.rdate_set.clone();
        set.sort_by(cmp_t);
        set.dedup_by(|x, y| cmp_t(x, y) == Ordering::Equal);
        for t in set {
            if cmp_t(&t, &b) == Ordering::Greater {
                break;
            }
            if cmp_t(&t, &a) != Ordering::Less {
                out.push(t);
            }
        }
        for sr in &self.rules {
            let mut err = None;
            sr.rule.iterate(&mut |wall| {
                let t = self.make(wall);
                if let Some(u) = &sr.until {
                    if cmp_t(&t, u) == Ordering::Greater {
                        return false;
                    }
                }
                if cmp_t(&t, &b) == Ordering::Greater {
                    return false;
                }
                if cmp_t(&t, &a) != Ordering::Less {
                    out.push(t);
                }
                true
            })
            .unwrap_or_else(|e| err = Some(e));
            if let Some(e) = err {
                return Err(e);
            }
        }
        Ok(out)
    }

    fn convert_to_original_type(&self, t: T) -> T {
        if self.original_all_dates {
            T::Date(t.date())
        } else {
            t
        }
    }
}

struct Occurrence<'c, 'a> {
    adapter: &'a Adapter<'c>,
    start: T,
    end: T,
}

/// recurring_ical_events.series.Series.between for one UID.
fn series_between<'c, 'a>(components: &'a [Adapter<'c>], span_start: &T, span_stop: &T) -> Result<Vec<Occurrence<'c, 'a>>> {
    let mut rid_to_mod: HashMap<NaiveDateTime, usize> = HashMap::new();
    let mut this_and_future: Vec<NaiveDateTime> = Vec::new();
    let mut core: Option<usize> = None;
    let mut mods: Vec<usize> = Vec::new();
    for (i, c) in components.iter().enumerate() {
        if c.is_modification() {
            let ids = c.recurrence_ids();
            for id in &ids {
                let keep = match rid_to_mod.get(id) {
                    Some(&j) => components[j].sequence >= c.sequence,
                    None => false,
                };
                if !keep {
                    rid_to_mod.insert(*id, i);
                }
            }
            if c.this_and_future {
                this_and_future.push(ids[0]);
            }
        } else if core.map(|j| components[j].sequence < c.sequence).unwrap_or(true) {
            core = Some(i);
        }
    }
    for c in 0..components.len() {
        if rid_to_mod.values().any(|&v| v == c) && !mods.contains(&c) {
            mods.push(c);
        }
    }
    this_and_future.sort();
    let rec = match core {
        Some(i) => Some(Core::new(&components[i])?),
        None => None,
    };
    let core_seq = rec.as_ref().map(|r| r.core.sequence).unwrap_or(-1);
    // span extension
    let (mut sub, mut add) = match &rec {
        Some(r) => r.core.extend_query_span_by(),
        None => (Duration::zero(), Duration::zero()),
    };
    for id in &this_and_future {
        let (s, a) = components[rid_to_mod[id]].extend_query_span_by();
        sub = sub.max(s);
        add = add.max(a);
    }
    let get_any = |ids: &[NaiveDateTime]| -> Option<usize> {
        let mut r = None;
        for id in ids {
            if let Some(&v) = rid_to_mod.get(id) {
                r = Some(v);
            }
        }
        r
    };
    let rrule_between = |a: &T, b: &T| -> Result<Vec<T>> {
        match &rec {
            Some(r) => r.rrule_between(&a.add(-sub), &b.add(add)),
            None => Ok(vec![]),
        }
    };
    let exdated = |ids: &[NaiveDateTime]| -> bool { rec.as_ref().map(|r| ids.iter().any(|i| r.check_ex_dt.contains(i))).unwrap_or(false) };

    let mut out = Vec::new();
    let mut returned_starts: HashSet<Key> = HashSet::new();
    let mut returned_mods: HashSet<usize> = HashSet::new();
    if let Some(r) = &rec {
        for start in rrule_between(span_start, span_stop)? {
            let ids = recurrence_ids(&start);
            if returned_starts.contains(&start.key()) || r.check_ex_date.contains(&start.date()) || exdated(&ids) {
                continue;
            }
            match get_any(&ids) {
                None => {
                    returned_starts.insert(start.key());
                    // the core, or a RANGE=THISANDFUTURE modification before this one
                    let mut comp: &Adapter = r.core;
                    for mid in &this_and_future {
                        if *mid < ids[0] {
                            comp = &components[rid_to_mod[mid]];
                        } else {
                            break;
                        }
                    }
                    let occ_start = start.add(comp.move_recurrences_by());
                    let mut dur = comp.duration();
                    for id in &ids {
                        if let Some(d) = r.replace_ends.get(id) {
                            dur = *d;
                        }
                    }
                    let occ_end = occ_start.add(dur);
                    let (s, e) = (r.convert_to_original_type(occ_start), r.convert_to_original_type(occ_end));
                    if span_contains(span_start, span_stop, &s, &e)? {
                        out.push(Occurrence { adapter: comp, start: s, end: e });
                    }
                }
                Some(m) => {
                    if !returned_mods.insert(m) {
                        continue;
                    }
                    let a = &components[m];
                    if a.is_in_span(span_start, span_stop)? {
                        out.push(Occurrence { adapter: a, start: a.start.clone(), end: a.end.clone() });
                    }
                }
            }
        }
    }
    for &m in &mods {
        let a = &components[m];
        if returned_mods.contains(&m) || exdated(&a.recurrence_ids()) {
            continue;
        }
        // skip_core_modification
        if a.has_recurrence_rules() && a.is_modification() && a.sequence < core_seq {
            let ids = a.recurrence_ids();
            let mut in_rule = false;
            if let Some(first) = ids.first() {
                let day = T::Float(midnight(first.date()));
                let next = T::Float(midnight(first.date() + Duration::days(1)));
                for start in rrule_between(&day, &next)? {
                    let sids = recurrence_ids(&start);
                    if rec.as_ref().map(|r| r.check_ex_date.contains(&start.date())).unwrap_or(false) || exdated(&sids) {
                        continue;
                    }
                    if sids.iter().any(|s| ids.contains(s)) {
                        in_rule = true;
                        break;
                    }
                }
                if !in_rule {
                    continue; // has_recurrence_id_in_rrule == True -> skip
                }
            }
        }
        if a.is_in_span(span_start, span_stop)? {
            returned_mods.insert(m);
            out.push(Occurrence { adapter: a, start: a.start.clone(), end: a.end.clone() });
        }
    }
    Ok(out)
}

/// Timed meetings in an iCal file overlapping [start, end), sorted by start.
pub fn upcoming_events(ics: &[u8], start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Vec<Event>> {
    upcoming_events_with_local(ics, start, end, &local_offset)
}

/// `upcoming_events` with the local-time rule for floating times injected (tests use a fixed offset).
fn upcoming_events_with_local(ics: &[u8], start: DateTime<Utc>, end: DateTime<Utc>, local: &dyn Fn(NaiveDateTime) -> i32) -> Result<Vec<Event>> {
    let text = String::from_utf8_lossy(ics);
    let cal = parse_ics(&text)?;
    let zones = Zones::new(&cal);
    // calendars that rely on X-WR-TIMEZONE (Google): UTC and floating times of the calendar's own
    // events are moved into that zone, as recurring_ical_events.of() does via x_wr_timezone
    let xwr = match cal.get("X-WR-TIMEZONE") {
        Some(p) => {
            let name = p.value.as_str();
            Some(Zone::Iana(known_tz(name).ok_or_else(|| anyhow!("'No time zone found with key {name}'"))?))
        }
        None => None,
    };
    let direct: Vec<*const Comp> = cal.subs.iter().filter(|c| c.name == "VEVENT").map(|c| c as *const Comp).collect();
    let mut vevents = Vec::new();
    cal.walk("VEVENT", &mut vevents);
    // group by UID, in order of first appearance; a missing UID is its own series
    let mut order: Vec<Option<String>> = Vec::new();
    let mut groups: Vec<Vec<Adapter>> = Vec::new();
    for c in vevents {
        let a = Adapter::new(c, &zones, xwr.as_ref().filter(|_| direct.contains(&(c as *const Comp))))?;
        let uid = c.get("UID").map(|p| p.value.clone());
        match uid.as_ref().and_then(|u| order.iter().position(|o| o.as_ref() == Some(u))) {
            Some(i) => groups[i].push(a),
            None => {
                order.push(uid);
                groups.push(vec![a]);
            }
        }
    }
    let span_start = T::Zoned(start.naive_utc(), Zone::Utc);
    let span_stop = T::Zoned(end.naive_utc(), Zone::Utc);
    let mut out = Vec::new();
    for g in &groups {
        for occ in series_between(g, &span_start, &span_stop)? {
            let (wall, off) = match &occ.start {
                T::Date(_) => continue, // all-day events
                T::Float(w) => (*w, local(*w)),
                T::Zoned(w, z) => (*w, z.offset(*w)),
            };
            let c = occ.adapter.comp;
            let text = |name: &str| c.get(name).map(|p| unescape_text(&p.value));
            if text("TRANSP").unwrap_or_default().to_uppercase() == "TRANSPARENT" {
                continue; // "free" blocks aren't meetings
            }
            if text("STATUS").unwrap_or_default().to_uppercase() == "CANCELLED" {
                continue;
            }
            let end = match &occ.end {
                T::Date(_) => None,
                T::Float(w) => Some((*w - Duration::seconds(local(*w) as i64)).and_utc()),
                T::Zoned(w, z) => Some((*w - Duration::seconds(z.offset(*w) as i64)).and_utc()),
            };
            out.push(Event {
                uid: format!("{}{}", text("UID").unwrap_or_default(), isoformat(wall, off)),
                title: text("SUMMARY").unwrap_or_else(|| "Meeting".to_string()),
                start: (wall - Duration::seconds(off as i64)).and_utc(),
                end,
                attendees: vec![],
                meet_link: String::new(),
                html_link: String::new(),
            });
        }
    }
    out.sort_by_key(|e| e.start);
    Ok(out)
}

// ------------------------------------------------------------------------------------------ watcher

type GoogleFetch = dyn Fn(&dyn JsonGetter, DateTime<Utc>, DateTime<Utc>) -> Result<Vec<Event>> + Send + Sync;
type IcsFetch = dyn Fn(&str, DateTime<Utc>, DateTime<Utc>) -> Result<Vec<Event>> + Send + Sync;

#[derive(Default)]
struct WatchState {
    events: Vec<Event>,
    prompted: HashSet<String>,
    last_fetch: Option<Instant>,
    last_error: String,
}

struct WatchInner {
    get_url: Box<dyn Fn() -> String + Send + Sync>,
    on_meeting: Box<dyn Fn(&Event) + Send + Sync>,
    lead_min: Box<dyn Fn() -> f64 + Send + Sync>,
    poll_s: f64,
    google: Option<Arc<dyn JsonGetter>>,
    google_fetch: Box<GoogleFetch>,
    ics_fetch: Box<IcsFetch>,
    state: Mutex<WatchState>,
    stopped: Mutex<bool>,
    wake: Condvar,
}

/// Polls the calendar and calls `on_meeting` once per meeting, from `lead_min` minutes before its start
/// until 5 minutes after. Errors are kept in `last_error`, never raised.
#[derive(Clone)]
pub struct CalendarWatcher {
    inner: Arc<WatchInner>,
}

pub const TICK_S: u64 = 15;
pub const POLL_S: f64 = 300.0;

enum Source {
    Google(Arc<dyn JsonGetter>),
    Ics(String),
}

impl CalendarWatcher {
    /// `get_url`: the iCal link (may be empty); `google`: used instead of the link while connected.
    pub fn new(
        get_url: impl Fn() -> String + Send + Sync + 'static,
        on_meeting: impl Fn(&Event) + Send + Sync + 'static,
        lead_min: impl Fn() -> f64 + Send + Sync + 'static,
        poll_s: f64,
        google: Option<Arc<dyn JsonGetter>>,
    ) -> CalendarWatcher {
        CalendarWatcher {
            inner: Arc::new(WatchInner {
                get_url: Box::new(get_url),
                on_meeting: Box::new(on_meeting),
                lead_min: Box::new(lead_min),
                poll_s,
                google,
                google_fetch: Box::new(|g, a, b| google_events(g, a, b)),
                ics_fetch: Box::new(|url, a, b| upcoming_events(&fetch_ics(url, 20.0)?, a, b)),
                state: Mutex::new(WatchState::default()),
                stopped: Mutex::new(false),
                wake: Condvar::new(),
            }),
        }
    }

    /// Replace how events are fetched (tests). Call before `start`/cloning.
    pub fn with_fetchers(
        mut self,
        google_fetch: impl Fn(&dyn JsonGetter, DateTime<Utc>, DateTime<Utc>) -> Result<Vec<Event>> + Send + Sync + 'static,
        ics_fetch: impl Fn(&str, DateTime<Utc>, DateTime<Utc>) -> Result<Vec<Event>> + Send + Sync + 'static,
    ) -> CalendarWatcher {
        let inner = Arc::get_mut(&mut self.inner).expect("with_fetchers before the watcher is shared");
        inner.google_fetch = Box::new(google_fetch);
        inner.ics_fetch = Box::new(ics_fetch);
        self
    }

    pub fn start(&self) {
        let me = self.clone();
        let _ = std::thread::Builder::new().name("calendar".into()).spawn(move || me.run());
    }

    pub fn stop(&self) {
        *self.inner.stopped.lock() = true;
        self.inner.wake.notify_all();
    }

    pub fn last_error(&self) -> String {
        self.inner.state.lock().last_error.clone()
    }

    /// The meetings from the last fetch.
    pub fn events(&self) -> Vec<Event> {
        self.inner.state.lock().events.clone()
    }

    /// Replace the known meetings (tests).
    pub fn set_events(&self, events: Vec<Event>) {
        self.inner.state.lock().events = events;
    }

    /// The next meeting that hasn't started more than 5 minutes ago, from the last fetch (no network).
    pub fn next_event(&self, now: Option<DateTime<Utc>>) -> Option<Event> {
        let now = now.unwrap_or_else(Utc::now);
        self.inner.state.lock().events.iter().find(|e| e.start + Duration::minutes(5) >= now).cloned()
    }

    /// A meeting happening right now (from 5 min before its start to its end), for "Take notes now".
    pub fn current_event(&self, now: Option<DateTime<Utc>>) -> Option<Event> {
        let now = now.unwrap_or_else(Utc::now);
        self.inner
            .state
            .lock()
            .events
            .iter()
            .find(|e| {
                let end = e.end.unwrap_or(e.start + Duration::minutes(30));
                e.start - Duration::minutes(5) <= now && now <= end
            })
            .cloned()
    }

    pub fn refresh_now(&self) {
        self.inner.state.lock().last_fetch = None;
    }

    fn source(&self) -> Option<Source> {
        if let Some(g) = &self.inner.google {
            if g.connected() {
                return Some(Source::Google(g.clone()));
            }
        }
        let url = (self.inner.get_url)();
        if url.is_empty() {
            None
        } else {
            Some(Source::Ics(url))
        }
    }

    /// Fetch now (on the calling thread). Errors end up in last_error, never raised.
    pub fn fetch(&self, now: Option<DateTime<Utc>>) {
        let Some(src) = self.source() else {
            let mut st = self.inner.state.lock();
            st.events.clear();
            st.last_error.clear();
            return;
        };
        let now = now.unwrap_or_else(Utc::now);
        let (a, b) = (now - Duration::minutes(10), now + Duration::hours(12));
        let r = match &src {
            Source::Google(g) => (self.inner.google_fetch)(g.as_ref(), a, b),
            Source::Ics(url) => (self.inner.ics_fetch)(url, a, b),
        };
        let mut st = self.inner.state.lock();
        match r {
            Ok(evs) => {
                st.events = evs;
                st.last_error.clear();
            }
            Err(e) => {
                st.last_error = e.to_string();
                log::warn!("calendar fetch failed");
            }
        }
        st.last_fetch = Some(Instant::now());
    }

    /// One 15-second tick of the watcher thread: refetch when due, prompt for meetings starting now.
    pub fn tick(&self, now: DateTime<Utc>) {
        if self.source().is_none() {
            self.inner.state.lock().events.clear();
            return;
        }
        let due = match self.inner.state.lock().last_fetch {
            None => true,
            Some(t) => t.elapsed().as_secs_f64() > self.inner.poll_s,
        };
        if due {
            self.fetch(Some(now));
        }
        let lead = Duration::milliseconds(((self.inner.lead_min)() * 60_000.0) as i64);
        let mut due_now = Vec::new();
        {
            let mut st = self.inner.state.lock();
            let evs = st.events.clone();
            for ev in evs {
                if st.prompted.contains(&ev.uid) {
                    continue;
                }
                // prompt from `lead` before the start until 5 minutes after it
                if ev.start - lead <= now && now <= ev.start + Duration::minutes(5) {
                    st.prompted.insert(ev.uid.clone());
                    due_now.push(ev);
                }
            }
        }
        for ev in &due_now {
            (self.inner.on_meeting)(ev);
        }
    }

    fn run(&self) {
        loop {
            {
                let mut stopped = self.inner.stopped.lock();
                if !*stopped {
                    self.inner.wake.wait_for(&mut stopped, std::time::Duration::from_secs(TICK_S));
                }
                if *stopped {
                    return;
                }
            }
            self.tick(Utc::now());
        }
    }
}

// -------------------------------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/calendar/");

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn iso_utc(d: DateTime<Utc>) -> String {
        isoformat(d.naive_utc(), 0)
    }

    #[test]
    fn ics_matches_python_reference() {
        let cases: Value = serde_json::from_str(&std::fs::read_to_string(format!("{FIX}expected.json")).unwrap()).unwrap();
        let mut n = 0;
        for case in cases.as_array().unwrap() {
            let file = case["file"].as_str().unwrap();
            let ics = std::fs::read(format!("{FIX}{file}")).unwrap();
            let (a, b) = (utc(case["start"].as_str().unwrap()), utc(case["end"].as_str().unwrap()));
            let got = upcoming_events_with_local(&ics, a, b, &|_| -5 * 3600).unwrap();
            let got: Vec<Value> = got
                .iter()
                .map(|e| json!({"uid": e.uid, "title": e.title, "start": iso_utc(e.start), "end": e.end.map(iso_utc)}))
                .collect();
            assert_eq!(&Value::Array(got), &case["events"], "{file} {a} .. {b}");
            n += 1;
        }
        assert_eq!(n, 9);
    }

    #[test]
    fn rrule_engine_matches_dateutil() {
        let cases: Value = serde_json::from_str(&std::fs::read_to_string(format!("{FIX}rrules.json")).unwrap()).unwrap();
        for case in cases.as_array().unwrap() {
            let start = NaiveDateTime::parse_from_str(case["dtstart"].as_str().unwrap(), "%Y%m%dT%H%M%S").unwrap();
            let rule_s = case["rule"].as_str().unwrap();
            let raw = RawRule::parse(rule_s).unwrap();
            let until = raw.until.as_deref().and_then(parse_naive);
            let rule = Rule::build(&raw, start).unwrap();
            let limit = NaiveDate::from_ymd_opt(2033, 1, 1).unwrap().and_time(NaiveTime::MIN);
            let mut got = Vec::new();
            rule.iterate(&mut |d| {
                if until.map(|u| d > u).unwrap_or(false) || d > limit {
                    return false;
                }
                got.push(d.format("%Y%m%dT%H%M%S").to_string());
                got.len() < 40
            })
            .unwrap();
            let want: Vec<String> = case["occurrences"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            assert_eq!(got, want, "{rule_s} from {start}");
        }
    }

    #[test]
    fn broken_calendars_are_errors() {
        let (a, b) = (utc("2026-01-01T00:00:00Z"), utc("2026-02-01T00:00:00Z"));
        let e = upcoming_events(b"<html><body>hi</body></html>", a, b).unwrap_err().to_string();
        assert!(e.contains("Content line could not be parsed"), "{e}");
        assert!(upcoming_events(b"", a, b).unwrap_err().to_string().contains("Found no components"));
        assert!(upcoming_events(b"BEGIN:VCALENDAR\nEND:VCALENDAR\n", a, b).unwrap().is_empty());
        let no_start = b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:x\nSUMMARY:y\nEND:VEVENT\nEND:VCALENDAR\n";
        assert_eq!(upcoming_events(no_start, a, b).unwrap_err().to_string(), "'DTSTART'");
        let bad_wr = b"BEGIN:VCALENDAR\nX-WR-TIMEZONE:Pacific Standard Time\nEND:VCALENDAR\n";
        assert_eq!(upcoming_events(bad_wr, a, b).unwrap_err().to_string(), "'No time zone found with key Pacific Standard Time'");
    }

    #[test]
    fn windows_zone_table_is_sorted_for_lookup() {
        assert!(WINDOWS_TO_OLSON.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(Zones::lookup_ids("Pacific Standard Time")[1], "America/Los_Angeles");
        assert_eq!(Zones::lookup_ids("/mozilla.org/20050126_1/Europe/Berlin")[1..3], ["20050126_1/Europe/Berlin", "Europe/Berlin"]);
    }

    #[test]
    fn fetch_ics_reads_files_and_http() {
        let dir = std::env::temp_dir().join(format!("yappr-cal-{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("basic.ics");
        std::fs::write(&p, b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").unwrap();
        let s = p.to_string_lossy().replace('\\', "/");
        assert_eq!(fetch_ics(&s, 5.0).unwrap(), b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n");
        assert_eq!(fetch_ics(&format!("file:///{s}"), 5.0).unwrap().len(), 32);
        assert!(fetch_ics(&dir.join("missing.ics").to_string_lossy(), 5.0).is_err());

        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for (i, conn) in listener.incoming().take(2).enumerate() {
                let mut c = conn.unwrap();
                let mut buf = [0u8; 2048];
                let _ = c.read(&mut buf);
                let resp: &[u8] = if i == 0 {
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello"
                } else {
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                };
                c.write_all(resp).unwrap();
            }
        });
        assert_eq!(fetch_ics(&format!("http://127.0.0.1:{port}/cal.ics"), 5.0).unwrap(), b"hello");
        assert_eq!(fetch_ics(&format!("http://127.0.0.1:{port}/cal.ics"), 5.0).unwrap_err().to_string(), "HTTP Error 404: Not Found");
    }

    // ---- ported from tests/test_google.py (events + watcher)
    const T0: &str = "2026-11-24T15:00:00Z";
    const T_END: &str = "2026-11-24T15:30:00Z";

    fn ev(extra: Value) -> Value {
        let mut base = json!({"id": "e1", "summary": "Client call", "start": {"dateTime": T0}, "end": {"dateTime": T_END}});
        for (k, v) in extra.as_object().unwrap() {
            base[k] = v.clone();
        }
        base
    }

    #[test]
    fn google_events_skip_what_isnt_a_meeting() {
        let items = vec![
            ev(json!({"id": "ok", "hangoutLink": "https://meet.google.com/abc-defg-hij", "htmlLink": "https://www.google.com/calendar/event?eid=x",
                "attendees": [{"email": "me@example.com", "self": true, "responseStatus": "accepted"},
                              {"email": "sam@example.com", "displayName": "Siobhan Byrne"},
                              {"email": "room1@example.com", "resource": true}]})),
            ev(json!({"id": "allday", "start": {"date": "2026-11-24"}})),
            ev(json!({"id": "declined", "attendees": [{"email": "me@example.com", "self": true, "responseStatus": "declined"}]})),
            ev(json!({"id": "cancelled", "status": "cancelled"})),
            ev(json!({"id": "free", "transparency": "transparent"})),
            ev(json!({"id": "ooo", "eventType": "outOfOffice"})),
        ];
        let out = parse_google_events(&items);
        assert_eq!(out.iter().map(|e| e.uid[..4].to_string()).collect::<Vec<_>>(), ["g:ok"]);
        let e = &out[0];
        assert_eq!(e.uid, "g:ok2026-11-24T15:00:00+00:00");
        assert_eq!(e.title, "Client call");
        assert_eq!(e.start, Utc.with_ymd_and_hms(2026, 11, 24, 15, 0, 0).unwrap());
        assert_eq!(e.end.unwrap() - e.start, Duration::minutes(30));
        assert_eq!(e.meet_link, "https://meet.google.com/abc-defg-hij");
        assert_eq!(e.attendees.iter().map(|a| a.email.as_str()).collect::<Vec<_>>(), ["me@example.com", "sam@example.com"]);
        assert!(e.attendees[0].me && !e.attendees[1].me);
        assert_eq!(e.attendees[1].name, "Siobhan Byrne");
    }

    #[test]
    fn meet_link_from_conference_data() {
        let e = &parse_google_events(&[ev(json!({"conferenceData": {"entryPoints": [
            {"entryPointType": "phone", "uri": "tel:+1"}, {"entryPointType": "video", "uri": "https://meet.google.com/x"}]}}))])[0];
        assert_eq!(e.meet_link, "https://meet.google.com/x");
    }

    #[test]
    fn google_events_sorted_and_offsets_converted() {
        let out = parse_google_events(&[
            ev(json!({"id": "b", "start": {"dateTime": "2026-11-24T17:00:00+01:00"}, "end": {}, "summary": ""})),
            ev(json!({"id": "a", "start": {"dateTime": "2026-11-24T10:00:00-05:00"}})),
        ]);
        assert_eq!(out[0].uid, "g:a2026-11-24T15:00:00+00:00");
        assert_eq!(out[1].uid, "g:b2026-11-24T16:00:00+00:00");
        assert_eq!(out[1].title, "Meeting");
        assert_eq!(out[1].end, None);
    }

    type Call = (String, Vec<(String, String)>);

    struct FakeGoogle {
        connected: std::sync::atomic::AtomicBool,
        calls: Mutex<Vec<Call>>,
    }

    impl JsonGetter for FakeGoogle {
        fn get_json(&self, url: &str, params: &[(String, String)]) -> Result<Value> {
            self.calls.lock().push((url.to_string(), params.to_vec()));
            Ok(json!({"items": [ev(json!({}))]}))
        }
        fn connected(&self) -> bool {
            self.connected.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    fn fake_google(connected: bool) -> Arc<FakeGoogle> {
        Arc::new(FakeGoogle { connected: connected.into(), calls: Mutex::new(vec![]) })
    }

    #[test]
    fn google_events_query() {
        let g = fake_google(true);
        let out = google_events(g.as_ref(), utc("2026-11-24T14:50:00Z"), utc("2026-11-25T02:50:00Z")).unwrap();
        assert_eq!(out.len(), 1);
        let calls = g.calls.lock();
        assert_eq!(calls[0].0, EVENTS_URL);
        let p: HashMap<_, _> = calls[0].1.iter().cloned().collect();
        assert_eq!(p["timeMin"], "2026-11-24T14:50:00Z");
        assert_eq!(p["timeMax"], "2026-11-25T02:50:00Z");
        assert_eq!((p["singleEvents"].as_str(), p["orderBy"].as_str(), p["maxResults"].as_str()), ("true", "startTime", "50"));
    }

    #[test]
    fn watcher_prefers_google_when_connected() {
        let calls = Arc::new(Mutex::new(Vec::<&str>::new()));
        let g = fake_google(true);
        let (c1, c2) = (calls.clone(), calls.clone());
        let w = CalendarWatcher::new(|| "https://example.com/basic.ics".into(), |_| {}, || 1.0, POLL_S, Some(g.clone() as Arc<dyn JsonGetter>))
            .with_fetchers(
                move |_, _, _| {
                    c1.lock().push("google");
                    Ok(vec![])
                },
                move |_, _, _| {
                    c2.lock().push("ics");
                    Ok(vec![])
                },
            );
        w.fetch(None);
        g.connected.store(false, std::sync::atomic::Ordering::SeqCst);
        w.fetch(None);
        assert_eq!(*calls.lock(), ["google", "ics"]);
    }

    #[test]
    fn watcher_error_is_kept_not_raised() {
        let w = CalendarWatcher::new(String::new, |_| {}, || 1.0, POLL_S, Some(fake_google(true) as Arc<dyn JsonGetter>))
            .with_fetchers(|_, _, _| Err(anyhow!("Google stopped accepting Yappr's sign-in.")), |_, _, _| Ok(vec![]));
        w.fetch(None);
        assert!(w.last_error().contains("stopped accepting"));
    }

    fn simple(uid: &str, title: &str, start: DateTime<Utc>, end: Option<DateTime<Utc>>) -> Event {
        Event { uid: uid.into(), title: title.into(), start, end, attendees: vec![], meet_link: String::new(), html_link: String::new() }
    }

    #[test]
    fn current_event_for_take_notes_now() {
        let w = CalendarWatcher::new(String::new, |_| {}, || 1.0, POLL_S, None);
        let start = Utc.with_ymd_and_hms(2026, 11, 24, 15, 0, 0).unwrap();
        w.set_events(vec![simple("a", "Standup", start, Some(start + Duration::minutes(15)))]);
        assert_eq!(w.current_event(Some(start + Duration::minutes(10))).unwrap().title, "Standup");
        assert!(w.current_event(Some(start + Duration::minutes(20))).is_none());
        assert_eq!(w.current_event(Some(start - Duration::minutes(4))).unwrap().title, "Standup");
        // no end: 30 minutes
        w.set_events(vec![simple("b", "Open", start, None)]);
        assert!(w.current_event(Some(start + Duration::minutes(29))).is_some());
        assert!(w.current_event(Some(start + Duration::minutes(31))).is_none());
    }

    #[test]
    fn next_event_skips_meetings_started_over_5_minutes_ago() {
        let w = CalendarWatcher::new(String::new, |_| {}, || 1.0, POLL_S, None);
        let s = Utc.with_ymd_and_hms(2026, 11, 24, 15, 0, 0).unwrap();
        w.set_events(vec![simple("a", "A", s, None), simple("b", "B", s + Duration::hours(1), None)]);
        assert_eq!(w.next_event(Some(s + Duration::minutes(5))).unwrap().title, "A");
        assert_eq!(w.next_event(Some(s + Duration::minutes(6))).unwrap().title, "B");
        assert!(w.next_event(Some(s + Duration::hours(2))).is_none());
    }

    #[test]
    fn tick_prompts_once_within_the_window_and_fetches_when_due() {
        let s = Utc.with_ymd_and_hms(2026, 11, 24, 15, 0, 0).unwrap();
        let prompted = Arc::new(Mutex::new(Vec::<String>::new()));
        let fetches = Arc::new(Mutex::new(0));
        let (p, f) = (prompted.clone(), fetches.clone());
        let w = CalendarWatcher::new(|| "https://example.com/basic.ics".into(), move |e| p.lock().push(e.title.clone()), || 2.0, POLL_S, None)
            .with_fetchers(|_, _, _| Ok(vec![]), move |_, _, _| {
                *f.lock() += 1;
                Ok(vec![simple("a", "Standup", s, None), simple("b", "Later", s + Duration::hours(1), None)])
            });
        w.tick(s - Duration::minutes(3)); // first tick fetches; too early to ask
        assert_eq!(*fetches.lock(), 1);
        assert!(prompted.lock().is_empty());
        w.tick(s - Duration::minutes(2)); // lead = 2 min
        w.tick(s); // asked once only
        assert_eq!(*prompted.lock(), ["Standup"]);
        assert_eq!(*fetches.lock(), 1); // not due again within poll_s
        w.refresh_now();
        w.tick(s + Duration::minutes(5));
        assert_eq!(*fetches.lock(), 2);
        assert_eq!(*prompted.lock(), ["Standup"]);
        w.tick(s + Duration::minutes(66)); // more than 5 min after the start: never asked
        assert_eq!(*prompted.lock(), ["Standup"]);
    }

    #[test]
    fn no_source_clears_events() {
        let w = CalendarWatcher::new(String::new, |_| {}, || 1.0, POLL_S, Some(fake_google(false) as Arc<dyn JsonGetter>));
        w.set_events(vec![simple("a", "A", Utc::now(), None)]);
        w.tick(Utc::now());
        assert!(w.events().is_empty());
        w.set_events(vec![simple("a", "A", Utc::now(), None)]);
        w.fetch(None);
        assert!(w.events().is_empty() && w.last_error().is_empty());
    }

    #[test]
    fn watcher_thread_stops() {
        let w = CalendarWatcher::new(String::new, |_| {}, || 1.0, POLL_S, None);
        w.start();
        w.stop();
    }
}
