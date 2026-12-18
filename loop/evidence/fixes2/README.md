# Round 2 parity evidence

Windows 11 x64 on 18 December 2026. Start c9ba49b. Four build jobs, one target directory, no incremental builds or dev debug symbols. Tests used unique scratch profiles, install, Run file, menu and vault names. Input came from synthesized speech and WAV fixtures with Alt+Win. The probes used no live microphone or Google account and left the theme and default devices unchanged. All screenshots are individual Yappr windows.

[Inventory](../parity-inventory.md) has 433 passes including 14 pre-existing design exceptions, 26 pending, five blocked and two inapplicable. See [all open rows](open.md). The final trace at 09:25 records SHA-256 digests for the exact synthetic [dictation](fixture-dictation-body.json) and [meeting](fixture-meeting-body.json) POST bodies. No request headers were saved.

## Reproduce

Set YAPPR_TEST_VAULT to a new scratch service, YAPPR_DATA_DIR, YAPPR_INSTALL_DIR, YAPPR_START_MENU and YAPPR_RUN_FILE to scratch paths and YAPPR_TEST_CHORD to alt+win before running anything. Set CARGO_BUILD_JOBS=4, CARGO_INCREMENTAL=0 and CARGO_PROFILE_DEV_DEBUG=0. Use the baseline virtual environment for pytest and the probes. Create target/speech.wav with System.Speech.Synthesis.SpeechSynthesizer SetOutputToWaveFile and Speak("Please send the report today."). The driver resamples to 16 kHz.

```powershell
cargo test --workspace --locked --no-fail-fast
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --locked --manifest-path packaging/native/Cargo.toml --target-dir target/release/update-tools --bin update-assets --release
python -m pytest -q tests/test_updater.py
powershell -NoProfile -ExecutionPolicy Bypass -File packaging/build.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools/app3_install.ps1
$dir="$PWD/target/install/versions/$(Get-Content target/install/current.txt)"
powershell -NoProfile -ExecutionPolicy Bypass -File packaging/check-imports.ps1 -Directory $dir -Speech "$PWD/target/install/espeak-ng.dll"
cargo build --locked -p yappr --example fixture_document
python tools/app4_probe.py --fixes2
```

Repeat the last command separately with --seeded, --speech, --segments, --fallback, --finish2, --calendar2, --document2 and --trace2. The calendar fixture assumes winter CET. The probes need an uninterrupted interactive desktop. Each trial creates its own job and profile. The clipboard check compares text without printing it. See jobs.txt for cleanup.

## What changed

[Red](red.txt) records failures before correction. [Green](checks.txt) lists the tests, including isolated child runs. Count only unfiltered workspace suites. 235 passed, five ignored, zero failed. Separate native updater test and three Python bridge tests passed. Clippy passed with warnings denied. The ignored cases were exclusive hotkey recovery, disposable daily update, Python LLM comparison, large-feed measurement and hardware speaker playback.

* fixes2_whole and pauses moved the first cut to 15 seconds and forced cut to 60. See [submissions](probe.txt) for 12 seconds whole and 17 seconds split during capture. The split trial used fixed STT output. The hands-free trial used real local STT.
* fixes2_late and roundtrip cover a hidden same-process clipboard owner on an isolated window station, a changed sequence, user input, DIB, file list, RTF, HTML and a timed-out partial snapshot. Cross-process ownership or intervening input suppresses restoration to avoid undoing a user's copy. The child has an explicit temporary data directory and test vault.
* fixes1_private_warnings, fixes2_private_categories, fixes2_network and connection_test_and_timeout retain rules and diagnostic categories without logging request or response content. The Windows loopback timeout actually reported Winsock 10060. DNS and TLS strings were exercised locally. fixes2_levels and rotation_and_redaction check severity, source and backups. See debug stderr in probe.txt.
* fixes2_client_warning, fixes2_revoke and fixes2_skipped verify client discovery, unlocked revocation and one count per refresh. The installed feed had one broken event and a valid W. Europe Standard Time entry. fixes2_settings accepts numeric 3.5 as integer 3 and rejects the string "3.5".
* fixes2_counter covers unwinding with outstanding work. Summary, meeting, recovery, paste and dictation work now use drop guards. fixes2_tail preserves an earlier transcript and records the failed final transcription. fixes2_notice sets the shutdown toast to the full 600-second wait. fixes2_output checks one specific playback error without a second generic toast. fixes2_missing_run covers creating the missing Run key in a scratch location.
* fixes2_current, zip_link, edited, feature, diverged and unconfigured restore the displayed build and reason wording. skip_bad and fixes2_helper_log cover retained reasons and append-only progress. fixes2_timeout checks 300 seconds for self-check. fixes2_python_state migrates the former hash directory, preserves bad versions and consumes the Python result once. The native helper and plan format remain different. schedule_defaults_and_overrides and fixes2_murmur_instance cover legacy configuration. Internal pipe credentials remain an explicit parent-child protocol as in Python.
* **Did not reproduce** Gemini F7. fixes2_partial_frame decoded every sample from a non-frame-aligned FLAC before and after. No codec change. The calendar already covered the fixes1 time-zone mapping. This round added the skipped-event count and installed prompt proof.

## Evidence boundaries

[First install](first-install.txt) records the package and executable hashes for 49e5e44, used through the calendar trial. [Second install](trace-install.txt) covers 1589e03 after factoring the same late restoration into a callable function for the hidden-window test and extending Google tests. The [final install and imports](package.txt) cover 3c31c55. Both the document and trace trials ran on that package. The probe records each executable hash. Test-only notification recording requires a scratch vault and explicit switch. The ready update used synthetic metadata without an asset, so preparation then failed as intended.

Rechecked fixes1/installed.txt for F1 concurrent dictation and quit, F2 read-only speed survival, F3 truncated audio and three real reports, and F5 MME. Rechecked fixes1/checks.txt for F7 vault selection, F8 capture recovery, F9 preload, F10 synthesis skip, F11 warnings, F12 clipboard retries, F13 rollback, F14 speaker playback and F15 launcher replacement, plus fixes1/package.txt for install checks. These supplement the named tests and installed journeys in the inventory. They do not establish live hardware changes or clean-machine parity.

The document test used a synthetic document inside the installed WebView2 browser and a separate Rust UI Automation client. Only its own window handle was passed to the client. FixtureDocumentVisible was returned, while the title, password, toolbar, menu and tab markers were absent. Both Python and earlier Rust checked the limit between elements, allowing a large final value to overflow it. The inventory specifies a hard cap. fixes2_document_limit now includes Unicode and separators within that cap. The first test invocation used an unresolved relative executable path and ended before measurement. The next two used the absolute path.

The initial --trace2 run at 09:15 used a short sentence with punctuation. Local cleanup skipped the AI request and the probe also misclassified the meeting payload. The assertion failed. Later runs repeated the fixture five times and classified the actual request shapes. The local server inspected every request body. The observer sampled the program and its descendants and searched the scratch profile, including redirected TEMP and TMP, for audio extensions. Sampling began after the WebView appeared and can miss short-lived activity. This is not a complete OS packet or filesystem trace. The Shell UI Automation query during the final trace found one Yappr taskbar button for the two scratch processes. The exposed taskbar did not return the exact tray tooltip.
