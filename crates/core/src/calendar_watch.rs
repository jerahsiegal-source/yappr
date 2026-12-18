use crate::google_auth::GoogleAccount;
use anyhow::{anyhow, ensure, Result};
use chrono::{DateTime, NaiveDateTime, TimeDelta as Delta, TimeZone, Utc};
use ical::property::Property;
use rrule::{RRule, RRuleSet, Tz, Unvalidated};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::Read,
    time::{Duration, Instant},
};
type Time = DateTime<Utc>;
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Event {
    pub uid: String,
    pub title: String,
    pub start: Time,
    pub end: Option<Time>,
    #[serde(default)]
    pub attendees: Vec<Attendee>,
    #[serde(default)]
    pub meet_link: String,
    #[serde(default)]
    pub html_link: String,
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Attendee {
    pub name: String,
    pub email: String,
    pub me: bool,
}
impl Event {
    pub fn event_info(&self) -> Value {
        let mut v = json!({});
        let people = self
            .attendees
            .iter()
            .filter(|a| !a.me)
            .map(|a| json!({"name":a.name,"email":a.email}))
            .collect::<Vec<_>>();
        if !people.is_empty() {
            v["attendees"] = json!(people)
        }
        if !self.meet_link.is_empty() {
            v["meet_link"] = json!(self.meet_link)
        }
        if !self.html_link.is_empty() {
            v["calendar_link"] = json!(self.html_link)
        }
        v
    }
}
pub fn allowed_link(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some("calendar.google.com" | "www.google.com" | "meet.google.com")
            )
    })
}
pub fn event_block(v: &Value) -> String {
    let names = list(&v["attendees"])
        .filter_map(|a| nonempty(&a["name"]).or_else(|| nonempty(&a["email"])))
        .collect::<Vec<_>>();
    let mut s = String::new();
    if !names.is_empty() {
        s += &format!("**With:** {}\n\n", names.join(", "))
    }
    if let Some(link) = nonempty(&v["meet_link"]) {
        s += &format!("**Call:** {link}\n\n")
    }
    if let Some(link) = nonempty(&v["calendar_link"]) {
        s += &format!("**Calendar:** [open the event]({link})\n\n")
    }
    s
}
pub fn attendee_names(v: &Value) -> Vec<String> {
    list(&v["attendees"])
        .filter_map(|a| nonempty(&a["name"]))
        .filter(|s| !s.contains('@'))
        .map(str::to_owned)
        .collect()
}
fn nonempty(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
pub fn parse_google_events(items: &[Value]) -> Result<Vec<Event>> {
    let mut out = vec![];
    for it in items {
        let Some(st) = nonempty(&it["start"]["dateTime"]) else {
            continue;
        };
        if it["status"] == "cancelled"
            || it["transparency"] == "transparent"
            || matches!(
                it["eventType"].as_str(),
                Some("outOfOffice" | "focusTime" | "workingLocation" | "birthday")
            )
        {
            continue;
        }
        let people = list(&it["attendees"])
            .filter(|a| a["resource"] != true)
            .collect::<Vec<_>>();
        if people
            .iter()
            .any(|a| a["self"] == true && a["responseStatus"] == "declined")
        {
            continue;
        }
        let start = st.parse::<Time>()?;
        let end = nonempty(&it["end"]["dateTime"])
            .map(str::parse)
            .transpose()?;
        let meet = nonempty(&it["hangoutLink"]).or_else(|| {
            list(&it["conferenceData"]["entryPoints"])
                .filter(|e| e["entryPointType"] == "video")
                .find_map(|e| nonempty(&e["uri"]))
        });
        out.push(Event {
            uid: format!(
                "g:{}{}",
                it["id"].as_str().unwrap_or_default(),
                start.to_rfc3339()
            ),
            title: nonempty(&it["summary"]).unwrap_or("Meeting").into(),
            start,
            end,
            attendees: people
                .into_iter()
                .map(|a| Attendee {
                    name: a["displayName"].as_str().unwrap_or_default().into(),
                    email: a["email"].as_str().unwrap_or_default().into(),
                    me: a["self"] == true,
                })
                .collect(),
            meet_link: meet.unwrap_or_default().into(),
            html_link: it["htmlLink"].as_str().unwrap_or_default().into(),
        })
    }
    out.sort_by_key(|e| e.start);
    Ok(out)
}
pub fn google_events(account: &GoogleAccount, start: Time, end: Time) -> Result<Vec<Event>> {
    let v = account.events(start, end)?;
    parse_google_events(v["items"].as_array().map_or(&[], Vec::as_slice))
}
pub fn fetch_ics(url: &str) -> Result<Vec<u8>> {
    if ["http://", "https://", "webcal://"]
        .iter()
        .any(|p| url.starts_with(p))
    {
        let mut data = vec![];
        ureq::get(&url.replacen("webcal://", "https://", 1))
            .timeout(Duration::from_secs(20))
            .call()
            .map_err(|_| anyhow!("Calendar fetch failed"))?
            .into_reader()
            .read_to_end(&mut data)?;
        Ok(data)
    } else {
        Ok(std::fs::read(url.strip_prefix("file:///").unwrap_or(url))?)
    }
}
fn prop<'a>(p: &'a [Property], k: &str) -> Option<&'a Property> {
    p.iter().find(|x| x.name.eq_ignore_ascii_case(k))
}
fn val<'a>(p: &'a [Property], k: &str) -> Option<&'a str> {
    prop(p, k)?.value.as_deref()
}
fn zone(p: &Property) -> Result<Tz> {
    let Some(name) = p
        .params
        .iter()
        .flatten()
        .find(|(k, _)| k.eq_ignore_ascii_case("TZID"))
        .and_then(|(_, v)| v.first())
    else {
        return Ok(Tz::LOCAL);
    };
    let name = match name.trim_matches('"') {
        "Eastern Standard Time" => "America/New_York",
        "Pacific Standard Time" => "America/Los_Angeles",
        "Central Standard Time" => "America/Chicago",
        "Mountain Standard Time" => "America/Denver",
        "GMT Standard Time" => "Europe/London",
        s => s,
    };
    Ok(name.parse::<chrono_tz::Tz>()?.into())
}
fn dt(p: &Property, s: &str) -> Result<DateTime<Tz>> {
    let tz = if s.ends_with('Z') { Tz::UTC } else { zone(p)? };
    let n = NaiveDateTime::parse_from_str(s.trim_end_matches('Z'), "%Y%m%dT%H%M%S")?;
    tz.from_local_datetime(&n)
        .earliest()
        .ok_or_else(|| anyhow!("Invalid calendar time"))
}
fn date(p: &[Property], key: &str) -> Result<Option<DateTime<Tz>>> {
    let Some(s) = val(p, key).filter(|s| s.contains('T')) else {
        return Ok(None);
    };
    dt(prop(p, key).unwrap(), s).map(Some)
}
fn duration(s: &str) -> Option<Delta> {
    let c = re!(r"^P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$").captures(s)?;
    let mut n = 0i64;
    for (i, f) in [604800, 86400, 3600, 60, 1].into_iter().enumerate() {
        if let Some(m) = c.get(i + 1) {
            n = n.checked_add(m.as_str().parse::<i64>().ok()?.checked_mul(f)?)?
        }
    }
    Delta::try_seconds(n)
}
fn ignored(p: &[Property]) -> bool {
    val(p, "TRANSP").is_some_and(|s| s.eq_ignore_ascii_case("TRANSPARENT"))
        || val(p, "STATUS").is_some_and(|s| s.eq_ignore_ascii_case("CANCELLED"))
}
fn event_length(p: &[Property], first: DateTime<Tz>) -> Result<Delta> {
    Ok(date(p, "DTEND")?
        .map(|t| t - first)
        .or_else(|| val(p, "DURATION").and_then(duration))
        .unwrap_or_default())
}
pub fn upcoming_events(ics: &[u8], start: Time, end: Time) -> Result<Vec<Event>> {
    let mut out = vec![];
    let mut parser = ical::IcalParser::new(ics);
    let cal = parser.next().ok_or_else(|| anyhow!("Invalid calendar"))??;
    let mut ranges = Vec::new();
    let mut replaced = HashSet::new();
    for ev in &cal.events {
        let p = &ev.properties;
        if let Some(id) = date(p, "RECURRENCE-ID")? {
            let uid = val(p, "UID").unwrap_or("");
            replaced.insert((uid, id.timestamp()));
            if prop(p, "RECURRENCE-ID")
                .unwrap()
                .params
                .iter()
                .flatten()
                .any(|(key, values)| {
                    key.eq_ignore_ascii_case("RANGE")
                        && values
                            .iter()
                            .any(|v| v.eq_ignore_ascii_case("THISANDFUTURE"))
                })
            {
                let moved = date(p, "DTSTART")?.unwrap_or(id);
                ranges.push((uid, id, moved - id, event_length(p, moved)?, p));
            }
        }
    }
    for ev in &cal.events {
        let p = &ev.properties;
        let uid = val(p, "UID").unwrap_or("");
        let override_event = prop(p, "RECURRENCE-ID").is_some();
        if ignored(p) {
            continue;
        }
        let Some(first) = date(p, "DTSTART")? else {
            continue;
        };
        let length = event_length(p, first)?;
        // A moved occurrence can overlap the query even when its original time
        // was outside it. Expand only this series, then filter after shifting.
        let changes = ranges.iter().filter(|r| !override_event && r.0 == uid);
        let mut lookback = length;
        let mut advance = Delta::zero();
        for (_, _, shift, span, _) in changes.clone() {
            lookback = lookback.max(
                shift
                    .checked_add(span)
                    .ok_or_else(|| anyhow!("Invalid calendar shift"))?,
            );
            advance = advance.min(*shift);
        }
        let mut set = RRuleSet::new(first).rdate(first);
        for x in p {
            let Some(s) = x.value.as_deref() else {
                continue;
            };
            match x.name.as_str() {
                "RRULE" => set = set.rrule(s.parse::<RRule<Unvalidated>>()?.validate(first)?),
                "RDATE" | "EXDATE" => {
                    for v in s.split(',') {
                        let d = dt(x, v)?;
                        set = if x.name == "RDATE" {
                            set.rdate(d)
                        } else {
                            set.exdate(d)
                        }
                    }
                }
                _ => {}
            }
        }
        let from = start
            .checked_sub_signed(lookback)
            .ok_or_else(|| anyhow!("Invalid event duration"))?;
        let dates = set
            .after(from.with_timezone(&Tz::UTC))
            .before(
                end.checked_sub_signed(advance)
                    .ok_or_else(|| anyhow!("Invalid calendar shift"))?
                    .with_timezone(&Tz::UTC),
            )
            .all(u16::MAX);
        ensure!(!dates.limited, "Too many calendar recurrences");
        let mut seen = HashSet::new();
        for d in dates.dates {
            if !seen.insert(d) || !override_event && replaced.contains(&(uid, d.timestamp())) {
                continue;
            }
            let (d, length, p) = match changes.clone().filter(|r| r.1 < d).max_by_key(|r| r.1) {
                Some((_, _, shift, span, props)) => {
                    if ignored(props) {
                        continue;
                    }
                    (
                        d.checked_add_signed(*shift)
                            .ok_or_else(|| anyhow!("Invalid calendar shift"))?,
                        *span,
                        *props,
                    )
                }
                None => (d, length, p),
            };
            let at = d.to_utc();
            let until = at
                .checked_add_signed(length)
                .ok_or_else(|| anyhow!("Invalid event duration"))?;
            if at >= end || at < start && until <= start {
                continue;
            }
            let title = val(p, "SUMMARY")
                .unwrap_or("Meeting")
                .replace("\\,", ",")
                .replace("\\;", ";")
                .replace("\\n", "\n")
                .replace("\\\\", "\\");
            out.push(Event {
                uid: format!("{uid}{}", d.to_rfc3339()),
                title,
                start: at,
                end: Some(until),
                ..Default::default()
            })
        }
    }
    out.sort_by_key(|e| e.start);
    Ok(out)
}
pub const CHECK_SECONDS: u64 = 15;
const FETCH_INTERVAL: Duration = Duration::from_secs(300);
#[derive(Default)]
pub struct CalendarWatcher {
    pub events: Vec<Event>,
    pub last_error: String,
    prompted: HashSet<String>,
    last_fetch: Option<Instant>,
    failure: Option<&'static str>,
}
impl CalendarWatcher {
    pub fn next_event(&self, now: Time) -> Option<&Event> {
        self.events
            .iter()
            .find(|e| e.start + Delta::minutes(5) >= now)
    }
    pub fn current_event(&self, now: Time) -> Option<&Event> {
        self.events.iter().find(|e| {
            e.start - Delta::minutes(5) <= now
                && now <= e.end.unwrap_or(e.start + Delta::minutes(30))
        })
    }
    pub fn take_failure(&mut self) -> Option<&'static str> {
        self.failure.take()
    }
    pub fn refresh_now(&mut self) {
        self.last_fetch = None
    }
    pub fn fetch(&mut self, now: Time, google: Option<&GoogleAccount>, url: &str) {
        self.failure = None;
        let (a, b) = (now - Delta::minutes(10), now + Delta::hours(12));
        let result = if let Some(g) = google.filter(|g| g.connected()) {
            google_events(g, a, b)
        } else if !url.is_empty() {
            fetch_ics(url).and_then(|v| upcoming_events(&v, a, b))
        } else {
            self.events.clear();
            self.last_error.clear();
            return;
        };
        match result {
            Ok(events) => {
                self.events = events;
                self.last_error.clear()
            }
            Err(e) => {
                self.failure = Some(if e.is::<std::io::Error>() {
                    "io::Error"
                } else {
                    "calendar error"
                });
                self.last_error = e.to_string();
            }
        }
        self.last_fetch = Some(Instant::now())
    }
    /// Called every 15 seconds by the application calendar thread.
    pub fn tick(
        &mut self,
        now: Time,
        google: Option<&GoogleAccount>,
        url: &str,
        lead_min: f64,
    ) -> Vec<Event> {
        if url.is_empty() && !google.is_some_and(GoogleAccount::connected) {
            self.events.clear();
            return vec![];
        }
        if self.last_fetch.is_none_or(|t| t.elapsed() > FETCH_INTERVAL) {
            self.fetch(now, google, url)
        }
        self.due(now, lead_min)
    }
    pub fn due(&mut self, now: Time, lead_min: f64) -> Vec<Event> {
        let lead = Delta::milliseconds((lead_min * 60000.) as i64);
        self.events
            .iter()
            .filter(|e| {
                e.start - lead <= now
                    && now <= e.start + Delta::minutes(5)
                    && self.prompted.insert(e.uid.clone())
            })
            .cloned()
            .collect()
    }
}

#[test]
fn calendar_fetch_schedule() {
    assert_eq!(CHECK_SECONDS, 15);
    assert_eq!(FETCH_INTERVAL, Duration::from_secs(300));
    let mut watcher = CalendarWatcher::default();
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("sensitive.ics");
    let path = file.to_str().unwrap();
    let now = "2026-03-09T14:30:00Z".parse().unwrap();
    watcher.tick(now, None, path, 1.);
    assert!(!watcher.last_error.is_empty());
    assert_eq!(watcher.take_failure(), Some("io::Error"));
    assert_eq!(watcher.take_failure(), None);
    std::fs::write(&file, include_bytes!("../tests/outlook.ics")).unwrap();
    watcher.last_fetch = Some(Instant::now() - Duration::from_secs(299));
    assert!(watcher.tick(now, None, path, 1.).is_empty());
    watcher.last_fetch = Some(Instant::now() - Duration::from_secs(301));
    assert_eq!(watcher.tick(now, None, path, 1.).len(), 1);
    assert!(watcher.last_error.is_empty());
    watcher.tick(now, None, "", 1.);
    assert!(watcher.events.is_empty());
}
