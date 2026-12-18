# Round 1 failure paths

Clean start d8c4eed40156d8a96bc18874b9e0a17fae0407db on rust/t3-loop-fixes1. Final package built from b7b04f439fbec58fcee16280aa49755c5e308d37 on Windows 11 x64, 2026-12-18. Shared host, six Cargo jobs, incremental builds and dev debug symbols disabled. No performance claims.

[Red excerpts](red.txt) are from the old behavior with tests added. For F7 and F11 the old selection and cleanup paths were exposed through a function and an unused warning callback before testing. F14 checks registration in the ignored list. Speaker loss was not simulated. [Green checks](checks.txt) contain test lines and suite results. Count zero-filter suites only because some integration tests spawn a child. 194 Rust passes, four ignored, zero failed. The speaker test passed separately. The exclusive hotkey watchdog, disposable daily build and Python LLM comparison remained ignored. Three Python bridge tests passed. Workspace Clippy passed with warnings denied.

| Finding | Failure before change | Green evidence | Inventory supported in part |
|---|---|---|---|
| F1 | Input stalled during AI request | Installed slow local summary plus dictation. Tray quit waited until the summary was on disk. The shutdown counter covers requests started before closing. Sample playback now uses the read lock while waiting for speakers. | P310, P393 |
| F2 | Read-only settings ended the host | Installed speed shortcut logged permission denied, left the file unchanged and answered another RPC. Visibility, position and dictionary undo use the same handler. Loop errors reach shutdown. | P168, P331 |
| F3 | Truncated WAV lost captured speech | Installed second paste with fixture STT. A separate 16-second truncated stream pasted all three spoken reports using real local STT. Capture drains pending samples, reports failure and preserves earlier segments. | P011-P013 |
| F5 | Missing DLL | Installed MME loopback and [PE import audit](package.txt). Native WASAPI opens before the DLL is loaded. The switch forces both WASAPI paths to fail. | P173 |
| F7 | Custom data selected a fixture service | fixes1_vault checks service selection, missing test vault and reserved names without accessing live credentials. Custom profiles still skip Murmur migration. Only test profiles redirect default meetings and startup. | P415, P425, P428 |
| F8 | Access denied ended capture | capture_failures_and_recovery blocks a FLAC path, observes a warning, removes the obstruction and verifies resumed writing. Lost intervals can contain silence. | P192, P207, P212 |
| F9 | Readiness blocked on the load lock | fixes1_loading_status returns false while the lock is held. | P155 |
| F10 | Second synthesis failure ended playback | fixes1_skip_chunk plays chunks 1, 3, 4 and 5. missing_model still fails the read. | P164, P174 |
| F11 | No warnings | fixes1_private_warnings verifies fixed diagnostic strings for failure and rejection. The app logs only categories at WARNING. | P095-P096 |
| F12 | Failed reopen left private text behind | paste::tests::roundtrip checks restoration and intervening copy on an isolated window station. Retries are bounded. | P077, P080 |
| F13 | Bad-version metadata failure skipped recovery | fixes1_rollback_metadata_failure verifies the old commit and old executable ran despite a returned error. | P401-P402 |
| F14 | No ignored speaker test | Explicit speaker test below. Windows CI remains for the integrator. | P170, P173 |
| F15 | Stale launcher after installation and update | fixes1_update_launcher and installed ZIP upgrade with a deliberately changed launcher hash, locked, unrelated and stale folders. | P400, P412 |

## Reproduction

Use the scratch setup in the app4 evidence README, including its synthesized "Please send the report today" WAV and archived f8eef60 Python modules. Set YAPPR_TEST_VAULT to a unique fixture service alongside scratch YAPPR_DATA_DIR, YAPPR_INSTALL_DIR, YAPPR_START_MENU and YAPPR_RUN_FILE, and YAPPR_TEST_CHORD to alt+win. The probe creates its own profile and vault per run. Use the baseline virtual environment for Python.

~~~powershell
cargo test --workspace --locked --no-fail-fast
cargo clippy --workspace --locked --all-targets -- -D warnings
python -m pytest -q tests/test_updater.py
cargo test -p yappr-tts --lib pause_resume_and_stop_wake_the_speakers -- --ignored --nocapture
powershell -NoProfile -ExecutionPolicy Bypass -File packaging/build.ps1
# Seed target/install once with tools/app3_install.ps1 before testing an upgrade.
powershell -NoProfile -ExecutionPolicy Bypass -File tools/fixes1_upgrade.ps1
$dir = "$PWD/target/install/versions/$(Get-Content target/install/current.txt)"
powershell -NoProfile -ExecutionPolicy Bypass -File packaging/check-imports.ps1 -Directory $dir -Speech "$PWD/target/install/espeak-ng.dll"
python tools/app4_probe.py --keys --fixes1
python tools/app4_probe.py --mme
python tools/app4_probe.py --quit --summary-quit
python tools/app4_probe.py --keys --mic-long
~~~

[Installed runs](installed.txt) include captured output and Job Object membership after cleanup. On an initial MME run some WebView descendants outlived the inner ten-second wait. The supervising job removed all of them. The final probes report stragglers to that supervisor and assert zero survivors. No live microphone, live account, external provider or owner credential was needed.
