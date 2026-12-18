# Paired benchmark of the final build

Build 1e9c1dc (installed `yappr.exe` SHA-256 `f12de3af...441965`) against the Python app f8eef60. Same PC, same inputs, one trial at a time, Python then Rust. 18 December 2026, 09:42 to 13:53. Other programs used about 25 to 33% CPU throughout. [All results](report.md), raw trials in `baseline/` and `candidate/`.

**Result:** RAM is lower in every state. Every time is better or no worse, except two flagged rows explained below.

| Flag | Numbers | Reading |
|---|---|---|
| `read20.stop_s` | 7.4 ms Python, 16.8 ms Rust, n=20 | The trial stops once, after a fixed delay, so it always lands near the same word. The `stops` suite stops at 12 varied positions per trial: 12.5 ms Python, 11.9 ms Rust, n=36 each. Pausing: 174 and 164 ms. |
| `meeting.finalize_s` | median 1.68 s Python, 1.55 s Rust; slowest of 10: 1.86 and 2.10 s | With 10 trials the p95 is the slowest trial. One Rust trial was slow. Finishing the 90-minute call was faster in Rust (12.8 against 13.7 s). |

**Added after the first results.** The rule was written in `loop/progress.md` before each extra run, and every trial is kept: read13 and read20 pairs 6 to 20 (pause at 1.3x and stop at 2.0x were flagged), the `stops` suite, meeting pairs 4 to 10 (slowdown of another program was flagged, 9.2 and 9.5% after 10 pairs).

**Limits**
* The 90-minute calls have two pairs, so the report marks them "insufficient" for a verdict. Audio was fed in at 20x speed.
* The AI service was a local stand-in. The microphone and meeting audio were files. Speakers, keys, paste and speech models were real.
* `rejected/` holds six trials disturbed by lost focus or by the test script failing to read its own file. They were repeated.
* `rejected-harness/` holds 60 Rust trials that failed because of a fault in the test script, since fixed. `unpaired-baseline/` holds the Python trials that ran alongside them. Neither is counted.
