# Remaining checks

433 pass, 26 pending, 0 fail, 5 blocked, 2 n/a.

| Row | Area | Reason and next check |
|---|---|---|
| P006 | Dictation | pending: app5/open.txt and app5/probe.txt --extras F24 reached WebView and cancel left no history. Verify default chord with desktop switching on isolated desktop |
| P008 | Dictation | pending: app5/open.txt and app5/keys.log and tests.txt audio::tests::rates use WAV. Observe live capture sessions before, during and after stop and cancel on an authorized microphone |
| P009 | Dictation | pending: audit/round1.md, not shown: real microphone failure in the running app (evidence is a fixture WAV and a detached bar) · block mic access for the test app, hold the chord, capture the toast, then dictate again |
| P010 | Dictation | pending: fixes2/probe.txt trace sockets and submissions, checks.txt rates. Only meeting FLAC observed in sampled data and redirected temp folders. Repeat with event-level file and network tracing to exclude short-lived writes or connections. |
| P053 | Hotkeys | n/a: replaced by in-process hook thread (decision in progress.md) |
| P054 | Hotkeys | n/a: replaced by in-process hook thread (decision in progress.md) |
| P064 | Hotkeys | pending: app5/open.txt and app5/probe.txt --extras shows mask and F24 passthrough. Verify a second Ctrl+Win listener on isolated desktop without affecting owner shortcuts |
| P072 | Paste & clipboard | pending: fixes2/checks.txt paste::tests::roundtrip restores DIB, DROPFILES, RTF, HTML, privacy and Unicode on an isolated station. Confirm image restoration after installed dictation on a disposable clipboard. |
| P083 | Paste & clipboard | pending: app5/open.txt and app5/selection.log and tests.txt paste::tests::terminal_copy. Trace actual Ctrl+Insert and fallback copy keys in GUI and Windows Terminal with disposable selection |
| P173 | Read-aloud | pending: fixes2/probe.txt WASAPI, fixes1/installed.txt F5 MME, fixes2/checks.txt broken_device, fallback and fixes2_output verify the specific toast. Rust opens the Windows default directly. Verify a long device name and both outputs failing on a disposable PC. |
| P185 | Meetings | pending: app5/open.txt and app5/probe.txt --chunks and tests.txt audio::tests::reconnect_deadlines. Use authorized live Meet audio, change headset mid-call and verify new device note |
| P195 | Meetings | pending: app5/open.txt and app5/probe.txt --chunks and tests.txt audio::tests::reconnect_deadlines. Use authorized live Meet audio, change headset mid-call and verify new device note |
| P225 | Calendar & Google | blocked: with an authorized Google account click Connect, verify external browser consent and return. See checks.txt connect_pkce_wrong_state for the local protocol. |
| P230 | Calendar & Google | blocked: complete live Google consent and verify the connected email in Settings and the scratch profile. |
| P233 | Calendar & Google | blocked: confirm Disconnect on a live test account, verify revocation, empty credential and cleared email. Local revoke lock check in fixes2/checks.txt fixes2_revoke. |
| P234 | Calendar & Google | blocked: leave Google consent pending and check the Cancel control and polling, then finish consent and verify the toast. |
| P263 | Settings | pending: audit/round1.md, not shown: the chosen microphone is used for the next dictation and meeting · choose a second input in the app and log the opened device |
| P268 | Settings | blocked: compare the email returned to the window before and after live Google connect and disconnect and reject direct edits. |
| P289 | Window | pending: app5/open.txt and app5/probe.txt --geometry narrow viewport and 3px keyboard outline, app4/probe.txt --pages media rules. Exercise live OS theme and reduced motion changes |
| P352 | Bar | pending: measure resting CPU and the countdown timer in an isolated idle benchmark. |
| P354 | Tray | pending: fixes2/probe.txt fallback forced unavailable and app5/probe.txt Shell_NotifyIconW add, checks.txt bar_fallbacks. Inspect the live Explorer tooltip and icon on a disposable desktop. |
| P374 | Notifications | pending: fixes2/finishing.png, paused.png, resumed.png, speed-up.png and checks.txt fixes2_output, fixes2_device_error. Trigger remaining microphone, speaker, window and update failures and compare every toast on disposable Windows. |
| P377 | Startup/logging | pending: app5/open.txt and app5/keys.log and probe.txt --migration. Trace full production startup order including Run migration on clean Windows |
| P396 | Updates & install | pending: fixes2/checks.txt fixes2_python_state and probe.txt notice stream prove SHA1 migration and one notice. The native executable still uses a detached helper and plan-<pid>.json. Confirm acceptance of the native equivalent of Python helper.py and plan.json. |
| P411 | Updates & install | pending: app5/open.txt and app5/models.txt real 15 files with local transport, failure propagation and second install cache reuse. app5/install.txt cached package. Verify first live download on fresh Windows |
| P413 | Updates & install | pending: app5/open.txt and app5/tests.txt local tests and .github/workflows/tests.yml bridge step. Remote PR, push and gated tag workflows require CI |
| P422 | Migration | pending: app5/open.txt and app5/tests.txt startup::startup_run_value_and_migration and install.txt redirected Run. Check real Run and Startup migration on disposable Windows |
| P427 | Privacy/security | pending: fixes2/fixture-dictation-body.json and fixture-meeting-body.json match the exact local AI requests in fixes2/probe.txt. No audio in either. A process-level network trace must still exclude other short-lived destinations. |
| P431 | Privacy/security | pending: fixes2/probe.txt --trace2 observed local AI and iCal plus a file-backed update. Sampled sockets may miss short connections. Trace process traffic from launch through a real GitHub check and first model download on disposable Windows. |
| P453 | Performance | pending: benchmark idle working set with and without voice and window on an otherwise idle PC. |
| P454 | Performance | pending: measure memory over a long fixture call and CPU per five-minute piece on an idle PC. |
| P455 | Performance | pending: trace frame rates in all four states and text width cache hits in an isolated benchmark. |
| P463 | Interactions | pending: audit/round1.md, not shown: microphone change without restart. The other settings are in --memory, --tray --refresh and --settings · same run as P263 |
