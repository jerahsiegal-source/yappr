# Now

- Brief: INTENT.md (worktree root). Base f8eef60 (main). Branch rust/claude-work-loop.
- Phase: build. Items: D1/D2 e2e (helper running), D7 upgrade e2e (running bg), then D5/D6 bench on a quiet machine.
- Done since last card: crash fix (UI re-entry), ORT single env, YAPPR_TEST_CREDENTIALS, bridge shortcut guard,
  start-with-Windows adoption, yappr/ -> bridge package, README. All with fail-before/pass-after evidence.
- Running: tools/e2e_upgrade.py (scratch up1, exe copy in scratchpad/bin) -> loop/evidence/d7/upgrade-from-python.txt.
  Then run it with --bad (rollback).
- Helpers running: e2e journeys a23e8034b3bebdf2d (uses target/app/release/yappr.exe: don't rebuild while it runs;
  copy exe instead), ASR a62b22e8a027b9b15, TTS+A/B aa55e8c6c189d6b11, inventory aa3a47100420893dc.
  Bench harness done (tools/bench, uncommitted; smoke contended). Core done.
- TODO later: CHANGELOG 0.2.0 lines (after numbers), README "Resource use" with measured Rust numbers,
  regenerate THIRD-PARTY-NOTICES.md at the end, commit ASR/TTS crates + .gitignore exception for
  crates/yappr-asr/tests/data (SAPI clips), Rust->Rust update e2e (busy deferral, rollback, channels, manual check),
  release packaging dry run, bench on quiet machine (use ctrl+alt chord), 90-min meeting.
- Regression: `cargo test --workspace -- --test-threads=1` (YAPPR_TEST_CHORD=ctrl+shift) + `python -m pytest tests`.
- Gotchas: cargo at ~/.cargo/bin; CARGO_TARGET_DIR=$PWD/target/app. Disk ~3 GB free (shared machine; once hit 0).
  Never touch owner's Yappr (PID 15940), its Run entry/shortcut, Wispr Flow, other experiments' processes.
  Test instances: YAPPR_TEST_CHORD=ctrl+alt, YAPPR_TEST_CREDENTIALS=..., own YAPPR_DATA_DIR, APPDATA temp for installs.
