use chrono::{DateTime, TimeDelta as D, Utc};
use serde_json::json;
use yappr_core::calendar_watch::*;
#[test]
fn google_filter_and_metadata() {
    let base = json!({"id":"ok","summary":"Client call","start":{"dateTime":"2026-11-24T15:00:00Z"},"end":{"dateTime":"2026-11-24T15:30:00Z"},"hangoutLink":"https://meet.google.com/abc-defg-hij","htmlLink":"https://www.google.com/calendar/event?eid=x","attendees":[{"email":"me@example.com","self":true,"responseStatus":"accepted"},{"email":"sam@example.com","displayName":"Siobhan Byrne"},{"email":"room1@example.com","resource":true}]});
    let mut items = vec![base.clone()];
    for (k, v) in [
        ("start", json!({"date":"2026-11-24"})),
        (
            "attendees",
            json!([{"self":true,"responseStatus":"declined"}]),
        ),
        ("status", json!("cancelled")),
        ("transparency", json!("transparent")),
        ("eventType", json!("outOfOffice")),
        ("eventType", json!("birthday")),
        ("eventType", json!("focusTime")),
        ("eventType", json!("workingLocation")),
    ] {
        let mut e = base.clone();
        e[k] = v;
        items.push(e)
    }
    let mut events = parse_google_events(&items).unwrap();
    assert_eq!(events.len(), 1);
    let e = &mut events[0];
    assert!(e.uid.starts_with("g:ok"));
    assert_eq!(e.title, "Client call");
    assert_eq!(
        e.start,
        "2026-11-24T15:00:00Z".parse::<DateTime<Utc>>().unwrap()
    );
    assert_eq!(e.end.unwrap() - e.start, D::minutes(30));
    assert_eq!(e.meet_link, "https://meet.google.com/abc-defg-hij");
    assert_eq!(
        e.attendees
            .iter()
            .map(|a| a.email.as_str())
            .collect::<Vec<_>>(),
        ["me@example.com", "sam@example.com"]
    );
    e.attendees.push(Attendee {
        email: "noname@example.com".into(),
        ..Default::default()
    });
    let info = e.event_info();
    assert_eq!(info["attendees"].as_array().unwrap().len(), 2);
    assert_eq!(info["attendees"][0]["email"], "sam@example.com");
    assert_eq!(attendee_names(&info), ["Siobhan Byrne"]);
    let block = event_block(&info);
    assert!(
        block.contains("**With:** Siobhan Byrne, noname@example.com")
            && block.contains("**Call:** https://meet.google.com/abc")
            && block.contains("https://www.google.com/calendar/event?eid=x")
    );
    assert_eq!(event_block(&json!({})), "");
    let mut e = base;
    e["hangoutLink"] = json!(null);
    e["conferenceData"] = json!({"entryPoints":[{"entryPointType":"phone","uri":"tel:+1"},{"entryPointType":"video","uri":"https://meet.google.com/x"}]});
    assert_eq!(
        parse_google_events(&[e]).unwrap()[0].meet_link,
        "https://meet.google.com/x"
    );
    assert!(allowed_link("https://meet.google.com/abc"));
    for u in [
        "https://evil.example.com/",
        "http://meet.google.com/abc",
        "file:///C:/Windows/system32/calc.exe",
    ] {
        assert!(!allowed_link(u))
    }
}
#[test]
fn timing() {
    let start = Utc::now();
    let mut w = CalendarWatcher::default();
    w.events.push(Event {
        start,
        title: "Standup".into(),
        end: Some(start + D::minutes(15)),
        ..Default::default()
    });
    for m in [10, -4] {
        assert_eq!(
            w.current_event(start + D::minutes(m)).unwrap().title,
            "Standup"
        )
    }
    assert!(w.current_event(start + D::minutes(20)).is_none());
    assert!(w.next_event(start + D::minutes(5)).is_some());
    assert!(w.next_event(start + D::minutes(6)).is_none());
    assert!(w.due(start - D::minutes(2), 1.).is_empty());
    assert_eq!(w.due(start - D::minutes(1), 1.).len(), 1);
    assert!(w.due(start, 1.).is_empty())
}
#[test]
fn recurrence() {
    let s = "BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:weekly
SUMMARY:Standup
DTSTART;TZID=America/New_York:20260301T090000
DTEND;TZID=America/New_York:20260301T093000
RRULE:FREQ=WEEKLY;COUNT=5
EXDATE;TZID=America/New_York:20260315T090000
END:VEVENT
BEGIN:VEVENT
UID:weekly
RECURRENCE-ID;TZID=America/New_York:20260322T090000
DTSTART;TZID=America/New_York:20260322T120000
DURATION:PT30M
SUMMARY:Changed
END:VEVENT
BEGIN:VEVENT
UID:weekly
RECURRENCE-ID;TZID=America/New_York:20260329T090000
STATUS:CANCELLED
END:VEVENT
BEGIN:VEVENT
UID:day
DTSTART;VALUE=DATE:20260304
END:VEVENT
BEGIN:VEVENT
UID:free
DTSTART:20260304T120000Z
TRANSP:TRANSPARENT
END:VEVENT
END:VCALENDAR";
    let events = upcoming_events(
        s.as_bytes(),
        "2026-03-01T00:00:00Z".parse().unwrap(),
        "2026-04-01T00:00:00Z".parse().unwrap(),
    )
    .unwrap();
    assert_eq!(
        events
            .iter()
            .map(|e| e.start.format("%d %H:%M").to_string())
            .collect::<Vec<_>>(),
        ["01 14:00", "08 13:00", "22 16:00"]
    );
    assert_eq!(events[2].title, "Changed");
    assert!(events
        .iter()
        .all(|e| e.end.unwrap() - e.start == D::minutes(30)))
}

#[test]
fn outlook_future_override() {
    let events = |from: &str, to: &str| {
        upcoming_events(
            include_bytes!("outlook.ics"),
            from.parse().unwrap(),
            to.parse().unwrap(),
        )
        .unwrap()
    };
    let all = events("2026-02-20T00:00:00Z", "2026-03-20T00:00:00Z");
    assert_eq!(all.len(), 4);
    for (event, (title, start, minutes)) in all.iter().zip([
        ("Original", "2026-02-23T14:00:00Z", 30),
        ("Moved", "2026-03-02T15:30:00Z", 45),
        ("Moved", "2026-03-09T14:30:00Z", 45),
        ("Moved", "2026-03-16T14:30:00Z", 45),
    ]) {
        assert_eq!(event.title, title);
        assert_eq!(event.start, start.parse::<DateTime<Utc>>().unwrap());
        assert_eq!(event.end, Some(event.start + D::minutes(minutes)));
    }
    let narrow = events("2026-03-09T15:10:00Z", "2026-03-09T15:20:00Z");
    assert_eq!(narrow.len(), 1);
    assert_eq!(narrow[0].uid, "weekly@example.com2026-03-09T10:30:00-04:00");
}

#[test]
fn fixes2_skipped() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("test.ics");
    std::fs::write(&p,"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:broken\r\nDTSTART:wrong\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:ok\r\nDTSTART;TZID=W. Europe Standard Time:20261218T120000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
    let mut w = CalendarWatcher::default();
    let start = "2026-12-18T11:00:00Z".parse::<DateTime<Utc>>().unwrap();
    w.fetch(start, None, p.to_str().unwrap());
    assert_eq!(w.events.len(), 1);
    w.events[0].end = None;
    assert!(w.current_event(start + D::minutes(29)).is_some());
    assert!(w.current_event(start + D::minutes(31)).is_none());
    assert_eq!(w.take_skipped(), 1);
    assert_eq!(w.take_skipped(), 0);
}
