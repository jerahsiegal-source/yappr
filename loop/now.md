# now
- Brief: C:/Users/<user>/Documents/Projects/Yappr-t3-loop/INTENT.md
- Base: main f8eef60 · Branch: rust/t3-loop (worktree C:/Users/<user>/Documents/Projects/Yappr-t3-loop)
- Phase: setup → build
- Current: core + platform merged & verified; stt, tts, update, bench still building; app integration started
- Last: baseline pytest 349 pass / 1 flaky updater fail (load-dependent)
- Next: merge stt/tts/update/bench as they finish (verify + mutation check each); plug stt/tts into app seam; then packaged-app journeys
- Agents running (Astra, codex, branches from 8c4e0b2):
  - STT  rust/t3-loop-stt      task …f0e27fae-0b0c-4ef6-a365-722d498f6fb5
  - TTS  rust/t3-loop-tts      task …df660688-0273-4e21-9adf-405f12626c25
  - app  rust/t3-loop-app      task node:delegated-task:command%3Amcp%3Adf42a218-3bb0-45ea-89c2-7ef0e0879e6d%3Adelegate-task%3Acb4302e3-54aa-41f5-9f98-2b0b8295e74b (integration: app/api/meetings)
  - upd  rust/t3-loop-update   task …bf0960ed-c8f2-45f3-9e98-4524ee6b4e32
  - bench rust/t3-loop-bench   task …ea8c7c15-f991-4d29-9739-d7e5e831fd0e (harness + baseline numbers)
  (full ids: node:delegated-task:command%3Amcp%3Ac47f1fc6-c2c2-45e7-afc6-22f0347ae842%3Adelegate-task%3A<uuid>)
- Regression check: `cargo test --release` + `cargo clippy` in worktree (PATH needs $HOME/.cargo/bin); full: + packaged-app journeys
- Gotchas: other arms share this machine (perf = interleaved A/B, record load); Wispr Flow shares Ctrl+Win — use YAPPR_TEST_CHORD=ctrl+shift, never quit it; never use owner's live %LOCALAPPDATA%\Yappr — set YAPPR_DATA_DIR.
- Baseline python: C:/Users/<user>/Documents/Projects/Voice-to-text/.venv/Scripts/python.exe with PYTHONPATH=<baseline checkout>
