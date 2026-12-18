"""Reference outputs for calendar.rs tests, from the Python app's upcoming_events.

Run with the Python app's venv: PYTHONPATH=<repo> python gen_expected.py > expected.json
Floating times use a fixed local offset (-05:00) so the result doesn't depend on the machine;
the Rust tests inject the same offset. Each case runs in a fresh process (icalendar caches
VTIMEZONEs per process)."""
import inspect, json, subprocess, sys
from pathlib import Path

HERE = Path(__file__).parent
CASES = [
    ("google.ics", "2026-10-30T00:00:00+00:00", "2026-11-20T00:00:00+00:00"),
    ("google.ics", "2026-11-13T15:00:00+00:00", "2026-11-13T16:10:00+00:00"),
    ("google.ics", "2026-10-30T04:00:00+00:00", "2026-10-30T05:00:00+00:00"),
    ("outlook.ics", "2026-01-01T00:00:00+00:00", "2026-07-01T00:00:00+00:00"),
    ("outlook.ics", "2026-10-25T00:00:00+00:00", "2026-11-10T00:00:00+00:00"),
    ("icloud.ics", "2026-10-19T00:00:00+00:00", "2026-11-15T00:00:00+00:00"),
    ("icloud.ics", "2026-04-01T00:00:00+00:00", "2027-11-01T00:00:00+00:00"),
    ("edge.ics", "2026-11-30T00:00:00+00:00", "2026-12-15T00:00:00+00:00"),
    ("edge.ics", "2026-12-01T09:00:00+00:00", "2026-12-01T09:00:00+00:00"),
]

def run_one(name, start, end):
    from datetime import datetime, timedelta, timezone
    import yappr.calendar_watch as cw
    src = inspect.getsource(cw.upcoming_events)
    src = src.replace("dt.astimezone()", "dt.replace(tzinfo=LOCAL)").replace("end.astimezone()", "end.replace(tzinfo=LOCAL)")
    assert src.count("LOCAL") == 2
    ns = {"LOCAL": timezone(timedelta(hours=-5)), "datetime": datetime, "timezone": timezone}
    exec(src, ns)
    evs = ns["upcoming_events"]((HERE / name).read_bytes(), datetime.fromisoformat(start), datetime.fromisoformat(end))
    return [{"uid": e["uid"], "title": e["title"], "start": e["start"].isoformat(),
             "end": e["end"].isoformat() if e["end"] is not None else None} for e in evs]

if __name__ == "__main__":
    if len(sys.argv) == 4:
        print(json.dumps(run_one(*sys.argv[1:])))
    else:
        out = []
        for name, start, end in CASES:
            r = subprocess.run([sys.executable, __file__, name, start, end], capture_output=True, text=True, check=True)
            out.append({"file": name, "start": start, "end": end, "events": json.loads(r.stdout)})
        print(json.dumps(out, indent=1, ensure_ascii=False))
