# Now
- Brief: ./INTENT.md | base main@f8eef60 | branch rust/claude-work-loop (worktree ../Yappr-claude-work-loop)
- Phase: build
- Current: app crate (crates/yappr). Done: window process + pipe, bar/prompt/tray UI (ui.rs), logging, models, updater, update helper, selfcheck. 12 tests pass.
- Next: api.rs + app.rs wiring (needs core storage/cleanup/meeting_text, asr, tts, win), meeting session, legacy Python bridge, install.ps1, CI; then integration + evidence.
- Helpers running (background, opus): core, asr, tts, win, calendar, google. They own their crates; I commit only my paths until they report.
- Regression check: `CARGO_TARGET_DIR=target/app cargo test -p yappr` now; `cargo test --workspace` once helpers finish.
- Gotchas: cargo at ~/.cargo/bin. Test instances: YAPPR_DATA_DIR + YAPPR_TEST_CHORD=ctrl+shift (owner's live Python Yappr and Wispr Flow use Ctrl+Win; never quit either). Scratchpad junction workspaces get wiped; build in the real workspace.
