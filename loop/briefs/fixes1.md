# fixes1: app regressions found in review round 1

Read loop/briefs/common.md first, then loop/evidence/review/round1-opus.md (the findings, each confirmed in the code). Fix F1, F2, F3, F5, F7 to F13, F14 (test part) and F15. Another builder owns `crates/core/src/calendar_watch.rs`, its tests and calendar dependencies: do not touch those.

Why: the owner must lose nothing compared with the Python app. Most of these are failure paths where the Rust app loses dictated words, clipboard content or the running app and Python did not. The result wanted is the Python behaviour or better, with the smallest change. Look for the same mistake nearby (other long work under `App.gate`, other `?` that can end a long-lived loop) and fix those too; report them.

Decisions already made
- F1: no AI or network call under `App.gate`. Quitting must still wait for a running re-summary, as it does for meeting notes.
- F2: a failed write logs, shows a short toast in the existing wording style, and the app keeps running. If the main loop does end on an error, the normal shutdown still runs.
- F3: keep and transcribe everything captured before the failure, paste it as usual and tell the user the microphone stopped. Read how the Python recorder and app behaved first.
- F5: ship the same PortAudio DLL Python used (MIT), pinned by SHA-256 from a public source like the other native files, with its licence in the notices and the import check. It must not load unless WASAPI fails (memory matters). Prove the installed app plays through it when WASAPI is made to fail (a test-only switch is fine).
- F7: `YAPPR_DATA_DIR` alone must behave as in Python: real credential service name, meetings folder setting untouched. Test isolation moves to a new `YAPPR_TEST_VAULT=<service name>`, which also enables the scratch meetings folder and any other test-only behaviour now tied to a custom data folder where Python did not do it. Safety: if any other YAPPR_TEST_* or YAPPR_FAKE_* variable is set together with a custom data folder but YAPPR_TEST_VAULT is missing, refuse to start with a clear message. Set YAPPR_TEST_VAULT in EVERY script that starts the app (tools, tools/bench, packaging, examples, update tests) BEFORE running any of them: the owner's real credentials named Yappr are on this PC and must never be read or written.
- F10: skip a failed chunk and log it; stop with the voice error only when the model itself is not loaded.
- F11: log the error type and the rejection, never dictated text, prompts, replies or keys.
- F14: the speaker test must not count as a pass without speakers. Mark it ignored with a reason, like the other hardware tests, and document the command that runs it. Run it here and show the output.
- F15: install.ps1 replaces the launcher when its hash differs (handle it being in use) and the update path does the same if it can do so safely. Keep the current and previous version folders; remove older ones only when they are inside the install's `versions` folder, match the version-id pattern and are not in use.

Proof
- One focused test per fix that fails on the old code. Show the red and the green run for each.
- In the installed package: re-summary while dictating (slow fake AI), a read-only settings file while changing read speed, a microphone failure mid-dictation, WASAPI failure, and an upgrade over an existing install with an older launcher. Use tools/app4_probe.py and its Job Object.
- Full workspace tests, the three bridge tests, clippy, package, install, import check. Evidence and a short README in loop/evidence/fixes1/. Do not edit parity-inventory.md; list in the README which rows your evidence supports.

Running on this PC
- It is shared. Every process start leaks some memory until the next restart, so avoid needless process launches and polling loops. CARGO_BUILD_JOBS=6, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0. Stop and report if free disk drops under 4 GB or free RAM stays under 2 GB.
- YAPPR_TEST_CHORD=alt+win (overrides common.md), scratch YAPPR_DATA_DIR, YAPPR_INSTALL_DIR, YAPPR_START_MENU, YAPPR_RUN_FILE. Restore the clipboard. Close only processes you can show are yours, and end with a listing that proves none remain.
- No Windows user name, real addresses, audio files or files named history.jsonl, usage.jsonl, settings.json, dictionary.json, transcript.md or summary.md in evidence (prefix `fixture-`). Run `python tools/scan_history.py --staged` before each commit and never without --staged.

Commit as you go. Report: branch, commit, what each fix changed, red/green per test, anything uncertain.
