# now
- Brief: C:/Users/<user>/Documents/Projects/Yappr-t3-loop/INTENT.md
- Base: main f8eef60 · Branch: rust/t3-loop (worktree C:/Users/<user>/Documents/Projects/Yappr-t3-loop)
- Phase: build. No Done item passes yet (0/10).
- Merged and re-checked: core, platform, stt, tts, shared ORT, app, updater rework, bench harness, app2, app3. Merged, check running: docs, app4 (7d55639).
- Last: 158 tests, clippy, package, scratch install and selfcheck pass; official ORT 1.32.0 gives transcripts identical to Python.
- Agents running: none.
- Next: scratchpad verify.sh output in loop/evidence/orchestrator-app4/; settle 158 pending rows (loop/evidence/app4/open.txt) with an Astra builder (app5); no leftover processes; paired bench alone for D5/D6; regenerate voice samples; acceptance matrix + run report; review round 1 (terra, gemini, opus).
- Regression check: cargo test --workspace --no-fail-fast, clippy --workspace --all-targets -D warnings, release build. Run as one sequence (shared build lock), -j 4 to 6, about 15 min.
- Gotchas: about 3 GB RAM free; builders can leak app windows (check ownership by YAPPR_DATA_DIR, close only ours); a commit changes the embedded version and forces a rebuild, so do not commit mid-run; Cargo.lock dirty blocks merges; YAPPR_TEST_CHORD=alt+win; never touch the owner's profile, Yappr or Wispr Flow.
