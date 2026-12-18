# Progress — Rust migration (t3-loop arm)

## Decisions
- Arm: t3-loop skill, orchestrator Claude Opus 5.5 (claude-opus-5-5); builder gpt-6.3-astra (medium, codex); reviewers gpt-6.1-terra, gemini-4-hydrogen, claude-opus-5-5 — all available at setup.
- Checkout: dedicated worktree C:/Users/<user>/Documents/Projects/Yappr-t3-loop, branch rust/t3-loop from main f8eef60 (brief baseline). INTENT.md copied in (it is untracked on the owner's docs branch). Other arms' worktrees/branches are not inspected.
- Rust toolchain: stable 1.100.1 msvc already in ~/.cargo (not on PATH by default; prepend $HOME/.cargo/bin). VS 2022 BuildTools present.
- Architecture: one Rust binary `yappr.exe`; same models (Parakeet TDT 0.6B v2 int8 for STT, Kokoro-82M v1.0 ONNX for voice) run through ONNX Runtime from Rust (`ort`); espeak-ng kept as separately-downloaded native library for phonemes (same as baseline); existing web UI kept, shown by WebView2 (wry) in an on-demand child process (same as baseline window.py); bar drawn natively with Win32 (tkinter replacement) to save RAM; settings/history/dictionary/credential formats kept byte-compatible so upgrade needs no re-entry.
- Hotkeys: low-level hook on a dedicated in-process thread instead of the baseline's separate Python hotkey_host process (fewer processes, less RAM); same behaviour incl. Start-menu suppression.
- Perf/RAM comparison: other experiment arms run on this machine concurrently, so benchmarks are interleaved A/B (baseline, candidate, baseline, …) with machine load recorded, rather than baseline-now/candidate-later.
- Test isolation: YAPPR_DATA_DIR per run under loop scratch, YAPPR_TEST_CHORD=ctrl+shift; never touch the owner's live profile; never quit Wispr Flow.

## Found, not fixed
- Calendar ICS: arbitrary embedded VTIMEZONE definitions and RANGE=THISANDFUTURE not verified in Rust (chrono-tz + Windows aliases). Check an Outlook-style ICS in phase 2; Claude retry timing differs from SDK (one fixed retry).
- Baseline quirks kept as-is for parity (inventory notes): speed slider min 0.7× but saved speed clamps to 0.8×; welcome provider switch always resets model/prices while Settings only when model was default; "Hear sample" not blocked during dictation/meeting. README/DESIGN.md text out of date vs code (bar menu has no Settings item, names of tabs/buttons, calendar card wording, welcome wizard). Migration preserves code behaviour; doc fixes limited to what the Rust change touches.

## Blocked

## Log
- 2026-12-17T20:51-05:00 Run start (setup).
- Baseline pytest at f8eef60 (venv Python 3.12.10, PYTHONPATH=worktree): 349 passed, 1 failed (tests/test_updater.py::test_helper_ends_a_new_version_that_hangs_and_goes_back). Re-run of test_updater.py alone: a different updater test failed (test_helper_moves_a_detached_release_checkout), 36 passed → updater helper tests are timing-flaky under the current machine load (other arms running). Evidence: loop/evidence/baseline-pytest.txt.
- 2026-12-17 ~21:15 Workspace skeleton committed (91466e6), builder rules (8c4e0b2). Phase 1 started: 4 Astra builders in parallel worktrees — stt (Parakeet, exact onnx-asr parity), tts (Kokoro + naturalness + samples), core (config/creds/storage/cleanup/llm/google/calendar), platform (hotkeys/paste/uia/audio capture/bar/tray/window/pipe). Size guesses: stt ~1.2k lines, tts ~2k, core ~4k, platform ~5k.
- Decision: tts crate owns speech_text (read-aloud-only logic) so parallel builders never share files.
- Phase 1 +1 builder: update (Rust updater/helper, packaging, install.ps1, Python→Rust upgrade bridge, release CI). Size guess ~2k lines + scripts.
- Decision: existing Python installs upgrade through their OLD helper, so the new commit keeps a stdlib-only `yappr/` bridge that hands over to the Rust exe once (shortcut, Run entry, nonce). It is legacy-upgrade plumbing run by the old install, not a runtime dependency; fresh installs have no Python.
- Phase 1 +1: bench harness builder (A/B harness, log contract, baseline numbers). Rust app must emit the timing log lines in tools/bench/LOG_CONTRACT.md.
- Parity inventory done (Claude opus subagent: 336,333 tokens, 33 tool uses, 13 min): 466 rows P001–P466 in loop/evidence/parity-inventory.md. Decision: code behaviour is the parity reference where README differs.
- Core merged (89f6edf → merge on rust/t3-loop). Orchestrator check: cargo test -p yappr-core all pass (29 grouped + 1 opt-in python_compat pass: Python↔Rust settings/dictionary/history/usage/3 WinVault accounts, captured Claude/OpenAI bodies equal). Mutation check bites (4 failures). 162/178 Python cases covered at core level; 16 need app integration (learn watcher, google summary/open-link, recovery journeys) → phase 2.
- Platform merged (027a35d). Orchestrator: tests pass, hotkey mutation bites, bar screenshots match Python. Live desktop journeys deferred to integration.
- App integration builder started on rust/t3-loop-app (from core+platform merge): app.rs/api/meetings + remaining Python tests, with a thin STT/TTS trait seam to plug the engines in later.
- STT merged (ba51024): 25/25 dictation clips and 67/67 meeting segments identical to onnx-asr incl. timestamps; Rust load 3.1 s vs 4.5 s, peak private 867 vs 1429 MiB, post-unload WS 37 vs 94 MiB; meeting p95 48 s vs 42 s under 83–100 % machine load → re-measure quiet.
- TTS merged (ed70b3e): int8 + af_heart kept (fp16/fp32 cost ~400 MiB vs ~190 MiB ready → would break RAM gate). Naturalness via phrase-aware chunking, number/date/money normalisation, differentiated pauses, edge trimming + 3 ms fades. Ready memory 184/191 MiB vs 231/226; WER 0.55 % vs 1.45 %. Gap gate failed for both under contention → re-measure. Samples preserved at C:/Users/<user>/Documents/Projects/Yappr-t3-loop-samples (114 MB, outside git).
- Update merged (266332f) but sent back: production logic in worker.ps1 (PowerShell) and only 3/37 updater tests ported → rework on rust/t3-loop-update2 (task …5acf045c-58be-4b13-9ebc-f4d8822afb4b). Attempt 1 of the update piece failed review.
- ORT unified (6abc07b): one shared rc.15 environment for STT+TTS; concurrent inference OK; STT unload frees ~655 MiB; TTS cancel 11–22 ms.
- Mutation checks (orchestrator): stt fix_spacing currency rule disabled → tests::spacing FAILED; tts site_name www-strip removed → test_urls_become_site_names FAILED; restored → 47 pass.
- App integration merged (682f59d → 0d05c05). Workspace tests all pass. Fixture journeys (welcome, pages via WebView, dictation hold/hands-free/re-paste into Notepad, fake meeting + summary + re-summary + crash recovery) passed; inventory: 41 rows marked, 394 pending, 31 pending-engine. Gaps: real engines not wired, updater not wired, ~40 Python app-level cases (window_api 26, meeting 8, recovery 5, startup 5, app_meeting 2) not fully ported.
- Environment risk: other arms drive the same interactive desktop (keyboard input reached our Notepad, focus stolen). Desktop journeys need retries + outcome checks; record interference rather than treat as app failure.
- app2 builder started (real engines, full test port + test-map, inventory journeys).
- Update rework merged (846b44c): updater/helper logic in Rust (worker.rs); PowerShell only to run packaging/build.ps1 for the main channel's source build (build tooling, as accepted). Orchestrator: cargo test -p yappr update:: 34 pass + 1 ignored (run separately by builder); test-map loop/evidence/update/test-map.md covers all 37 Python cases. Remaining: wire Host (tray, busy signals, selfcheck) into runtime after app2.
- Bench harness merged (f3008b5): tools/bench + LOG_CONTRACT.md; provisional Python baseline (cold start 1.20 s med, warm 1.50 s, release-to-paste 1.34 s single, meeting chunk 74 s med under load, finalization 15.8 s, meeting peak WS 1,487 MiB / private 1,310 MiB, window WS 680 MiB, 90-min meeting completed, peak 1,526 MiB). Machine load 72–100 % from other arms; competing hotkey hosts (other arms also use ctrl+shift test chord and Ctrl+Alt+X) blocked dictation/read-aloud trials.
- Decision: our journeys/bench use YAPPR_TEST_CHORD=alt+win (no other arm likely uses it); read-aloud A/B triggers both apps the same way and records interference. Perf gates judged on interleaved A/B with load recorded; if the machine never gets quiet, report that limitation in the handoff instead of claiming absolute numbers.
- app2 merged (0ac422b → ce3ac30): real engines wired; test-map 198 Python functions → 197 mapped + 1 n/a; cargo test --workspace 124 pass. Inventory: 297 pass, 158 pending (32 updater/install), 8 fail, 3 blocked (live Google sign-in: owner account).
- Fail triage (orchestrator):
  - P053/P054 (separate hook process, its stdout protocol): internal architecture, replaced by design (in-process hook thread) → n/a-by-design. P055 (hook restarted within ~1 s if it dies) is user-facing resilience → needs a Rust equivalent (hook watchdog/reinstall if Windows drops the hook or the thread dies).
  - P165 voices read from HF .bin instead of the tts_voices.npz cache: internal, same voices → pass-by-design.
  - P247 Rust type-checks settings with per-field fallback (Python kept wrong-typed values): accepted, provided valid existing files load identically (ints for floats etc.) — verify.
  - P292 version text: embed git describe at build (main-channel/source builds) else package version → fix.
  - P332 mic list names differ from Python's "<name>, MME" strings → upgrade would lose the saved mic choice → fix (same strings, resolve saved value).
  - P451 read-aloud: one 60 ms gap at 1×, 2× round-trip mismatch (under load) → investigate/fix.
  - Dictation during meeting took 17.48 s release→ready (under load, cause unknown) → investigate vs Python.
- app3 builder started (triage fixes, updater wiring, packaged-app parity).
