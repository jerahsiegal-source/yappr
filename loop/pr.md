# Migrate Yappr for Windows to Rust and keep existing profiles

## Changes

- Move dictation, meeting capture and recovery, read-aloud, calendars, settings and Windows integration into Rust. Keep Skip, the existing web UI and local CPU speech.
- Share ONNX Runtime across speech engines. Adjust Kokoro phrase boundaries, pauses and number pronunciation while retaining eight voices.
- Package a versioned Windows x64 app with a stable launcher, release and source updates, busy-session deferral and rollback. Keep the Python upgrade bridge and development tools.
- Preserve the profile and Credential Manager layout. Replace mapped application tests with Rust checks and retain three Python-specific pip tests.

## Verification

Code at 9625fe4: 241 Rust tests pass, none fail, five are ignored (hardware, disposable-folder and comparison tests; one of them, the speaker test, passes when run separately). The update helper's test, the three kept Python bridge tests, Clippy with warnings denied, the secret scan, the package build, an install without Python on PATH, the self-check and the import audit also pass ([output](evidence/orchestrator-final/)).

[Final journeys](evidence/final/README.md) on the installed package cover a fresh install, the upgrade from Python, updates with rollback, dictation, read-aloud in all eight voices, and meeting notes with recovery.

[Paired benchmark](evidence/bench/paired/README.md) against the Python app on one PC: RAM is lower in every state (idle 189 against 273 MiB, window open 543 against 717, 90-minute meeting peak 1,307 against 1,552). Medians for start, dictation, read-aloud and meetings are better or no worse, with two rows flagged: stopping read-aloud at 2.0x after a fixed delay (7 ms Python, 17 ms Rust; equal when measured at varied positions) and the slowest of 10 meeting finishes (1.9 and 2.1 s). The 90-minute meetings were fed in at 20x speed, two pairs, too few for a statistical verdict. The benchmark ran on 1e9c1dc; the later commit changes no timed path except the final close of a meeting track.

437 of 466 [parity rows](evidence/parity-inventory.md) pass. The [acceptance matrix](evidence/acceptance-matrix.md) says what each result proves and on which build.

The first Windows CI run found two failures. One was a test that did not accept short temp folder names. The other was a real crash: Windows could unload the audio DLL while the audio library still used it. Both are fixed ([with and without the fix](evidence/fixes5/red-green.txt)), and 242 Rust tests now pass here and on GitHub. The journeys and benchmark above ran before this fix.

## Open before release

- The secret scan reads every branch in the repository and fails on files that are not in this one. [The same scan on this branch alone](evidence/final/secret-scan.txt) finds nothing.
- A live Google sign-in and disconnect (5 parity rows) and an install on a clean Windows PC.
- 22 parity rows that need real hardware or a disposable PC, such as changing headset during a call.
- The owner's [listening choice](evidence/tts/samples.md) for the new voice.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
