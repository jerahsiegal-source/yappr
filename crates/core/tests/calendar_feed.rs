use serde_json::{json, Value};
use std::path::Path;
use yappr_core::calendar_watch::upcoming_events;

fn parse(data: &[u8]) -> anyhow::Result<Vec<yappr_core::calendar_watch::Event>> {
    upcoming_events(
        data,
        "2026-01-01T00:00:00Z".parse()?,
        "2027-01-01T00:00:00Z".parse()?,
    )
}

#[test]
fn python_calendar() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../loop/evidence/calendar");
    let expected: Value =
        serde_json::from_slice(&std::fs::read(dir.join("python.json")).unwrap()).unwrap();
    let mut actual = json!({});
    for key in expected.as_object().unwrap().keys() {
        let result = parse(&std::fs::read(dir.join(format!("{key}.ics"))).unwrap());
        actual[key] = match result {
            Ok(events) => Value::Array(
                events
                    .into_iter()
                    .map(|e| json!([e.uid, e.title, e.start, e.end]))
                    .collect(),
            ),
            Err(_) => json!("error"),
        };
        if actual[key] != expected[key] {
            eprintln!("mismatch {key}");
        }
    }
    if std::env::var_os("SAVE_CALENDAR").is_some() {
        std::fs::write(
            dir.join("rust.json"),
            serde_json::to_string_pretty(&actual).unwrap() + "\n",
        )
        .unwrap();
    }
    for key in expected.as_object().unwrap().keys() {
        assert_eq!(actual[key], expected[key], "{key}");
    }
}
#[test]
fn broken_event_is_local() {
    for bad in [
        "DTSTART:20260201T010000Z\nRRULE:FREQ=BAD",
        "DTSTART:20261305T090000Z",
        "BROKEN",
        "RECURRENCE-ID:20260230T000000Z",
    ] {
        let data = format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\nDTSTART:20260101T010000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:b\n{bad}\nSUMMARY:Private\nEND:VEVENT\nBEGIN:VEVENT\nUID:c\nDTSTART:20260201T010000Z\nEND:VEVENT\nEND:VCALENDAR");
        let events = parse(data.as_bytes()).unwrap();
        assert_eq!(events.len(), 2);
        assert!(events[0].uid.starts_with('a') && events[1].uid.starts_with('c'));
    }
    assert!(parse(b"bad feed").is_err());
}
#[test]
fn narrow_window_inside_period() {
    let data = include_bytes!("../../../loop/evidence/calendar/period.ics");
    let events = upcoming_events(
        data,
        "2026-01-04T03:50:00Z".parse().unwrap(),
        "2026-01-04T03:55:00Z".parse().unwrap(),
    )
    .unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].end.unwrap().to_rfc3339(),
        "2026-01-04T04:00:00+00:00"
    );
}

#[test]
fn own_zone_with_leading_slash() {
    // No daylight saving and an offset no PC uses, so the local zone cannot pass by chance.
    let data = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:/vendor.example/Custom\r\nBEGIN:STANDARD\r\nDTSTART:19700101T000000\r\nTZOFFSETFROM:+0117\r\nTZOFFSETTO:+0117\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART;TZID=/vendor.example/Custom:20260105T150000\r\nDURATION:PT30M\r\nSUMMARY:Call\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let events = upcoming_events(
        data.as_bytes(),
        "2026-01-05T00:00:00Z".parse().unwrap(),
        "2026-01-06T00:00:00Z".parse().unwrap(),
    )
    .unwrap();
    assert_eq!(events[0].start.to_rfc3339(), "2026-01-05T13:43:00+00:00");
}

#[test]
#[ignore = "release measurement"]
fn large_feed() {
    let mut data = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n");
    for i in 0..5000 {
        data.push_str(&format!("BEGIN:VEVENT\r\nUID:{i}\r\nDTSTART:20260601T090000Z\r\nSUMMARY:Test\r\nDURATION:PT30M\r\nEND:VEVENT\r\n"));
    }
    data.push_str("END:VCALENDAR\r\n");
    for _ in 0..3 {
        let now = std::time::Instant::now();
        assert_eq!(parse(data.as_bytes()).unwrap().len(), 5000);
        println!("{:?}", now.elapsed());
    }
}
