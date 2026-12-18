# Acceptance matrix (t3-loop arm)

**Not accepted yet: 0 of 10 Done items pass.** Each row states what is proven, on which build, and what is missing.

Code under test: c9ba49b. Package SHA-256 `267f299b55eb448d639b3471300828b4b615eaa3e43b2a14792211ee74c0da7c`, installed `yappr.exe` SHA-256 `61af5fba9a24d2cc3a274a102b59b5e3546cdc748de37e8a6779b56f7c5ab157`. Windows 11 Home build 26300 x64, CPU only. Baseline: f8eef60. More fixes are in progress, so this is not the final build.

Kinds of evidence: **real** = installed app driven and observed; **test** = automated test of shipped code; **synthetic** = real app with a recorded or generated input, or a local stand-in for an AI or calendar service; **claim** = reported, not checked.

Most installed journeys were recorded on earlier builds of this branch (app3 to app5). The automated checks were repeated on c9ba49b; the journeys were not.

| Item | Proven | Kind | Evidence | Missing |
|---|---|---|---|---|
| D1 Complete Rust app | Package builds from the documented command, installs with Python off PATH, starts, self-checks, has no Python files and only allowed imports | real (developer PC), c9ba49b | [checks](orchestrator-fixes1/), [README](../../README.md) | Clean Windows PC without developer tools; all journeys there |
| D2 Whole-app parity | 348 of 466 rows pass after a row-by-row audit, 2 do not apply | real, synthetic and test (see last column of inventory) | [inventory](parity-inventory.md), [app4](app4/README.md), [app5](app5/README.md) | 17 rows differ from Python; 94 are not shown yet (4 benchmark); 5 need a live Google sign-in ([audit](audit/round1.md), [older list](app5/open.txt)) |
| D3 Read-aloud parity | Selection, clipboard, pause, resume, stop, speed, all 8 voices and dictation interrupting playback, on the real output device with no gaps | real, earlier builds | [app4](app4/README.md), [bench](bench/) | Repeat on the final build: word round-trip, long passage at 2.0x, after idle |
| D4 More natural speech | Matched samples; word errors 8/1448 against 21/1448 on the final speech code | synthetic | [samples](tts/samples.md), [method](tts/README.md) | The owner's listening decision |
| D5 Performance | Startup, dictation and back-to-back were no worse on earlier builds. Pause and stop were slower (194 against 172 ms, 15 against 7 ms); changed in 775dcb7, not yet re-measured | real, earlier builds, shared PC | [bench](bench/), [machine state](bench/machine-memory.md) | Full paired run on the final build, including 90-minute meeting, window, meeting, concurrent, 2.0x and interrupt |
| D6 Less RAM | Lower in every state sampled so far (ready, dictation peak, after unload, read-aloud peak) | real, earlier builds | [bench](bench/) | Meeting peak, window open and idle for Rust; final build |
| D7 Install and upgrade | Fresh install, copied-profile upgrade from Python, channels, busy deferral, rollback | real and test, earlier builds, scratch profile and redirected startup entries | [update](update/README.md), [map](update/test-map.md), [app3](app3/README.md), [app5 install](app5/install.txt), [channels](app5/channels.txt) | Repeat on final build; real startup entry on a disposable PC |
| D8 Ready to ship | 197 Rust tests pass, 0 fail, 5 ignored; the speaker test passes when run separately; 3 bridge tests; clippy; secret scan (1,125 blobs, 0 findings); docs, licences, changelog, PR text | test, c9ba49b | [checks](orchestrator-fixes1/), [test map](test-map.md), [PR text](../pr.md) | Windows CI (runs only after push), review findings closed ([round 1](review/)) |
| D9 Proof | This matrix and the linked raw evidence | n/a | this file | Final build identity and the missing evidence above |
| D10 Run record | Draft | n/a | [run report](../run-report.md) | Final times, tokens and stop reason |

## Ignored tests
Five tests do not run by default:
* the keyboard-hook watchdog needs the desktop to itself (run separately, [app4](app4/README.md));
* the daily-build update needs a disposable folder;
* the Python LLM comparison needs the baseline environment;
* the calendar timing is a measurement ([calendar](calendar/README.md));
* `pause_resume_and_stop_wake_the_speakers` needs speakers. It passed here ([output](orchestrator-fixes1/speakers.txt)); Windows CI will not run it.

## Reproduce
Build and check commands are in [app5](app5/README.md#reproduce). Benchmark commands are in [tools/bench](../../tools/bench/README.md). Voice commands are in [crates/tts](../../crates/tts/README.md#verification).
