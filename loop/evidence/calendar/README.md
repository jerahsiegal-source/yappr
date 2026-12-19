# Calendar parser evidence for P213

Starting at d8c4eed40156d8a96bc18874b9e0a17fae0407db with a clean checkout.
This covers ICS parsing and expansion, including existing recurrence and Outlook
override tests. Fetch, packaged prompts and live providers were outside this test.

Run from the repository root with the baseline venv (icalendar 7.3.2,
recurring_ical_events and psutil). Use a scratch YAPPR_DATA_DIR and set
CARGO_BUILD_JOBS=4, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0.

~~~powershell
python loop/evidence/calendar/reference.py --mapping
python loop/evidence/calendar/reference.py
$env:SAVE_CALENDAR=1
cargo test -p yappr-core --test calendar_feed
cargo test --release -p yappr-core --test calendar_feed --no-run
python loop/evidence/calendar/measure.py
cargo build --release -p yappr-core
cargo test -p yappr-core
cargo clippy -p yappr-core -- -D warnings
~~~

The mapping command emits the windows_zone arms from the baseline library's
139-entry Unicode CLDR windowsZones.xml table at c33a1f0a23e3b676b406345fe0b42c130defc51d.
The licence is crates/core/LICENSE-unicode-cldr. Known IANA and Windows names win over embedded definitions.
Unknown names without a definition use local time, as in Python.

reference.py executes the unmodified f8eef60 calendar_watch.py from git.
python.json and rust.json contain identical ordered arrays of UID, title, UTC
start and UTC end for 171 occurrences in calendar year 2026 UTC. red.txt shows
the first six fixture groups and malformed-event test against the old code.
Custom gap/overlap and simultaneous COUNT/UNTIL cases were added afterward.
green.txt contains the final core results. The release measurement runs the
ignored large_feed test separately. The unrelated LLM compatibility test stayed ignored.

Python uses the pre-gap offset in named zones and the post-gap offset in
custom zones. Wall-time duration arithmetic can therefore yield an earlier
UTC end than start in a named gap. This preserves Python's result. Negative
durations instead move the start back. A date-only exclusion removes that
local day, a date-only addition uses midnight, and missing DTEND gives zero
duration. Malformed components are intentionally isolated even where Python
would reject the feed. The diagnostic is constant and contains no event data.

## Shared Windows host, 5,000 events

measure.txt records three parses in each process using the same CRLF input
and 2026 window. The median was 632 ms for Python and 20.1 ms for release Rust.
Observed process peak working sets were 67.5 MiB and 10.0 MiB respectively.
Python reports seconds and its own interpreter high-water mark after fixture
generation and parsing. Rust reports milliseconds and the monitor reads its
Windows high-water mark every 5 ms, so a final spike could be missed.
Host CPU before each run was 43.9% and 27.4%. These are parser measurements
on a shared PC, not an isolated whole-app benchmark.

The fixtures sample one July date per Windows name and selected transition
dates. They do not exhaust historical rule changes. Expansion remains bounded
at 65,535 occurrences per event and 10,000 transitions per observance.
