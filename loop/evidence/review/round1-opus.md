# Round 1, Claude Opus 5.5 (high), on a1472d0
VERDICT: CHANGES · SCORE: 5/10. Read-only review; F1 to F13, F15 and F16 come from reading, not reproduction. The orchestrator then read the code for each behaviour finding and confirmed it.

| ID | Level | Finding | Outcome |
|---|---|---|---|
| F1 | blocker | `api.rs:183` "Write the summary again" holds `App.gate` through the AI request (up to 120 s), blocking hotkeys, window, meetings and finishing dictations. Baseline took no lock. | fix: fixes1 |
| F2 | blocker | `runtime.rs:908-977` a failed settings or dictionary write (`?` in the main loop) exits Yappr and skips shutdown, cutting off a live meeting. | fix: fixes1 |
| F3 | blocker | `audio.rs:332,380`, `runtime.rs:294` a microphone failure mid-dictation drops the audio already captured and segments already transcribed. Baseline kept them. | fix: fixes1 |
| F4 | blocker | `calendar_watch.rs` maps five Windows zone names and ignores VTIMEZONE; one unmapped zone, bad RRULE, date-only EXDATE or DST-gap time fails the whole feed. Baseline handles them. Missing from app5/open.txt. | fix: calendar |
| F5 | blocker | `engine.rs:169` the MME fallback needs `libportaudio64bit.dll`, which is never packaged. P173 is marked installed on normal playback only. | fix: fixes1 |
| F6 | blocker | Inventory evidence: P438 (check cannot fail, no attendee supplied), P237 and P235 (unit only), P095 (nothing is logged), P155 (fake reader), P009 and P010 (one unit test), P207 (no failed chunk in the installed run), P312 (wrong citation). | audit, then regrade |
| F7 | should | Any custom `YAPPR_DATA_DIR` switches the credential store and meetings folder, but the docs offer it to users. Weakens D7. | fix: fixes1 |
| F8 | should | `audio.rs:517` a failed meeting write ends the capture worker while the call still looks active. | fix: fixes1 |
| F9 | should | `voice.rs:274` `loaded()` waits for the whole load, so "Loading voice…" cannot show during one. | fix: fixes1 |
| F10 | should | `reader.rs:317` one failed chunk ends the read; baseline skipped it. | fix: fixes1 |
| F11 | should | `cleanup.rs:199` AI errors and rejected output are not logged; baseline logged a warning. | fix: fixes1 |
| F12 | should | `paste.rs:284` returns without restoring the clipboard if it cannot be reopened. | fix: fixes1 |
| F13 | should | `update/worker.rs:467` an error inside rollback skips the relaunch. | fix: fixes1 |
| F14 | should | Windows CI not run; the WASAPI test reports a pass without speakers. | test: fixes1; CI after push |
| F15 | nit | `install.ps1:106` launcher never replaced, old versions never removed. | fix: fixes1 (launcher fixes must reach users) |
| F16 | nit | `window.rs:44` file-driven test hook in the release build. | declined: the installed-app probes drive the shipped package through it. It needs an environment variable set by the same user, who can already control the app. |

Held up: test counts; installed evidence for hotkeys, focus-safe paste, eight voices, meeting recovery, update rollback and migration (mostly earlier builds); pipe authentication, Google PKCE and state, key redirects, update hashes, retention and the `wasapi.rs` pause, resume and stop logic. Not fully read: `bar.rs`, `speech_text.rs`, the speech model, voice detection and feature code, updater tests. Benchmark data not audited.
