# Now
- Brief: ./INTENT.md | base main@f8eef60 | branch rust/claude-work-loop (worktree ../Yappr-claude-work-loop)
- Phase: setup -> build
- Current: workspace skeleton + contracts written; spawning 4 helpers (core, asr, tts, win); I build the app crate.
- Last: baseline pytest 350 passed (loop/evidence/baseline-pytest.txt)
- Next: spawn helpers; then app crate (bar/tray/window/api), then integration.
- Helpers running: none yet
- Regression check: `cargo test --workspace` (+ e2e scripts once they exist); full Python baseline suite only for reference.
- Gotchas: cargo is at ~/.cargo/bin (add to PATH). Python venv for baseline: ../Voice-to-text/.venv. The owner's live Yappr runs with Ctrl+Win and Wispr Flow too: use YAPPR_TEST_CHORD=ctrl+shift and YAPPR_DATA_DIR for any test instance; never quit either app.
