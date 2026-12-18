use crate::google_auth::GoogleAccount;
use anyhow::{anyhow, ensure, Result};
use chrono::{DateTime, NaiveDateTime, TimeDelta as Delta, TimeZone, Utc};
use ical::parser::ical::component::{IcalCalendar, IcalTimeZone};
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
type Wall = NaiveDateTime;
type InstantWithOffset = DateTime<chrono::FixedOffset>;

fn windows_zone(name: &str) -> &str {
    // Generated by reference.py from icalendar 7.3.2 (Unicode CLDR windowsZones.xml).
    match name {
        "AUS Central Standard Time" => "Australia/Darwin",
        "AUS Eastern Standard Time" => "Australia/Sydney",
        "Afghanistan Standard Time" => "Asia/Kabul",
        "Alaskan Standard Time" => "America/Anchorage",
        "Aleutian Standard Time" => "America/Adak",
        "Altai Standard Time" => "Asia/Barnaul",
        "Arab Standard Time" => "Asia/Riyadh",
        "Arabian Standard Time" => "Asia/Dubai",
        "Arabic Standard Time" => "Asia/Baghdad",
        "Argentina Standard Time" => "America/Buenos_Aires",
        "Astrakhan Standard Time" => "Europe/Astrakhan",
        "Atlantic Standard Time" => "America/Halifax",
        "Aus Central W. Standard Time" => "Australia/Eucla",
        "Azerbaijan Standard Time" => "Asia/Baku",
        "Azores Standard Time" => "Atlantic/Azores",
        "Bahia Standard Time" => "America/Bahia",
        "Bangladesh Standard Time" => "Asia/Dhaka",
        "Belarus Standard Time" => "Europe/Minsk",
        "Bougainville Standard Time" => "Pacific/Bougainville",
        "Canada Central Standard Time" => "America/Regina",
        "Cape Verde Standard Time" => "Atlantic/Cape_Verde",
        "Caucasus Standard Time" => "Asia/Yerevan",
        "Cen. Australia Standard Time" => "Australia/Adelaide",
        "Central America Standard Time" => "America/Guatemala",
        "Central Asia Standard Time" => "Asia/Bishkek",
        "Central Brazilian Standard Time" => "America/Cuiaba",
        "Central Europe Standard Time" => "Europe/Budapest",
        "Central European Standard Time" => "Europe/Warsaw",
        "Central Pacific Standard Time" => "Pacific/Guadalcanal",
        "Central Standard Time" => "America/Chicago",
        "Central Standard Time (Mexico)" => "America/Mexico_City",
        "Chatham Islands Standard Time" => "Pacific/Chatham",
        "China Standard Time" => "Asia/Shanghai",
        "Cuba Standard Time" => "America/Havana",
        "Dateline Standard Time" => "Etc/GMT+12",
        "E. Africa Standard Time" => "Africa/Nairobi",
        "E. Australia Standard Time" => "Australia/Brisbane",
        "E. Europe Standard Time" => "Europe/Chisinau",
        "E. South America Standard Time" => "America/Sao_Paulo",
        "Easter Island Standard Time" => "Pacific/Easter",
        "Eastern Standard Time" => "America/New_York",
        "Eastern Standard Time (Mexico)" => "America/Cancun",
        "Egypt Standard Time" => "Africa/Cairo",
        "Ekaterinburg Standard Time" => "Asia/Yekaterinburg",
        "FLE Standard Time" => "Europe/Kiev",
        "Fiji Standard Time" => "Pacific/Fiji",
        "GMT Standard Time" => "Europe/London",
        "GTB Standard Time" => "Europe/Bucharest",
        "Georgian Standard Time" => "Asia/Tbilisi",
        "Greenland Standard Time" => "America/Godthab",
        "Greenwich Standard Time" => "Atlantic/Reykjavik",
        "Haiti Standard Time" => "America/Port-au-Prince",
        "Hawaiian Standard Time" => "Pacific/Honolulu",
        "India Standard Time" => "Asia/Calcutta",
        "Iran Standard Time" => "Asia/Tehran",
        "Israel Standard Time" => "Asia/Jerusalem",
        "Jordan Standard Time" => "Asia/Amman",
        "Kaliningrad Standard Time" => "Europe/Kaliningrad",
        "Korea Standard Time" => "Asia/Seoul",
        "Libya Standard Time" => "Africa/Tripoli",
        "Line Islands Standard Time" => "Pacific/Kiritimati",
        "Lord Howe Standard Time" => "Australia/Lord_Howe",
        "Magadan Standard Time" => "Asia/Magadan",
        "Magallanes Standard Time" => "America/Punta_Arenas",
        "Marquesas Standard Time" => "Pacific/Marquesas",
        "Mauritius Standard Time" => "Indian/Mauritius",
        "Middle East Standard Time" => "Asia/Beirut",
        "Montevideo Standard Time" => "America/Montevideo",
        "Morocco Standard Time" => "Africa/Casablanca",
        "Mountain Standard Time" => "America/Denver",
        "Mountain Standard Time (Mexico)" => "America/Mazatlan",
        "Myanmar Standard Time" => "Asia/Rangoon",
        "N. Central Asia Standard Time" => "Asia/Novosibirsk",
        "Namibia Standard Time" => "Africa/Windhoek",
        "Nepal Standard Time" => "Asia/Katmandu",
        "New Zealand Standard Time" => "Pacific/Auckland",
        "Newfoundland Standard Time" => "America/St_Johns",
        "Norfolk Standard Time" => "Pacific/Norfolk",
        "North Asia East Standard Time" => "Asia/Irkutsk",
        "North Asia Standard Time" => "Asia/Krasnoyarsk",
        "North Korea Standard Time" => "Asia/Pyongyang",
        "Omsk Standard Time" => "Asia/Omsk",
        "Pacific SA Standard Time" => "America/Santiago",
        "Pacific Standard Time" => "America/Los_Angeles",
        "Pacific Standard Time (Mexico)" => "America/Tijuana",
        "Pakistan Standard Time" => "Asia/Karachi",
        "Paraguay Standard Time" => "America/Asuncion",
        "Qyzylorda Standard Time" => "Asia/Qyzylorda",
        "Romance Standard Time" => "Europe/Paris",
        "Russia Time Zone 10" => "Asia/Srednekolymsk",
        "Russia Time Zone 11" => "Asia/Kamchatka",
        "Russia Time Zone 3" => "Europe/Samara",
        "Russian Standard Time" => "Europe/Moscow",
        "SA Eastern Standard Time" => "America/Cayenne",
        "SA Pacific Standard Time" => "America/Bogota",
        "SA Western Standard Time" => "America/La_Paz",
        "SE Asia Standard Time" => "Asia/Bangkok",
        "Saint Pierre Standard Time" => "America/Miquelon",
        "Sakhalin Standard Time" => "Asia/Sakhalin",
        "Samoa Standard Time" => "Pacific/Apia",
        "Sao Tome Standard Time" => "Africa/Sao_Tome",
        "Saratov Standard Time" => "Europe/Saratov",
        "Singapore Standard Time" => "Asia/Singapore",
        "South Africa Standard Time" => "Africa/Johannesburg",
        "South Sudan Standard Time" => "Africa/Juba",
        "Sri Lanka Standard Time" => "Asia/Colombo",
        "Sudan Standard Time" => "Africa/Khartoum",
        "Syria Standard Time" => "Asia/Damascus",
        "Taipei Standard Time" => "Asia/Taipei",
        "Tasmania Standard Time" => "Australia/Hobart",
        "Tocantins Standard Time" => "America/Araguaina",
        "Tokyo Standard Time" => "Asia/Tokyo",
        "Tomsk Standard Time" => "Asia/Tomsk",
        "Tonga Standard Time" => "Pacific/Tongatapu",
        "Transbaikal Standard Time" => "Asia/Chita",
        "Turkey Standard Time" => "Europe/Istanbul",
        "Turks And Caicos Standard Time" => "America/Grand_Turk",
        "US Eastern Standard Time" => "America/Indianapolis",
        "US Mountain Standard Time" => "America/Phoenix",
        "UTC" => "Etc/UTC",
        "UTC+12" => "Etc/GMT-12",
        "UTC+13" => "Etc/GMT-13",
        "UTC-02" => "Etc/GMT+2",
        "UTC-08" => "Etc/GMT+8",
        "UTC-09" => "Etc/GMT+9",
        "UTC-11" => "Etc/GMT+11",
        "Ulaanbaatar Standard Time" => "Asia/Ulaanbaatar",
        "Venezuela Standard Time" => "America/Caracas",
        "Vladivostok Standard Time" => "Asia/Vladivostok",
        "Volgograd Standard Time" => "Europe/Volgograd",
        "W. Australia Standard Time" => "Australia/Perth",
        "W. Central Africa Standard Time" => "Africa/Lagos",
        "W. Europe Standard Time" => "Europe/Berlin",
        "W. Mongolia Standard Time" => "Asia/Hovd",
        "West Asia Standard Time" => "Asia/Tashkent",
        "West Bank Standard Time" => "Asia/Hebron",
        "West Pacific Standard Time" => "Pacific/Port_Moresby",
        "Yakutsk Standard Time" => "Asia/Yakutsk",
        "Yukon Standard Time" => "America/Whitehorse",
        _ => name,
    }
}

fn wall(s: &str) -> Result<Wall> {
    if s.len() == 8 {
        return Ok(chrono::NaiveDate::parse_from_str(s, "%Y%m%d")?.and_time(chrono::NaiveTime::MIN));
    }
    Ok(Wall::parse_from_str(
        s.trim_end_matches('Z'),
        "%Y%m%dT%H%M%S",
    )?)
}

// Recurrences are in civil time. Give rrule a neutral clock so it cannot skip
// nonexistent wall times or select the second occurrence of a repeated hour.
fn clock(n: Wall) -> DateTime<Tz> {
    Tz::UTC.from_utc_datetime(&n)
}

#[derive(Clone, Copy)]
struct Transition {
    at: Wall,
    from: chrono::FixedOffset,
    to: chrono::FixedOffset,
}
type Zones = std::collections::HashMap<String, Vec<Transition>>;
#[derive(Clone, Copy)]
enum Zone<'a> {
    Named(Tz),
    Custom(&'a [Transition]),
}
/// Feeds may quote a zone name or start it with a slash, in one place and not the other.
fn zone_name(name: &str) -> &str {
    name.trim_matches('"').trim_start_matches('/')
}
impl<'a> Zone<'a> {
    fn for_property(p: &Property, zones: &'a Zones, default: Self) -> Self {
        let Some(name) = p
            .params
            .iter()
            .flatten()
            .find(|(k, _)| k.eq_ignore_ascii_case("TZID"))
            .and_then(|(_, v)| v.first())
        else {
            return default;
        };
        let name = zone_name(name);
        if let Ok(tz) = windows_zone(name).parse::<chrono_tz::Tz>() {
            return Self::Named(tz.into());
        }
        zones
            .get(name)
            .map_or(Self::Named(Tz::LOCAL), |v| Self::Custom(v))
    }
    fn at(self, n: Wall) -> Result<InstantWithOffset> {
        use chrono::Offset;
        let offset = match self {
            Self::Named(tz) => {
                // Python zoneinfo uses fold=0, including the pre-gap offset.
                (0..=48)
                    .find_map(|h| {
                        tz.from_local_datetime(&n.checked_sub_signed(Delta::hours(h))?)
                            .earliest()
                    })
                    .ok_or_else(|| anyhow!("Invalid local time"))?
                    .offset()
                    .fix()
            }
            Self::Custom(list) => {
                let i = list.partition_point(|t| t.at <= n);
                if i == 0 {
                    list[0].from
                } else {
                    list[i - 1].to
                }
            }
        };
        offset
            .from_local_datetime(&n)
            .single()
            .ok_or_else(|| anyhow!("Invalid calendar time"))
    }
    fn local(self, time: Time) -> Wall {
        match self {
            Self::Named(tz) => time.with_timezone(&tz).naive_local(),
            Self::Custom(list) => {
                let i = list.partition_point(|t| t.at - t.from <= time.naive_utc());
                time.with_timezone(&if i == 0 { list[0].from } else { list[i - 1].to })
                    .naive_local()
            }
        }
    }
}

fn rule(s: &str, first: Wall, zone: Zone) -> Result<RRule> {
    let mut parts = Vec::new();
    for part in s.to_ascii_uppercase().split(';') {
        if let Some(v) = part.strip_prefix("UNTIL=") {
            let mut until = wall(v)?;
            if v.ends_with('Z') {
                until = zone.local(until.and_utc());
            }
            parts.push(format!("UNTIL={}Z", until.format("%Y%m%dT%H%M%S")));
        } else {
            parts.push(part.to_owned())
        }
    }
    Ok(parts
        .join(";")
        .parse::<RRule<Unvalidated>>()?
        .validate(clock(first))?)
}

fn transitions(tz: &IcalTimeZone, end: Time) -> Result<Vec<Transition>> {
    let mut list = vec![];
    for part in &tz.transitions {
        let p = &part.properties;
        let required = |key| val(p, key).ok_or_else(|| anyhow!("Missing transition field"));
        let offset = |key| -> Result<chrono::FixedOffset> {
            let s = required(key)?;
            ensure!(
                s.is_ascii() && matches!(s.len(), 5 | 7) && s.starts_with(['+', '-']),
                "Invalid offset"
            );
            let h: i32 = s[1..3].parse()?;
            let m: i32 = s[3..5].parse()?;
            let sec: i32 = if s.len() == 7 { s[5..].parse()? } else { 0 };
            ensure!(h < 24 && m < 60 && sec < 60, "Invalid offset");
            chrono::FixedOffset::east_opt(
                (h * 3600 + m * 60 + sec) * if s.starts_with('-') { -1 } else { 1 },
            )
            .ok_or_else(|| anyhow!("Invalid offset"))
        };
        let from = offset("TZOFFSETFROM")?;
        let to = offset("TZOFFSETTO")?;
        let first = wall(required("DTSTART")?)?;
        let mut set = RRuleSet::new(clock(first)).rdate(clock(first));
        for x in p {
            let Some(s) = x.value.as_deref() else {
                continue;
            };
            match x.name.as_str() {
                "RRULE" => set = set.rrule(rule(s, first, Zone::Named(Tz::UTC))?),
                "RDATE" => {
                    for d in s.split(',') {
                        set = set.rdate(clock(wall(d)?))
                    }
                }
                _ => {}
            }
        }
        let dates = set
            .before(clock(end.naive_utc() + Delta::days(370)))
            .all(10000);
        ensure!(!dates.limited, "Too many transitions");
        for d in dates.dates {
            // Python's VTIMEZONE provider switches at the stated wall
            // time even inside a gap, unlike zoneinfo for a named zone.
            let at = d.naive_utc();
            list.push(Transition { at, from, to });
        }
    }
    list.sort_by_key(|t| t.at);
    ensure!(!list.is_empty(), "No transitions");
    Ok(list)
}
fn duration(s: &str) -> Option<Delta> {
    let sign = if s.starts_with('-') { -1 } else { 1 };
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let c = re!(r"^P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$").captures(s)?;
    let mut n = 0i64;
    for (i, f) in [604800, 86400, 3600, 60, 1].into_iter().enumerate() {
        if let Some(m) = c.get(i + 1) {
            n = n.checked_add(m.as_str().parse::<i64>().ok()?.checked_mul(f)?)?
        }
    }
    Delta::try_seconds(n * sign)
}
fn ignored(p: &[Property]) -> bool {
    val(p, "TRANSP").is_some_and(|s| s.eq_ignore_ascii_case("TRANSPARENT"))
        || val(p, "STATUS").is_some_and(|s| s.eq_ignore_ascii_case("CANCELLED"))
}
fn in_zone(p: &Property, s: &str, zones: &Zones, zone: Zone) -> Result<Wall> {
    let n = wall(s)?;
    if s.ends_with('Z') {
        return Ok(zone.local(n.and_utc()));
    }
    if s.len() == 8
        || !p
            .params
            .iter()
            .flatten()
            .any(|(k, _)| k.eq_ignore_ascii_case("TZID"))
    {
        return Ok(n);
    }
    let src = Zone::for_property(p, zones, zone);
    Ok(zone.local(src.at(n)?.to_utc()))
}

struct Change<'a> {
    id: Time,
    future: bool,
    shift: Delta,
    span: Delta,
    props: &'a [Property],
}
type Changes<'a> = std::collections::HashMap<&'a str, Vec<Change<'a>>>;

fn value(p: &Property) -> Result<&str> {
    p.value
        .as_deref()
        .ok_or_else(|| anyhow!("Missing calendar value"))
}

fn expand<'a>(
    p: &'a [Property],
    zones: &Zones,
    changes: &mut Changes<'a>,
    start: Time,
    end: Time,
    out: &mut Vec<Event>,
) -> Result<()> {
    let uid = val(p, "UID").unwrap_or("");
    let id = prop(p, "RECURRENCE-ID");
    let Some(origin) = prop(p, "DTSTART").or(id.filter(|_| ignored(p))) else {
        anyhow::bail!("Missing start")
    };
    let raw = value(origin)?;
    if raw.len() == 8 {
        wall(raw)?;
        return Ok(());
    }
    let first = wall(raw)?;
    let zone = if raw.ends_with('Z') {
        Zone::Named(Tz::UTC)
    } else {
        Zone::for_property(origin, zones, Zone::Named(Tz::LOCAL))
    };
    let length = if let Some(x) = prop(p, "DTEND") {
        in_zone(x, value(x)?, zones, zone)? - first
    } else if let Some(s) = val(p, "DURATION") {
        duration(s).ok_or_else(|| anyhow!("Invalid duration"))?
    } else {
        Delta::zero()
    };
    let mut change = None;
    if let Some(x) = id {
        let n = in_zone(x, value(x)?, zones, zone)?;
        let future = x.params.iter().flatten().any(|(k, v)| {
            k.eq_ignore_ascii_case("RANGE")
                && v.iter().any(|s| s.eq_ignore_ascii_case("THISANDFUTURE"))
        });
        change = Some(Change {
            id: zone.at(n)?.to_utc(),
            future,
            shift: first - n,
            span: length,
            props: p,
        });
    }
    if !ignored(p) {
        let series = changes
            .get(uid)
            .filter(|_| id.is_none())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut lookback = length.max(Delta::zero());
        let mut advance = length.min(Delta::zero());
        for c in series.iter().filter(|c| c.future) {
            lookback = lookback.max(c.shift + c.span.max(Delta::zero()));
            advance = advance.min(c.shift + c.span.min(Delta::zero()));
        }
        let mut periods = std::collections::HashMap::new();
        let mut excluded = HashSet::new();
        let mut set = RRuleSet::new(clock(first)).rdate(clock(first));
        for x in p {
            match x.name.as_str() {
                "RRULE" => set = set.rrule(rule(value(x)?, first, zone)?),
                "RDATE" | "EXDATE" => {
                    for v in value(x)?.split(',') {
                        let (s, period) =
                            v.split_once('/').map_or((v, None), |(s, t)| (s, Some(t)));
                        let n = in_zone(x, s, zones, zone)?;
                        if x.name == "EXDATE" {
                            if s.len() == 8 {
                                excluded.insert(n.date());
                            } else {
                                set = set.exdate(clock(n))
                            }
                        } else {
                            if let Some(t) = period {
                                let span = match duration(t) {
                                    Some(d) => d,
                                    None => in_zone(x, t, zones, zone)? - n,
                                };
                                periods.insert(n, span);
                                lookback = lookback.max(span);
                                advance = advance.min(span);
                            }
                            set = set.rdate(clock(n));
                        }
                    }
                }
                _ => {}
            }
        }
        // Pad for offsets on both sides of a transition, then filter exact instants.
        let lower = start
            .checked_sub_signed(lookback)
            .ok_or_else(|| anyhow!("Invalid duration"))?;
        let upper = end
            .checked_sub_signed(advance)
            .ok_or_else(|| anyhow!("Invalid duration"))?;
        let pad = if matches!(zone, Zone::Named(tz) if tz == Tz::UTC) {
            Delta::zero()
        } else {
            Delta::days(1)
        };
        let dates = set
            .after(clock(lower.naive_utc() - pad))
            .before(clock(upper.naive_utc() + pad))
            .all(u16::MAX);
        ensure!(!dates.limited, "Too many calendar recurrences");
        let mut seen = HashSet::new();
        for d in dates.dates {
            let n = d.naive_utc();
            if excluded.contains(&n.date()) || !seen.insert(n) {
                continue;
            }
            let instant = zone.at(n)?.to_utc();
            if series.iter().any(|c| c.id == instant) {
                continue;
            }
            let (n, span, p) = match series
                .iter()
                .filter(|c| c.future && c.id < instant)
                .max_by_key(|c| c.id)
            {
                Some(c) if ignored(c.props) => continue,
                Some(c) => (n + c.shift, c.span, c.props),
                None => (n, *periods.get(&n).unwrap_or(&length), p),
            };
            let other = n
                .checked_add_signed(span)
                .ok_or_else(|| anyhow!("Invalid duration"))?;
            let d = zone.at(n.min(other))?;
            let at = d.to_utc();
            let until = zone.at(n.max(other))?.to_utc();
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
    if let Some(c) = change {
        changes.entry(uid).or_default().push(c);
    }
    Ok(())
}

fn parse_calendar(data: &[u8]) -> Result<IcalCalendar> {
    Ok(ical::IcalParser::new(data)
        .next()
        .ok_or_else(|| anyhow!("Invalid calendar"))??)
}

// The ical reader stops on a malformed property. Retry separate components
// only on failure, keeping the normal path a single pass over the feed.
fn recover(data: &[u8], skipped_count: &mut usize) -> Result<IcalCalendar> {
    let mut cal = IcalCalendar::new();
    let mut block = Vec::new();
    let mut inside = false;
    let mut closed = false;

    for line in data.split_inclusive(|b| *b == b'\n') {
        let key = line.trim_ascii_end();
        if key == b"BEGIN:VCALENDAR" {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if key == b"END:VCALENDAR" {
            closed = true;
            break;
        }
        if key == b"BEGIN:VEVENT" || key == b"BEGIN:VTIMEZONE" {
            if !block.is_empty() {
                *skipped_count += 1;
            }
            block.clear();
            block.extend_from_slice(b"BEGIN:VCALENDAR\r\n");
        }
        if block.is_empty() {
            continue;
        }
        block.extend_from_slice(line);
        if key == b"END:VEVENT" || key == b"END:VTIMEZONE" {
            block.extend_from_slice(b"END:VCALENDAR\r\n");
            match parse_calendar(&block) {
                Ok(mut part) => {
                    cal.events.append(&mut part.events);
                    cal.timezones.append(&mut part.timezones);
                }
                Err(_) => {
                    *skipped_count += 1;
                }
            }
            block.clear();
        }
    }
    if !block.is_empty() {
        *skipped_count += 1;
    }
    ensure!(
        closed && !cal.events.is_empty() && *skipped_count > 0,
        "Invalid calendar"
    );
    Ok(cal)
}
pub fn upcoming_events(ics: &[u8], start: Time, end: Time) -> Result<Vec<Event>> {
    counted_events(ics, start, end, &mut 0)
}
fn counted_events(ics: &[u8], start: Time, end: Time, skipped: &mut usize) -> Result<Vec<Event>> {
    let cal = parse_calendar(ics).or_else(|_| recover(ics, skipped))?;
    let mut zones = Zones::new();
    for tz in &cal.timezones {
        if let Some(name) = val(&tz.properties, "TZID").map(zone_name) {
            if windows_zone(name).parse::<chrono_tz::Tz>().is_err() {
                if let Ok(Ok(list)) = std::panic::catch_unwind(|| transitions(tz, end)) {
                    zones.insert(name.to_owned(), list);
                }
            }
        }
    }
    let mut changes = Changes::new();
    let mut out = vec![];
    let mut failures = 0;
    // Validate overrides before they can suppress a master occurrence.
    for overrides in [true, false] {
        for ev in &cal.events {
            let p = &ev.properties;
            if prop(p, "RECURRENCE-ID").is_some() != overrides {
                continue;
            }
            let before = out.len();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                expand(p, &zones, &mut changes, start, end, &mut out)
            }));
            if !matches!(result, Ok(Ok(()))) {
                out.truncate(before);
                *skipped += 1;
                failures += 1;
            }
        }
    }
    ensure!(
        failures == 0 || failures < cal.events.len(),
        "Invalid calendar"
    );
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
    skipped: usize,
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
    pub fn take_skipped(&mut self) -> usize {
        std::mem::take(&mut self.skipped)
    }
    pub fn take_failure(&mut self) -> Option<&'static str> {
        self.failure.take()
    }
    pub fn refresh_now(&mut self) {
        self.last_fetch = None
    }
    pub fn fetch(&mut self, now: Time, google: Option<&GoogleAccount>, url: &str) {
        self.failure = None;
        self.skipped = 0;
        let (a, b) = (now - Delta::minutes(10), now + Delta::hours(12));
        let result = if let Some(g) = google.filter(|g| g.connected()) {
            google_events(g, a, b)
        } else if !url.is_empty() {
            fetch_ics(url).and_then(|v| counted_events(&v, a, b, &mut self.skipped))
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
