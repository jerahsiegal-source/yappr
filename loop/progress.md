# Progress (append-only log)

Run: Claude work-loop arm (Claude Code, model claude-opus-5-5, skill `work-loop`). Started 2026-12-17T20:49:42-05:00.
Brief: ./INTENT.md (copied unchanged from the owner's checkout, untracked there). Base: `main` @ f8eef6011d798e5ab5ae55c688e68a4df790b0a6.
Branch: `rust/claude-work-loop` in its own worktree `%USERPROFILE%\Documents\Projects\Yappr-claude-work-loop`.
Isolation: other experiment branches/worktrees exist on this machine (e.g. `rust/gpt-no-skill`); never opened.

## Setup
- 20:50 Rust toolchain was not installed: installed rustup (stable 1.100.1, user-level, MSVC host). VS Build Tools 2022 (MSVC 14.44, SDK 10.0.26100) already present.
- Spike: `ort` 2.0.0-rc.15 (static ONNX Runtime) loads the Parakeet int8 encoder/decoder from the HF cache. OK.
- Baseline Python suite at f8eef60: 350 passed in 210 s (loop/evidence/baseline-pytest.txt).
- Machine: i7-12650H (16 threads), 31.7 GB RAM, Windows 11 Home 26300. The owner's live Python Yappr is running (pythonw, ~178 MB); other python processes present (other runs/tools). Perf comparisons are interleaved A/B so shared load hits both.

### Size guesses (files / lines of Rust)
- D1 complete Rust app: ~5 crates, ~40 files, ~12-15k lines. The bulk of the work.
- D2 parity inventory + journeys: inventory doc ~300 rows + e2e scripts ~1.5k lines.
- D3 read-aloud parity: tts crate ~1.5k lines + e2e read script.
- D4 more natural speech: G2P (lexicon) + chunking ~1-2k lines + sample generator.
- D5 performance: bench harness ~800 lines, long runs (90-min meeting).
- D6 RAM: measurement tool ~200 lines.
- D7 install/upgrade: install.ps1 rewrite, updater+helper ~1k lines, legacy Python bridge ~150 lines, e2e update.
- D8 ship: CI workflows, docs, changelog, licenses.
- D9 acceptance matrix doc. D10 run report.

### Helpers
- core helper (opus): port platform-independent modules + their tests into yappr-core. Separate crate, no shared files.
- asr helper (opus): yappr-asr (Parakeet TDT + Silero) matching onnx-asr numerics; checked against Python output.
- tts helper (opus): yappr-tts (Kokoro + G2P + Reader) parity first, then naturalness work with A/B samples.
- win helper (opus): yappr-win platform layer (hook, clipboard, UIA, capture, credentials, system).
- I own: workspace, contracts (docs/rust-architecture.md), app crate (bar, tray, window, API, wiring), updater/installer, integration, benchmarks, evidence.

## Decisions
- One exe, threads instead of the hotkey helper process: Rust has no GIL, so a dedicated hook thread can't be starved by inference. Saves a whole process.
- Keep the window as a separate process (`yappr.exe --window`) only while open, like Python: WebView2's process tree never sits in idle RAM.
- ONNX Runtime linked statically through `ort` (no DLL to ship). Same model files as Python (HF cache reused when present, so upgrades download nothing).
- Keep file formats byte-compatible with Python (settings/dictionary/history/usage/meetings/update state).
- Meeting audio chunks: written as streaming 16-bit WAV (flat memory, crash-tolerant), legacy FLAC chunks still recovered.

## Found, not fixed

## Blocked

## Log
