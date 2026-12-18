"""Reference occurrences from dateutil.rrule (what recurring_ical_events expands with), for calendar.rs's
RRULE engine. Run with the Python app's venv: python gen_rrules.py > rrules.json"""
import json
from datetime import datetime
from dateutil.rrule import rrulestr

RULES = [
    ("20260105T090000", "FREQ=WEEKLY;BYDAY=MO,WE,FR"),
    ("20260105T090000", "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;WKST=SU"),
    ("20260107T090000", "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,SU;WKST=MO"),
    ("20260107T090000", "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,SU;WKST=SU"),
    ("20260131T100000", "FREQ=MONTHLY"),
    ("20260131T100000", "FREQ=MONTHLY;BYMONTHDAY=-1"),
    ("20260110T100000", "FREQ=MONTHLY;BYDAY=2TU;COUNT=8"),
    ("20260110T100000", "FREQ=MONTHLY;BYDAY=-1FR"),
    ("20260110T100000", "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1"),
    ("20260110T100000", "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=1,3"),
    ("20260110T100000", "FREQ=MONTHLY;BYDAY=1MO,FR"),
    ("20260110T100000", "FREQ=MONTHLY;INTERVAL=3;BYMONTHDAY=1,15,-1"),
    ("20260110T100000", "FREQ=MONTHLY;BYMONTHDAY=13;BYDAY=FR"),
    ("20260301T080000", "FREQ=YEARLY"),
    ("20240229T080000", "FREQ=YEARLY;COUNT=4"),
    ("20260301T080000", "FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU"),
    ("20260301T080000", "FREQ=YEARLY;BYMONTH=11;BYDAY=1SU"),
    ("20260301T080000", "FREQ=YEARLY;BYDAY=20MO"),
    ("20260301T080000", "FREQ=YEARLY;BYYEARDAY=1,100,-1"),
    ("20260301T080000", "FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO"),
    ("20260301T080000", "FREQ=YEARLY;BYWEEKNO=1;BYDAY=MO,SU;WKST=SU"),
    ("20260301T080000", "FREQ=YEARLY;BYWEEKNO=-1;BYDAY=TH"),
    ("20260301T080000", "FREQ=YEARLY;BYWEEKNO=53"),
    ("20260301T080000", "FREQ=YEARLY;BYMONTH=1,7;BYDAY=TU;BYSETPOS=2"),
    ("20260301T080000", "FREQ=YEARLY;INTERVAL=2;BYMONTH=2;BYMONTHDAY=29"),
    ("20260101T080000", "FREQ=DAILY;INTERVAL=10;UNTIL=20260601T000000"),
    ("20260101T080000", "FREQ=DAILY;BYMONTH=2;BYDAY=SA"),
    ("20260101T080000", "FREQ=DAILY;BYHOUR=8,17;BYMINUTE=0,30"),
    ("20260101T080000", "FREQ=DAILY;BYHOUR=9,17;BYSETPOS=-1"),
    ("20260101T080000", "FREQ=HOURLY;INTERVAL=7"),
    ("20260101T080000", "FREQ=HOURLY;INTERVAL=4;BYHOUR=0,4,12,13"),
    ("20260101T080000", "FREQ=HOURLY;BYDAY=MO;BYHOUR=9,10"),
    ("20260101T080000", "FREQ=MINUTELY;INTERVAL=90;COUNT=20"),
    ("20260101T080000", "FREQ=MINUTELY;INTERVAL=45;BYHOUR=9,10"),
    ("20260101T080015", "FREQ=SECONDLY;INTERVAL=7200;BYMINUTE=0"),
    ("20260101T080000", "FREQ=WEEKLY;COUNT=0"),
    ("20260105T090000", "FREQ=WEEKLY;BYDAY=+1MO,-1FR"),
    ("20260105T090000", "FREQ=MONTHLY;BYDAY=+5MO"),
    ("20260105T090000", "FREQ=MONTHLY;BYDAY=-5MO;BYMONTH=6,12"),
    ("20260105T090000", "FREQ=YEARLY;BYMONTH=6;BYMONTHDAY=31"),
]

# plus randomised rules (fixed seed)
import random
rng = random.Random(20261217)
DAYS = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
for _ in range(250):
    freq = rng.choice(["YEARLY", "MONTHLY", "MONTHLY", "WEEKLY", "WEEKLY", "DAILY", "HOURLY"])
    parts = ["FREQ=" + freq]
    if rng.random() < 0.4: parts.append("INTERVAL=%d" % rng.randint(1, 4))
    if rng.random() < 0.3: parts.append("WKST=" + rng.choice(DAYS))
    if rng.random() < 0.5:
        ds = rng.sample(DAYS, rng.randint(1, 3))
        if freq in ("YEARLY", "MONTHLY") and rng.random() < 0.5:
            ds = ["%+d%s" % (rng.choice([1, 2, 3, 4, -1, -2]), d) for d in ds]
        parts.append("BYDAY=" + ",".join(ds))
    if rng.random() < 0.3: parts.append("BYMONTHDAY=" + ",".join(str(rng.choice([1, 5, 15, 28, 29, 30, 31, -1, -2, -7])) for _ in range(rng.randint(1, 2))))
    if rng.random() < 0.25: parts.append("BYMONTH=" + ",".join(str(rng.randint(1, 12)) for _ in range(rng.randint(1, 3))))
    if freq == "YEARLY" and rng.random() < 0.15: parts.append("BYWEEKNO=" + str(rng.choice([1, 2, 10, 26, 52, 53, -1])))
    if freq == "YEARLY" and rng.random() < 0.1: parts.append("BYYEARDAY=" + str(rng.choice([1, 60, 200, 365, 366, -1, -100])))
    if freq != "HOURLY" and rng.random() < 0.2: parts.append("BYHOUR=" + ",".join(str(rng.randint(0, 23)) for _ in range(rng.randint(1, 2))))
    if rng.random() < 0.2: parts.append("BYSETPOS=" + str(rng.choice([1, 2, -1, -2])))
    if rng.random() < 0.3: parts.append("COUNT=%d" % rng.randint(1, 30))
    start = "%04d%02d%02dT%02d%02d00" % (rng.choice([2024, 2025, 2026]), rng.randint(1, 12), rng.randint(1, 28), rng.randint(0, 23), rng.choice([0, 15, 30, 45]))
    RULES.append((start, ";".join(parts)))

def occurrences(start, rule, q):
    r = rrulestr(rule, dtstart=datetime.strptime(start, "%Y%m%dT%H%M%S"))
    # the first 40 occurrences up to 2033-01-01 (inclusive)
    q.put([d.strftime("%Y%m%dT%H%M%S") for d in r.between(datetime(1900, 1, 1), datetime(2033, 1, 1), inc=True)[:40]])


if __name__ == "__main__":
    import multiprocessing
    out = []
    for start, rule in RULES:
        try:
            rrulestr(rule, dtstart=datetime.strptime(start, "%Y%m%dT%H%M%S"))
        except ValueError:
            continue  # dateutil rejects it
        q = multiprocessing.Queue()
        p = multiprocessing.Process(target=occurrences, args=(start, rule, q))
        p.start()
        p.join(5)
        if p.is_alive():  # a rule that never matches: dateutil searches up to year 9999
            p.terminate()
            continue
        out.append({"dtstart": start, "rule": rule, "occurrences": q.get()})
    print(json.dumps(out, indent=1))
