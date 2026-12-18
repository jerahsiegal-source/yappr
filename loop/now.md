# Now

- Brief: INTENT.md (worktree root). Base f8eef60 (main). Branch rust/claude-work-loop.
- Phase: build. Code complete; working through evidence: D7 upgrade rerun, D2 parity mapping, then D3/D5/D6 on a quiet machine.
- Last done: a76aabe bridge no longer lingers (running-<nonce> marker), fail-before/pass-after saved. App 41 tests, bridge 13.
- Running: tools/e2e_upgrade.py (scratchpad/up3) -> loop/evidence/d7/upgrade-from-python.txt; expect RESULT: PASS. Then --bad.
- Parity: loop/parity/{A,B,C,D}.md = 590 baseline behaviours (python ref, python test, manual check). Reviewers write
  loop/parity/{A,B,C,D}-mapped.md (rust code, rust test, e2e evidence, verdict). Then: fix GAPs, merge to loop/parity-inventory.md.
- Next: fresh install via install.ps1 -FromZip (temp folder, APPDATA temp); real-exe Rust->Rust update; rerun read-aloud
  (dictation chord alt+shift) and back-to-back; bench A/B (tools/bench/compare.py, chord ctrl+alt); 90-min meeting;
  CHANGELOG, README "Resource use", THIRD-PARTY-NOTICES --check; reviewer; handoff; run report; push + draft PR.
- Regression: `cargo test --workspace -- --test-threads=1` (YAPPR_TEST_CHORD=ctrl+shift, YAPPR_TEST_PYTHON) + `python -m pytest tests`.
- Gotchas: cargo at ~/.cargo/bin; CARGO_TARGET_DIR=$PWD/target/app; `--bin yappr` skips the stub example (run `-p yappr` whole).
  mv/cp can restore an old mtime and cargo won't rebuild: touch. Disk ~8 GB free, shared. Machine 60-100% CPU from other runs.
  Never touch owner's Yappr (PID 15940), its Run entry/shortcut, Wispr Flow, other experiments' processes.
  Test instances: own YAPPR_DATA_DIR, YAPPR_TEST_CREDENTIALS, YAPPR_FAKE_MIC, chord ctrl+alt (driven) or win+shift (not driven).
