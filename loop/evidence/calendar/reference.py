from pathlib import Path
import subprocess, json, time, sys
from datetime import datetime
from icalendar.timezone.windows_to_olson import WINDOWS_TO_OLSON
root=Path(__file__).parent
if '--mapping' in sys.argv:
    # Regenerate the Rust match arms from icalendar 7.3.2, Unicode CLDR
    # common/supplemental/windowsZones.xml c33a1f0a23e3b676b406345fe0b42c130defc51d
    for name, zone in WINDOWS_TO_OLSON.items():
        print(f'        "{name}" => "{zone}",')
    sys.exit()
ns={}
exec(subprocess.check_output(['git','show','f8eef60:yappr/calendar_watch.py']),ns)
def run(data):
    return ns['upcoming_events'](data,datetime.fromisoformat('2026-01-01T00:00:00+00:00'),datetime.fromisoformat('2027-01-01T00:00:00+00:00'))
def feed(events):
    return 'BEGIN:VCALENDAR\nVERSION:2.0\n'+events+'END:VCALENDAR\n'
def ev(uid,start,extra=''):
    return f'BEGIN:VEVENT\nUID:{uid}\nDTSTART{start}\n{extra}END:VEVENT\n'
def save(name,events):
    (root/(name+'.ics')).write_text(feed(events),encoding='utf8')
save('windows',''.join(ev(str(i),f';TZID="{z}":20260701T090000') for i,z in enumerate(WINDOWS_TO_OLSON)))
save('dst',ev('gap',';TZID=Europe/Berlin:20260329T023000','DURATION:PT1H\n')+ev('fold',';TZID=America/New_York:20261101T013000','DURATION:PT1H\n')+ev('daily',';TZID=America/New_York:20260307T023000','RRULE:FREQ=DAILY;COUNT=3\nDURATION:PT30M\n'))
save('dates',ev('dates',';TZID=Asia/Kolkata:20260105T090000','RRULE:FREQ=DAILY;UNTIL=20260107\nEXDATE;VALUE=DATE:20260106\nRDATE;VALUE=DATE:20260109\n')+ev('utc',';TZID=Europe/Berlin:20260105T090000','RRULE:FREQ=DAILY;UNTIL=20260106T080000Z\n')+ev('local',';TZID=Asia/Tokyo:20260105T090000','RRULE:FREQ=DAILY;UNTIL=20260106T090000\n'))
save('period',ev('period',':20260102T010000Z','DURATION:PT10M\nRDATE;VALUE=PERIOD:20260103T010000Z/PT2H,20260104T010000Z/20260104T040000Z\n'))
save('duration',''.join(ev(str(i),':20260201T100000Z','SUMMARY:A folded\n  line\nX-TEST:odd\n'+('DURATION:'+s+'\n' if s else '')) for i,s in enumerate(['-PT20M','+P1W','PT90M','P1DT2H3M4S',''])))
zone="""BEGIN:VTIMEZONE
TZID:Custom/Test
BEGIN:STANDARD
DTSTART:19701025T030000
TZOFFSETFROM:+0345
TZOFFSETTO:+0245
RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:19700329T020000
TZOFFSETFROM:+0245
TZOFFSETTO:+0345
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU
END:DAYLIGHT
END:VTIMEZONE
"""
save('zones',zone+zone.replace('Custom/Test','Europe/Berlin')+zone.replace('Custom/Test','India Standard Time')+''.join(ev(z,';TZID='+z+':20260101T100000','RRULE:FREQ=MONTHLY;INTERVAL=6;COUNT=2\n') for z in ['Custom/Test','Europe/Berlin','India Standard Time']))
save('limits',ev('both',':20260105T090000Z','RRULE:FREQ=DAILY;COUNT=5;UNTIL=20260107T090000Z\n')+ev('short',':20260105T090000Z','RRULE:FREQ=DAILY;COUNT=2;UNTIL=20260108T090000Z\n'))
save('custom',zone+ev('gap',';TZID=Custom/Test:20260329T023000','DURATION:PT1H\n')+ev('fold',';TZID=Custom/Test:20261025T023000','DURATION:PT1H\n'))
out={}
for path in sorted(root.glob('*.ics')):
    out[path.stem]=[[e['uid'],e['title'],e['start'],e['end']] for e in run(path.read_bytes())]
(root/'python.json').write_text(json.dumps(out,default=lambda t:t.strftime('%Y-%m-%dT%H:%M:%SZ'),indent=2)+'\n')
data=feed(''.join(ev(i,':20260601T090000Z','SUMMARY:Test\nDURATION:PT30M\n') for i in range(5000))).replace('\n','\r\n').encode()
for _ in range(3):
    t=time.perf_counter()
    assert len(run(data))==5000
    print(time.perf_counter()-t)
import psutil
print("Python interpreter peak working set in bytes", psutil.Process().memory_info().peak_wset)
