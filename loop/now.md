# now
- Brief: C:/Users/<user>/Documents/Projects/Yappr-t3-loop/INTENT.md
- Base: main f8eef60 · Branch: rust/t3-loop (worktree C:/Users/<user>/Documents/Projects/Yappr-t3-loop)
- Phase: build. No Done item passes yet (0/10).
- Merged and re-checked: everything through app4 and docs (bc315ca: 167 tests pass; package/install/selfcheck/imports pass on the same code).
- Last: branch history cleaned for the secret scan (map in loop/evidence/commit-map.txt; never push rust/t3-loop-unscrubbed).
- Agents running (codex/gpt-6.3-astra medium): app5 rust/t3-loop-app5 (brief loop/briefs/app5.md), task id in progress.md.
- Next: merge and re-check app5; no leftover processes; paired bench alone for D5/D6 and README TODO(bench); regenerate voice samples; acceptance matrix + run report; review round 1 (terra, gemini, opus).
- Regression check: cargo test --workspace --no-fail-fast, clippy --workspace --all-targets -D warnings, release build. Run as one sequence (shared build lock), -j 4 to 6, about 15 min.
- Gotchas: about 3 GB RAM free; builders can leak app windows (check ownership by YAPPR_DATA_DIR, close only ours); a commit changes the embedded version and forces a rebuild, so do not commit mid-run; Cargo.lock dirty blocks merges; YAPPR_TEST_CHORD=alt+win; never touch the owner's profile, Yappr or Wispr Flow.

- Secret scan: only f8eef60..rust/t3-loop (scan_history.py without --staged reads other arms' branches).
