# Now

- Brief: INTENT.md (worktree root). Base f8eef60 (main). Branch rust/claude-work-loop.
- Phase: build. Code complete; collecting evidence.
- Last done: draft PR #15 open (CI: scan + tests). Journeys actions 20/20 and app 15/15 pass; context 11/13 (calendar part was the
  script reading too early, fixed, rerun needed). All 23 parity GAP rows have verdicts (loop/parity/fixed.py).
- Running: scratchpad/j.sh app context dictation cancel_b2b read window_meeting first_run recovery (waits for other experiments' Yappr).
- Next: rerun `context`; tools/e2e_upgrade.py <dir> <exe> --bad (rollback); fresh install via install.ps1 -FromZip;
  bench on a quiet machine: tools/bench/compare.py --test-dir scratchpad/inputs --meeting call (then --meeting long = 90.8 min);
  README "Resource use"; merge parity into loop/parity-inventory.md; reviewer; handoff; run report (D10); final PR text.
- Never run tools/scan_history.py without --staged locally: it reads all branches, including other experiments'. CI does it.
- Regression: `cargo test --workspace -- --test-threads=1` (YAPPR_TEST_CHORD=ctrl+shift, YAPPR_TEST_PYTHON) + `python -m pytest tests`.
- Gotchas: cargo at ~/.cargo/bin; CARGO_TARGET_DIR=$PWD/target/app; `--bin yappr` skips the stub example (run `-p yappr` whole).
  mv/cp can restore an old mtime and cargo won't rebuild: touch. Disk ~8 GB free, shared. Machine 60-100% CPU from other runs.
  Never touch owner's Yappr (PID 15940), its Run entry/shortcut, Wispr Flow, other experiments' processes.
  Test instances: own YAPPR_DATA_DIR, YAPPR_TEST_CREDENTIALS, YAPPR_FAKE_MIC, chord ctrl+alt (driven) or win+shift (not driven).
