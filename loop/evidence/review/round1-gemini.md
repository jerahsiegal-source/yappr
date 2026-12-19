# Round 1, Gemini 4 Hydrogen (high), on a1472d0
VERDICT: CHANGES · SCORE: 6/10. Read-only review. Outcomes are the orchestrator's, after reading the Rust and Python code.

| ID | Level | Finding | Outcome |
|---|---|---|---|
| F1 | blocker | Done items D1 to D10 are incomplete. | known; open work |
| F2 | should | PortAudio fallback not shipped (same as Opus F5). Also, when the speakers cannot open, "Couldn't play sound" is immediately replaced by "Couldn't read that" (`runtime.rs:484`). | first part fixes1; second part confirmed, fixes2 |
| F3 | should | Clipboard not restored when it cannot be reopened (same as Opus F12). | fixes1 |
| F4 | should | Failed saves end the main loop (same as Opus F2). | fixes1 |
| F5 | should | "You have 0.2.0." is shown instead of the running build's version (`update/mod.rs:290`; Python showed the current build). The first start after upgrading from Python never shows "Yappr updated to ...", because the two helpers use different result folders. | confirmed, fixes2. The orchestrator also found that the Rust folder name uses `DefaultHasher`, whose result may change between Rust releases; same fix. |
| F6 | should | PR text links app3 evidence that was superseded. Inventory notes for P065, P131, P165, P173 and P010 claim more than was tested. | PR text fixed; rows go to the audit |
| F7 | nit | Add a FLAC rotation test with a length that is not a multiple of the frame. | fixes2 (meeting audio, cheap) |
| F8 | nit | Start-with-Windows fails if the Run key does not exist. Python has the same limit. | fixes2 (one call) |
| F9 | nit | A NUL in selected text gives a voice error. | declined: clipboard text ends at the first NUL, so it cannot reach this code |
| F10 | nit | With a chosen microphone, only default-device changes are watched. | declined: identical to Python; stream failure is handled |
| F11 | nit | Disconnect holds the account lock during the revoke request. | confirmed (Python does not hold its lock during the request), fixes2 |

Held up: credential layout, HTTPS-only clients, pipe authentication, path checks, password-field guards, WebView flags, lock ordering, speech cancel and pause, test mapping (197 of 198 non-updater cases) and 41 negative controls. 32 inventory rows matched their evidence.
