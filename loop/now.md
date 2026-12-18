# Now

- Brief: INTENT.md (worktree root). Base f8eef60 (main). Branch rust/claude-work-loop. Draft PR #15.
- Phase: build. Code complete; collecting evidence on the final engine layout (onnxruntime.dll next to the exe, pushed ccb594b).
- Running: all journeys on scratchpad/bin, then `update` with scratchpad/upd/a -> b (all1.log, upd1.log). CI: Tests + Clean install on ccb594b.
- Last result: b_handsfree FAILED once (app says pasted, test window empty). Cause unknown; run.py now records the window in front. Repeat it.
- Next: 1) repeat `dictation`; run the new `edges` journey (r); new unit tests (clipboard set fails, reader pause/replace), shown failing without the code.
  2) e2e_upgrade.py <dir> <exe>, then --bad. 3) whole-app bench again on the final exe (nothing else running), incl. stop latency; then 90-min meeting.
  4) parity: loop/parity/app_evidence.py lists rows still unproven; merge into loop/parity-inventory.md. 5) README "Resource use".
  6) acceptance matrix, reviewer (opus, max 3 rounds), handoff, run report, PR text, unwatch PR.
- Never run tools/scan_history.py without --staged locally. Push only with /tmp/push.sh (scans own commits first).
- Regression: `cargo test --release --locked --workspace -- --test-threads=1` (YAPPR_TEST_CHORD=alt+shift, YAPPR_TEST_PYTHON) + `pytest tests`.
- Gotchas: CARGO_TARGET_DIR=$PWD/target/app; tests and journeys share the real clipboard and keyboard: never at the same time.
  Never touch the owner's Yappr (PID 15940), its Run entry/shortcut, Wispr Flow, other experiments' processes.
