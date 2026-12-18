# now
- Brief: C:/Users/<user>/Documents/Projects/Yappr-t3-loop/INTENT.md
- Base: main f8eef60 · Branch: rust/t3-loop (worktree C:/Users/<user>/Documents/Projects/Yappr-t3-loop)
- Phase: setup → build
- Current: phase 1 — 4 parallel crates (stt, tts, core, platform) with Astra
- Last: baseline pytest 349 pass / 1 flaky updater fail (load-dependent)
- Next: parity inventory (loop/evidence/parity-inventory.md) while builders run; then merge crates, phase 2 = app wiring + meeting + updater/installer
- Agents running (Astra, codex, branches from 8c4e0b2):
  - STT  rust/t3-loop-stt      task …f0e27fae-0b0c-4ef6-a365-722d498f6fb5
  - TTS  rust/t3-loop-tts      task …df660688-0273-4e21-9adf-405f12626c25
  - core rust/t3-loop-core     task …cc7d0482-c971-4ece-82dc-5d5d498082e6
  - plat rust/t3-loop-platform task …3f443e76-c352-427f-abb0-2be1bdb689bf
  - upd  rust/t3-loop-update   task …bf0960ed-c8f2-45f3-9e98-4524ee6b4e32
  - bench rust/t3-loop-bench   task …ea8c7c15-f991-4d29-9739-d7e5e831fd0e (harness + baseline numbers)
  - parity inventory: Claude opus subagent (Agent tool, background) → loop/evidence/parity-inventory.md
  (full ids: node:delegated-task:command%3Amcp%3Ac47f1fc6-c2c2-45e7-afc6-22f0347ae842%3Adelegate-task%3A<uuid>)
- Regression check: `cargo test --release` + `cargo clippy` in worktree (PATH needs $HOME/.cargo/bin); full: + packaged-app journeys
- Gotchas: other arms share this machine (perf = interleaved A/B, record load); Wispr Flow shares Ctrl+Win — use YAPPR_TEST_CHORD=ctrl+shift, never quit it; never use owner's live %LOCALAPPDATA%\Yappr — set YAPPR_DATA_DIR.
- Baseline python: C:/Users/<user>/Documents/Projects/Voice-to-text/.venv/Scripts/python.exe with PYTHONPATH=<baseline checkout>
