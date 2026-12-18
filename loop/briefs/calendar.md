# calendar: no event may be lost or shown at the wrong time

Read loop/briefs/common.md first, then F4 in loop/evidence/review/round1-opus.md. You own `crates/core/src/calendar_watch.rs`, its tests and any dependency it needs. Another builder is changing the rest of the app: touch nothing else except Cargo.toml/Cargo.lock/THIRD-PARTY notices if a dependency changes.

Why: the Python app (`yappr/calendar_watch.py` at f8eef60, using `icalendar` and `recurring_ical_events`) reads feeds from Outlook, Exchange, Google and Apple anywhere in the world. The Rust parser knows five Windows time zone names, ignores VTIMEZONE, and one event it cannot read makes the whole feed fail, so a user in Berlin gets no meeting prompts at all.

Wanted
- Every Windows time zone name Python understands maps to the same zone (the full CLDR table; generate it from a named source and say which).
- VTIMEZONE blocks are used when the TZID is not a known name, with standard and daylight rules. Match what Python does for precedence when both are possible.
- Date-only EXDATE/RDATE, DST gap and overlap times, RDATE periods, COUNT/UNTIL in either form, negative or unusual DURATION, missing DTEND, unknown properties and folded lines give Python's answer.
- One unreadable event is skipped and logged without its title, link or address; the rest of the feed still works. A feed that cannot be read at all still reports the existing error.
- No slowdown or memory growth for a large feed: compare a feed with about 5,000 events against Python (time and peak memory) and report both.

Proof: write a set of small synthetic .ics fixtures (example.com addresses only) covering the list above across several zones. Run the same files and time windows through the Python baseline and the Rust code, save both outputs, and make the Rust tests assert Python's results. Show the tests failing on the old code. Where you believe Python is wrong, keep Python's result unless a user would miss or mistime a meeting; then say so.

Finish with the core crate's tests and clippy, and a short README with both outputs in loop/evidence/calendar/. Do not edit parity-inventory.md; list the rows your evidence supports.

Running on this PC: shared; every process start leaks memory until the next restart, so run many cases in one process. CARGO_BUILD_JOBS=4, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0. Nothing here needs the desktop or the app. No Windows user name or real addresses in evidence. Run `python tools/scan_history.py --staged` before each commit and never without --staged.

Report: branch, commit, differences found from Python, red/green output, anything uncertain.
