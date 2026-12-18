# Windows platform checks

Run from the workspace root in PowerShell with a disposable data directory.
Keep Wispr Flow running and use the alternate chord.

```powershell
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_DATA_DIR = Join-Path $env:TEMP ("platform-" + [guid]::NewGuid())
$env:YAPPR_TEST_CHORD = "ctrl+shift"
New-Item -ItemType Directory -Path $env:YAPPR_DATA_DIR
cargo test -p yappr
cargo clippy -p yappr -- -D warnings
cargo build --release -p yappr --bin yappr --example platform
$demo = Resolve-Path target/release/examples/platform.exe
& $demo hotkeys
```

Press Enter to finish the hotkey demo. Each mode below is an argument to the same executable.

| Mode | Behavior |
| --- | --- |
| `paste` | Focus a disposable Notepad document within four seconds. Sends test text and compares clipboard snapshots after restoration. |
| `copy` | Focus Notepad with text selected within four seconds. Prints the character count and compares clipboard snapshots. |
| `mic` | Records ten seconds in memory and prints RMS and sample count. Set YAPPR_FAKE_MIC to a 16 kHz WAV for a fixture. |
| `capture` | Records ten seconds of mic and default render loopback to the scratch audio folder. For fixtures set YAPPR_FAKE_MEETING to a folder containing mic.wav and sys.wav at 16 kHz. Use a fresh folder for each run. |
| `bar` | Cycles through idle, listening, hands-free, processing, meeting and countdown. |
| `tray` | Shows a balloon and prints actions until Quit Yappr. |
| `idle` | Runs the hook, bar and tray for 75 seconds. |
| `window today` | Opens the actual WebView2 UI in a child with fixture responses. Also accepts notes, words, settings and welcome. |
| `pipe <python.exe>` | Starts the Rust server and uses the supplied Python interpreter as an independent multiprocessing client. |

The optional proof harnesses require the baseline interpreter with Pillow and psutil. Production code has no Python runtime dependency.
Set $py to the baseline interpreter path.

```powershell
$base = Join-Path $env:YAPPR_DATA_DIR base
New-Item -ItemType Directory -Path $base
git archive --format=tar -o "$base.tar" f8eef60 yappr
tar -xf "$base.tar" -C $base
& $py crates/app/examples/evidence.py bars
& $py crates/app/examples/evidence.py idle
$env:YAPPR_DEMO = $demo
& $py crates/app/examples/pages.py
```

Each combined PNG has Python on the left and Rust on the right. Capture on an unobstructed desktop. An overlapping topmost window can spoil a screenshot. Supply a state name after bars to retake a single Rust capture.

## Integration

The app library exports plain modules. The binary only handles the window child pending integration. Keep the Hook, Bar, Instance and Server handles alive for the app lifetime. Consume bar actions on the application thread, persist Moved and Visible in settings, and forward the current meeting and reading flags. The hook delivers string events off its message loop. Pass the original foreground handle with each queued dictation, and use None only for explicit re-paste. Supply the hook to copy_selection to preserve physically held modifiers.

Call screen_read only with screen context enabled. Its closure extracts terms before sending them back. Start Watcher only when learning is enabled and paste succeeded. Its first callback checks for the pasted span. Return false to stop. Later callbacks supply settled text for the core learner.

Meeting::start takes the audio subdirectory and chunk length in seconds (300 in production). Queue transcription on MeetingEvent::Chunk, which arrives only after both files close. Keep callbacks brief. MicRecorder::stop returns the unsubmitted tail, and full_audio remains available after stopping.

Provide a method allowlist in Server::start's dispatch callback. It receives a method and JSON-compatible arguments. Server::spawn_window passes connection information through the child environment. Route --window before the single-instance check. The screenshot, idle and page probes use the isolated demo with fixture data. They do not establish full application parity.
