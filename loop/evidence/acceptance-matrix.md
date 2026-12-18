# Acceptance matrix (t3-loop arm)

Build under test: code at 1e9c1dc. Later commits change only notes, evidence, the README figures and the benchmark scripts. Package SHA-256 `fd7bfc465c34d02fcbd3111f264fc32de2bcfe8ce82fbe3a2450645f728952f8`, installed `yappr.exe` SHA-256 `f12de3af69ba4b383e899971c6713ec72ad0c7fff86374ac3dcf98bf57441965`. Windows 11 Home build 26300 x64, CPU only. Baseline: f8eef60.

Kinds of evidence: **real** = installed app driven and observed; **test** = automated test of shipped code; **synthetic** = real app with a recorded input or a local stand-in for an AI or calendar service.

| Item | Proven | Kind | Evidence | Missing |
|---|---|---|---|---|
| D1 Complete Rust app | Builds from the documented command, installs with Python off PATH, starts, self-checks, ships no Python files, allowed imports only | real, this PC, final build | [checks](orchestrator-final/) | A clean Windows PC |
| D2 Whole-app parity | 437 of 466 rows pass, 2 do not apply | real, synthetic, test (last column) | [inventory](parity-inventory.md), [audit 1](audit/round1.md), [audit 2](audit/round2.md) | 22 rows pending, 5 need a live Google sign-in. None is known to differ from Python by accident; deliberate differences are marked "by design" in the inventory, such as P396 |
| D3 Read-aloud parity | Long passage at 1.3x and 2.0x on the real speakers: 0 gaps, 0 underflows in 40 reads. Pause, resume, stop, interrupt | real, final build | [benchmark](bench/paired/README.md), [final journeys](final/) | See the final journeys file |
| D4 More natural speech | 12 matched pairs. Word errors 8 of 1448, Python 21 of 1448 | synthetic | [samples](tts/samples.md) | The owner's listening decision |
| D5 Performance | Every time better or no worse except two flagged rows: stop at 2.0x after a fixed delay (7 ms Python, 17 ms Rust; equal when measured at varied positions) and the slowest of 10 meeting finishes | real and synthetic, final build | [benchmark](bench/paired/README.md) | The 90-minute call has two pairs, too few for a statistical verdict. Both favour Rust |
| D6 Less RAM | Lower in every state, working set and private memory | real, final build | [benchmark](bench/paired/README.md) | Nothing |
| D7 Install and upgrade | Fresh install, upgrade from Python with a copied synthetic profile, channels, busy deferral, rollback | real, scratch profile and redirected startup entries | [final journeys](final/) | Real startup entry on a disposable PC |
| D8 Ready to ship | 238 Rust tests pass, 0 fail, 5 ignored; speaker test run separately; 3 bridge tests; clippy; secret scan; docs, licences, changelog, PR text | test, final build | [checks](orchestrator-final/), [test map](test-map.md), [PR text](../pr.md), [reviews](review/) | Windows CI, which runs when the PR is opened |
| D9 Proof | This matrix and its links | n/a | this file | n/a |
| D10 Run record | Report | n/a | [run report](../run-report.md) | n/a |

Most installed feature journeys were recorded on earlier builds of this branch (app3 to fixes2). The final build repeated the automated checks, the benchmark journeys (dictation, read-aloud, window, meetings, combined use) and the install and update journeys.

## Ignored tests
* The keyboard-hook watchdog needs the desktop to itself (run separately, [app4](app4/README.md)).
* The daily-build update needs a disposable folder.
* The Python AI comparison needs the baseline environment.
* The calendar timing is a measurement ([calendar](calendar/README.md)).
* `pause_resume_and_stop_wake_the_speakers` needs speakers. It passed here ([output](orchestrator-final/speakers.txt)). Windows CI will not run it.

## Reproduce
Build and check commands: [app5](app5/README.md#reproduce). Benchmark: [tools/bench](../../tools/bench/README.md). Voice: [crates/tts](../../crates/tts/README.md#verification). Final journeys: [final](final/README.md).
