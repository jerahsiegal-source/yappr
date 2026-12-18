# Review round 1

Review the whole change from base `f8eef60` to the commit named in your task. Read `~/.claude/skills/t3-loop/references/reviewer-brief.md` first: it sets your checks and the output format (VERDICT, SCORE, findings with file:line and a smallest fix).

## Context
- `INTENT.md` is the contract. It is untracked, so read it at `C:/Users/<user>/Documents/Projects/Yappr-t3-loop/INTENT.md` (use your own home folder name).
- Status: `loop/done.json`, `loop/now.md`, `loop/progress.md`.
- Proof: `loop/evidence/acceptance-matrix.md`, `loop/evidence/parity-inventory.md` and the folders they link to.
- Code: `crates/{core,stt,tts,app}`, `packaging/`, `install.ps1`, `.github/`, the kept Python upgrade bridge in `yappr/`. The baseline app is readable with `git show f8eef60:<path>`.

## Already known to be open (do not spend time rediscovering)
- The final paired benchmark (D5, D6) has not run. Windows on this PC has almost no free RAM until it is restarted (`loop/evidence/bench/machine-memory.md`).
- No clean Windows PC, live Google sign-in or owner listening decision yet. The open inventory rows are in `loop/evidence/app5/open.txt`.
- Say so if any of these is described more favourably than the evidence supports.

## Where a second look is worth most
- Data safety: profile and credential handling, clipboard restore, meeting audio deletion and crash recovery, update, upgrade and rollback.
- Behaviour that differs from the Python baseline without being logged as a difference.
- Inventory rows marked pass whose evidence does not show what the row says. Sample at least 25 rows across areas, weighted to installed ones.
- Privacy: what leaves the machine, what is logged, the loopback servers and their access checks.
- Concurrency: hotkeys, paste queue, speech model unload, read-aloud pause, stop and interrupt (`crates/tts/src/wasapi.rs` changed last).
- Tests: baseline cases lost in the port (`loop/evidence/test-map.md`), or tests that cannot fail.

## Limits
- Review only. No edits, commits, pushes, or other agents.
- Do not look at any other experiment's branches, worktrees, pull requests or conversations. Diff only `f8eef60..<commit>`. Never search across all refs.
- The PC is short of memory. Do not build, run the full test suite, start the app, or drive the desktop. Full check output for the current code is in `loop/evidence/orchestrator-775dcb7/`. Read code and use small read-only commands, and start as few programs as you can: each one leaks a little memory until the PC restarts.
- Never touch the owner's live profile, credentials, running Yappr or Wispr Flow.
- Do not print personal data in your report.

Put your whole report in your final message.
