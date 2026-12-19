# Rules for every builder on this run (read first)

You are a builder on one arm of a controlled experiment: migrating the Windows app Yappr from Python to Rust. The contract is `INTENT.md` at the root of the branch `rust/t3-loop` (read it fully). The orchestrator (Claude Opus 5.5) integrates and verifies your work; your report is a claim it will re-check.

Isolation (hard rules):
- Use only: the baseline commit f8eef60 (the Python app, for reference) and branch `rust/t3-loop` plus the branch you are told to create. NEVER look at, diff, search, fetch or copy from any other branch or folder, in particular `rust/claude-work-loop`, `rust/gpt-work-loop`, `rust/gpt-no-skill`, `rust/claude-no-skill` or folders `Yappr-claude-work-loop`, `Yappr-gpt-*`. Do not inspect other git worktrees.
- Do not start subagents.
- Never use the owner's live profile: always set YAPPR_DATA_DIR to a scratch folder for anything you run, and never read/write `%LOCALAPPDATA%\Yappr` or real Credential Manager entries named Yappr/Murmur (use a test service name).
- Never quit or disable Wispr Flow (it shares Ctrl+Win). Use YAPPR_TEST_CHORD=ctrl+shift for hotkey tests.
- No new network endpoints beyond the baseline's (configured LLM endpoint, calendar, Google OAuth/Calendar, Hugging Face model download, GitHub for updates). No telemetry.
- Do not push, open PRs, merge to main or publish releases.

Environment:
- Rust: `export PATH="$HOME/.cargo/bin:$PATH"` (stable 1.100.1 msvc; VS 2022 BuildTools installed). Windows 11, 16 threads, 32 GB RAM. Other heavy jobs run on this machine at the same time.
- Baseline Python for reference runs: `C:/Users/<user>/Documents/Projects/Voice-to-text/.venv/Scripts/python.exe` with `PYTHONPATH=<a checkout of f8eef60>` (e.g. `git worktree add <scratch>/base f8eef60` inside your own scratch area, or `git show f8eef60:<path>`).
- Models already downloaded in the Hugging Face cache `~/.cache/huggingface/hub`: `models--istupakov--parakeet-tdt-0.6b-v2-onnx`, `models--istupakov--silero-vad-onnx`, `models--onnx-community--Kokoro-82M-v1.0-ONNX`, `models--hexgrad--Kokoro-82M`. Read them from there (same layout the Python app uses: snapshots/<rev>/...) and download from Hugging Face only when missing, so upgrading users don't re-download.

Quality bar:
- Behaviour must match the Python baseline exactly unless the brief says otherwise; read the Python module and its tests (tests/test_*.py) before writing the Rust one. Port the behavioural tests you cover to Rust (`#[test]`), keeping their intent and assertions; a test you port must fail if the behaviour it checks is broken.
- Lean on memory and CPU: no busy-waiting, no big always-loaded buffers, release what isn't needed. RAM and speed are gated against the Python app.
- `cargo build --release`, `cargo test` and `cargo clippy -- -D warnings` for your crates must pass. Commit in small, sensible commits on your branch with messages ending in `Co-Authored-By: GPT-6.3 Astra <<noreply address>>`.
- Report at the end: branch + final commit, what is done, the exact commands you ran with their key output (tests, measurements), what is not done or uncertain, and any decision you made with one-line reasons.
