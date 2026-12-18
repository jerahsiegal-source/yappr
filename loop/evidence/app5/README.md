# App5 verification on Windows

All 158 rows in the brief have a disposition in [the inventory](../parity-inventory.md). There are 131 passes, 6 native equivalents and [21 outstanding checks](open.txt), including 4 benchmarks. This is not full parity acceptance.

## Reproduce

Use the scratch paths and resource limits in the app5 brief. I used 4 Cargo jobs, no incremental compilation, dev debug level 0 and 4 test threads. The Python commands below use the baseline virtual environment. The Windows UI tests require an interactive desktop, cached models and the synthetic 16 kHz speech fixture described in app4. Use a separate scratch profile per run. The wrapper sets Alt+Win, paths for the profile, launcher, Run and Start Menu, and assigns the driver to a kill-on-close Job Object before imports.

```powershell
cargo test --locked --workspace --no-fail-fast
cargo clippy --locked --workspace --all-targets -- -D warnings
python -m pytest -q tests/test_updater.py
powershell -NoProfile -ExecutionPolicy Bypass -File packaging/build.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools/app3_install.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools/app5_channels.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools/app5_models.ps1
python tools/app4_probe.py --app5 --keys --focus
```

[tests.txt](tests.txt) records 188 Rust passes, zero failures, three ignored and three Python bridge passes. Count only suite results with zero filtered tests. Some tests start a child copy. The ignored cases require an exclusive watchdog desktop, disposable daily build workspace and separate Python LLM compatibility setup. Clippy passed. [install.txt](install.txt) records successive release ZIP and installed executable hashes. The last package was built from a4f16a9. Subsequent changes are probes and evidence only. [channels.txt](channels.txt) covers activation and saved choices, including Git hooks in a disposable fixture. [models.txt](models.txt) exercises Install-Models with local transport backed by pinned snapshots. A deliberately thrown error propagated. The empty fixture cache received 760,058,371 bytes across 15 files, and the second run made no requests. A longer scratch directory first exceeded the PowerShell copy path limit. No cold internet download was attempted.

## What changed

* [Python](python-calendar.txt) and the Rust test outlook_future_override use crates/core/tests/outlook.ics from 20 February to 20 March 2026 UTC. Python moved the rest of the series to 10:30 local for 45 minutes. Rust had kept the original event after the first override. The fix handles the shift across the March DST boundary, including occurrences crossing query bounds. This covers the mapped Eastern Standard Time zone. Arbitrary custom timezone definitions were not verified.
* Tray repaste initially timed out after the menu took focus. The corrected path uses the pre-menu target and rechecks focus before injection. The skipped row, Notes hint, tray and shortcut now agree. A missed keyboard transition and hook reinstall are visible in keys.log.
* Fixed calendar failure logging to omit sensitive details, missing badge/font and tray fallbacks, prompt icon, late voice cancellation, overlapping update checks, development checkout defaults, shortcut description, hidden spelling notification logging and tray shutdown. Update cleanup now counts toward the 1.5 second wait. The old process exited 1.75 seconds after the probe saw the log, including teardown. The prior run took 2.032 seconds. The detached helper ran from the original version and the replacement consumed its healthy result.
* The Windows workflow now includes the three kept Python upgrade tests. Native releases ship their runtime. They replace the old shortcut and Run target without installing into or uninstalling from a separate Python environment. The hotkey worker is an elevated thread. Session traces report actual builder options, not measured performance gains.

[negative.txt](negative.txt) contains red runs for 41 distinct tests. Temporary local changes included accepting extra modifiers, missing right Ctrl, shifting timers, dropping the key tag, skipping masking, changing cleanup budgets, hint limits and usage projection, changing OAuth responses, clearing a pre-existing word, conflating queued targets, changing recovery boundaries, removing late-cancel retry, ignoring a model pin, changing GDI fallback color and shortening toast times. The Outlook case failed on the original code. Restored sources passed the suite. These are targeted controls, not an exhaustive mutation score.

## Installed observations

[jobs.txt](jobs.txt) lists trial arguments and supervisor results, including failed attempts. Append the listed arguments after python tools/app4_probe.py. [probe.txt](probe.txt) contains timestamped observations, including retries. Each regular trial identifies the executable SHA-256. Earlier builds supplied some screenshots. The bar images contain only the app window. Main examples include [listening](listening0.png), [processing](processing2.png), [skipped paste](skipped.png), [learning](learned.png), [meeting](meeting3.png), [summary failure](error-notice3.png) and [updating](updating.png).

* The focus trial still showed the hint at 4.406 s and idle at 5.703 s. The queued trial ran a delayed loopback cleanup while a second recording started. The slow endpoint outlasted its client in the successful retry, exercising rules fallback. The input lengths were 119 then 148 and the original clipboard returned. A prior queue attempt timed out despite two history entries marked pasted. The cause is unresolved. Clipboard checks compared contents in memory and retained no owner text.
* A 365-second synthetic call at 30x input speed produced two readable five-minute PCM16 FLAC files. The dictation completed at 03:53:22.834 before chunk 0 at 03:53:22.986. Both audio files disappeared after saved progress. See [the transcript](fixture-chunk-transcript.md). No private microphone audio was captured.
* Network samples cover the host, window and WebView descendants after window startup. No external sockets were observed during monitored trials. Sampling cannot exclude short connections, startup traffic or activity outside those processes. The profile sentinel check covers top-level application files. No OS-wide disk trace was taken.
* The migration probe uses an explicit synthetic predecessor and two profile-specific credential services. Ordinary redirected startup still skips migration. A locked file produced error 32 without preventing startup. Both scratch services were checked empty. No live Run entry was changed.
* Focus loss, missed input, incomplete learning, picker lookup, stale UI timing and WebView shutdown delays affected individual attempts. Job cleanup covered failures as well as successes. Two earlier WebView cleanup assertions timed out. The supervisor removed the remaining descendants. [processes.txt](processes.txt) records the final checkout-scoped process check.
