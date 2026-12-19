# app5: settle every pending parity row

Read loop/briefs/common.md first (rules), then loop/evidence/app4/README.md and open.txt.

Why: the owner accepts this app only with every current feature shown working and zero missing rows.
158 of 466 inventory rows still say `pending`. Most probably work; nobody has shown it. Expect to find a few real bugs. Finding and fixing those matters more than the count.

## Which evidence settles a row
The inventory's "check" column was written before any Rust existed. It decides, not convenience.
- **Planned as U (75 rows):** a focused test of the code that ships. Name the exact test in the row. Read the Python
  source and the test side by side and confirm the test asserts the whole row (numbers, text, order), not a neighbour of it.
  Missing part: add the assertion or test. Show that each new test fails when its behaviour is broken.
  P007 P020 P029 P030 P035 P037 P038 P039 P040 P044 P048 P049 P050 P051 P052 P056 P057 P060 P061 P062 P063 P066 P068 P079 P081 P093 P094 P107 P108 P110 P113 P124 P125 P133 P135 P141 P146 P147 P148 P151 P152 P153 P156 P169 P172 P181 P182 P203 P211 P214 P218 P220 P222 P226 P236 P242 P282 P290 P353 P384 P394 P399 P404 P405 P418 P423 P424 P429 P433 P439 P449 P456 P459 P461 P466
- **Planned with J or F (83 rows):** observe the installed package (tools/app3_install.ps1, then extend tools/app4_probe.py). Keep the resulting text, file, setting or screenshot.
  P006 P008 P011 P018 P019 P022 P023 P028 P036 P064 P067 P070 P072 P075 P078 P082 P083 P130 P134 P138 P139 P140 P150 P154 P179 P185 P186 P187 P195 P199 P200 P204 P241 P244 P264 P278 P281 P289 P311 P320 P329 P340 P341 P342 P344 P345 P349 P351 P352 P354 P357 P364 P373 P374 P377 P381 P382 P395 P396 P409 P411 P412 P413 P415 P416 P417 P419 P420 P422 P426 P431 P432 P434 P444 P445 P447 P448 P450 P453 P454 P455 P462 P464
- Use real observation where a machine can give it: crop screenshots of the bar for its states, read toast text from the running bar, list
  open capture streams for the microphone rows, netstat-style per-process connections for the network rows, Explorer/file picker windows
  opened and then closed by you. For default intervals (2 min, 4 h, 6 h, 10 min) a test that asserts the shipped default value plus the accelerated installed run is enough: say so in the row.
- Physically impossible here (real headset change, signed-in Google account, pristine Windows, remote CI): keep `pending` or `blocked`,
  add the best evidence available and state exactly what a person must do. Never upgrade these.
- Rows about Python internals that no longer exist: state the user-facing promise behind the row, prove that in Rust, and mark
  `pass (by design)` with the reason. If there is no user-facing promise, propose `n/a` with the reason; the orchestrator decides.
- If behaviour differs from Python, fix the Rust. Do not reword the row.
- The benchmark-only rows P352 P453 P454 P455 get `pending: benchmark` and are left to the orchestrator.

## Also
- CI (.github/workflows/tests.yml): run the kept bridge tests (tests/test_updater.py) too. They protect upgrades from the Python app. Run them locally and report.
- Outlook-style calendar with its own VTIMEZONE block (and a RANGE=THISANDFUTURE override): compare with Python's result for the same file. Fix if an event would show at the wrong time.

## Running on this PC
- Shared machine, about 1-3 GB RAM and 14 GB disk free. CARGO_BUILD_JOBS=4, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0. One build or journey at a time. Stop and report if disk drops under 2 GB.
- YAPPR_TEST_CHORD=alt+win (this overrides the chord in common.md), scratch YAPPR_DATA_DIR, YAPPR_INSTALL_DIR, YAPPR_START_MENU and YAPPR_RUN_FILE. A journey must never touch the owner's clipboard longer than needed; restore it.
- Supervise every app run with the Job Object in app4_probe.py. Finish with a process listing that proves nothing of yours remains. Only close processes you can show are yours.
- Evidence must not contain the Windows user name, real addresses (use example.com) or files named history.jsonl, usage.jsonl, settings.json, dictionary.json, transcript.md or summary.md (prefix `fixture-`). Screenshots show only Yappr and your own test windows. Run `python tools/scan_history.py --staged` before every commit. Never run it without --staged: that reads every branch in the shared repository, which the experiment forbids.

## Done when
Tests, clippy, package and install pass. Every listed row is updated in parity-inventory.md with its evidence type and a pointer. Evidence and a short README are in loop/evidence/app5/.
Report: branch, commit, counts, each bug found and fixed, every row not passing with the reason, and anything uncertain. Commit as you go so a stopped run loses nothing.
