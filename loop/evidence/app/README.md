# Windows app integration

Branch `rust/t3-loop-app` started at `e821f0c` on `rust/t3-loop`. Python reference is `f8eef60`. The Windows release build at `00a564d` has SHA-256 `3d4bf11c2fa8c4ee27e73b2c04c79d71523b60824956bdb6a400d0b0abf04e3b`.

## Reproduce

Run in the workspace root on an interactive Windows desktop. The probe opens a disposable Notepad file, sends keyboard input and uses the clipboard. Leave focus on its windows during the test. The Python interpreter is only a test driver. It needs psutil, numpy, soundfile and Pillow.

```powershell
$env:YAPPR_DATA_DIR = Join-Path $PWD "target\scratch-app"
$env:YAPPR_TEST_CHORD = "ctrl+shift"
cargo test -p yappr
cargo clippy -p yappr -- -D warnings
cargo build --release -p yappr
$env:YAPPR_DATA_DIR = Join-Path $PWD ("target\probe-" + [guid]::NewGuid())
python crates/app/examples/app_probe.py
```

The 28 library tests passed with zero failures and zero ignored. See [test output](tests.txt). Clippy and the release build succeeded. Cargo reported unused manifest dependencies for the two engines. This checkout deliberately leaves wiring those crates to the integrator. Regenerate the workspace lockfile with Cargo during integration for the new app references to chrono and regex.

## Evidence scope

- [Probe log](probe.txt) contains multiple attempts in order, including the initial failed paste. The first harness used a Python pipe client. Later runs use the actual WebView bridge and wait for each page. The desktop was under concurrent load. These runs provide no performance comparisons.
- [Welcome](welcome.png), [Today](today.png), [My words](words.png), [Settings](settings.png) and [Notes](notes.png) are foreground captures from the earlier 22:02 probe. The release probe at 22:12 verified the pages through WebView, duplicate startup, calendar re-summary and recovery. See [startup log](yappr.log) and [re-summary](resummarized.md).
- [Hold log](hold.log) and [history](history.jsonl) retain the 22:02 Notepad pass. The full 22:12 run timed out acquiring Notepad focus. A separate release run with `--pad` at 22:15 recorded both successful automatic pastes and three copies in the file, but unrelated keystrokes also reached the file. The subsequent focus switch timed out. The obstructed Notepad screenshot is excluded. Repeat on an uncontended desktop. Focus-loss behavior has unit coverage only.
- Dictation used a synthetic WAV and the literal fixture transcript “This is a test.” The alternate chord, keyboard hook, microphone fixture playback, ordered workers, rules cleanup, clipboard and Notepad are real. The first run failed both automatic pastes because publishing clipboard formats could advance the sequence on close. After the correction, hold and hands-free both recorded pasted=true. Re-paste produced a third copy. The probe compared Unicode clipboard text in memory after each operation. The isolated clipboard test covers binary data and privacy markers.
- Both meeting tracks used identical fixture audio. The [transcript](meeting/transcript.md) retains only Others after echo removal. The local [fake service log](llm.jsonl) records JSON text requests for the [summary](meeting/summary.md), re-summary and recovery. A second recording was terminated without stopping capture, then [recovered](recovered/transcript.md) on a new process launch. The test checks for the removal of the completed audio directory.

## Integration boundary and gaps

The shared store, tray, child window and workers run in Rust. Replace the fixture construction in `runtime::run` with the engine adapters before shipping. `runtime::run_with` accepts the store and shared Speech and Reader implementations. A nonempty fixture transcript is accepted only with a custom data directory. Without adapters or that fixture the speech calls fail. Reader fixture playback has no sound, timing or naturalness evidence. The production reader still needs its error and statistics logging callbacks.

The manual update entry currently logs a request. The updater builder must connect the manual and automatic paths, busy and idle gates, and helper lifecycle. Settings displays the package version. Real devices, multi-chunk performance, live Google authorization, UI Automation edits and Undo, calendar card interaction, real startup registration and all unmarked inventory journeys remain unverified. The regression suite groups related cases and does not yet replace every Python assertion. Scratch mode uses a profile-specific credential service and a scratch notes default. Startup migration tests use a separate, randomly named registry key. No live migration was exercised.
