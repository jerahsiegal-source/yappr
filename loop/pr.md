# Migrate Yappr for Windows to Rust and keep existing profiles

## Changes

- Move dictation, meeting capture and recovery, read-aloud, calendars, settings and Windows integration into Rust. Keep Skip, the existing web UI and local CPU speech.
- Share ONNX Runtime across speech engines. Adjust Kokoro phrase boundaries, pauses and number pronunciation while retaining eight voices.
- Package a versioned Windows x64 app with a stable launcher, release and source updates, busy-session deferral and rollback. Keep the Python upgrade bridge and development tools.
- Preserve the profile and Credential Manager layout. Replace mapped application tests with Rust checks and retain three Python-specific pip tests.

## Verification so far

On c9ba49b: 197 Rust tests pass, none fail and five are ignored (hardware, disposable-folder and comparison tests; the speaker test passes when run separately). The three kept Python bridge tests, Clippy with warnings denied, the secret scan, the package build, an install without Python on PATH, the self-check and the import audit also pass ([output](evidence/orchestrator-fixes1/)). The [acceptance matrix](evidence/acceptance-matrix.md) lists what each result proves.

Installed probes ([app4](evidence/app4/README.md), [app5](evidence/app5/README.md)) exercised the versioned executable with isolated profiles, synthetic inputs and a local AI stand-in. [Bridge results](evidence/update/bridge-proof.log) cover the old helper. See the [regression map](evidence/test-map.md), [updater map](evidence/update/test-map.md) and [parity inventory](evidence/parity-inventory.md) for coverage and evidence types.

## Open before release

- Repeat Windows CI, security checks, packaging and clean-machine install, upgrade and rollback against the final revision. Verify the shipped runtime and native prerequisites.
- Fix the 17 parity rows that differ and settle the 99 that are not shown yet ([inventory](evidence/parity-inventory.md)), including live Google sign-in and disconnect.
- Repeat [paired benchmarks](evidence/bench/README.md) without competing workloads. Earlier runs suffered desktop interference and memory pressure from leftover baseline processes. Performance and memory gates remain open.
- Verify sustained normal and maximum-speed playback without gaps and complete the owner's [matched listening review](evidence/tts/README.md).

🤖 Generated with [Claude Code](https://claude.com/claude-code)
