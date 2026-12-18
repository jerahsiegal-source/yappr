# Installed Windows app verification

The probe uses an isolated profile for every trial, Alt+Win for dictation, synthetic speech and a loopback-only mock text service. It runs the actual versioned executable under the install directory. WASAPI playback and WebView2 are real. Microphone and meeting fixtures substitute input samples. The Run value and Start Menu are redirected to scratch paths. No owner profile or Google account is needed. No binaries, speech recordings or WebView caches are included here.

## What the checks establish

* [checks.txt](checks.txt) contains filtered command output. The mutations shortened the MME match by one unit, dropped read_speed on load, removed recording from the updater gate and delayed hook renewal to 90 seconds. Each corresponding test failed. The unmodified watchdog test deliberately unhooked and exited the message loop, then received Alt+Win start and stop after each fault. This simulates removal, it does not intentionally block the system hook for LowLevelHooksTimeout. Production renews an overlapping hook every 750-850 ms and restarts a terminated worker after 250 ms. Desktop scheduling can extend those intervals.
* The checked-in Python settings fixture is the baseline Store output. The regression also checks legacy, unrecognized, corrupt and wrongly typed values. The full suite passed 158 tests with three ignored (the nested clipboard child result is counted only once). Clippy passed with warnings denied. Watchdog is run separately because it injects real keys.
* The installer ran from a local release feed with Python absent from PATH, a cached model set and the normal eSpeak installer. The first installed trial found that PortAudio appends " - Input" to the system mapper. On the corrected installation, the complete MME list compared equal to Python, including the trailing space in the Intel name. The matching test uses the full endpoint and the truncated saved string. Two physical microphones with identical first 31 UTF-16 code units cannot be disambiguated by a Python setting that stores only that prefix.
* [probe.txt](probe.txt) is a chronological log including rejected trials. The installed Settings probe compares both devices, checks the version, toggles startup via the stable launcher, changes the microphone, bar and automatic updates, and manually checks the off channel. The version came from git describe at build time. The version fallback is the Cargo package version.
* The inventory identifies static checks explicitly or by function name. These establish implementation paths. They do not imply that every error was induced or every native control clicked. The existing app2 evidence remains attached to its original rows. The bench owns numeric-only performance rows. Google account work remains owner-only.

## Reproduction

Use the f8eef60 baseline interpreter and a source export at target/base. Make target/speech.wav with the same "Please send the report today" fixture used by app2. Set YAPPR_TEST_CHORD=alt+win and a new YAPPR_DATA_DIR for each run. The test-only Run, menu, feed and native DLL environment must be isolated. Set PYTHONPATH to the baseline export for the comparisons. Clear native DLL overrides when exercising an installed package.

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p yappr --lib hotkeys::watchdog_recovery -- --ignored --exact --nocapture
powershell.exe -NoProfile -ExecutionPolicy Bypass -File packaging/build.ps1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/app3_install.ps1
$env:YAPPR_RUN_FILE = "$PWD\target\run"
$env:YAPPR_START_MENU = "$PWD\target\menu"
$env:YAPPR_EXE = "$PWD\target\install\versions\$(Get-Content target/install/current.txt)\yappr.exe"
& $py crates/app/examples/real_probe.py --settings
powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/e2e_update_main.ps1 -Installed "$PWD\target\install"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/e2e_update_rust.ps1 -InstalledPython $py
& $py tools/e2e_bridge.py "$PWD\target\bridge3" --installed
```

Other probe modes are --pages, --ui, --errors, --keys, --read, --fast, --during and no argument. For paired trials use --during --measure and --compare, alternating with the same flags plus --baseline. The latter runs the original Python app with a null keyring and redirected profile. A gap in the reader's queue is measured separately from a Windows device underflow. The loopback transcription checks what a second recognition pass understood, not the words supplied to synthesis.

## Interference and retries

The desktop was shared. An overlapping forced-unhook trial produced a spurious short dictation during the first pages run. Later logs show unrelated read and start/stop hotkeys even with this probe paused, including at 00:17:43 and 00:18:28 in the daily updater. The first daily host received a start/stop before the fake microphone was configured. It was stopped and restarted with a silence fixture. The driver now always sets a scratch fake microphone. No material from that input is included. Other rejected trials include lost focus, a WebView driver permission race, audio-open timeouts and a transient Google mock timeout during compilation. The final workspace test run passed. The probe joins consecutive speaker lines before comparison because a synthesis pause may split a correct sentence pair across two timestamps. It still checks all words.

## Updates

[updates.txt](updates.txt) has the observed state changes. Release packages were supplied by file URL and the main branch by a disposable upstream, never a live publish. The main test uses the installed app, its own scheduler, a temporary source repository and the worktree Cargo cache. After the first test host was stopped and relaunched with fake input it built the target, fast-forwarded the test checkout and restarted with the expected revision. Git race and rollback cases also run in the workspace suite.

The first release test copy lacked the install-root eSpeak DLL, which caused a real self-check rollback. It was corrected. An early driver tried JavaScript before the page was ready. The current driver waits for the bridge. The release test then deferred an automatic install with an open window, waited for the meeting and transcription to end after a manual check, installed 0.3.0, verified result consumption, turned automatic updates off and checked manually. The test uses the real app with a deliberately missing DLL for the failed self-check and minimal intentionally crashing or hanging target executables for startup faults. Both healthy and restored hosts are the installed Yappr executable.

In update6 the hang rolled the pointer back and persisted the failure, but the restored app failed to appear. I launched the restored copy manually at 00:32:49 to verify result consumption. The helper now checks the instance mutex and retries the launcher once if it exited and the restored app is absent after 15 seconds. The --drop-relaunch mode in tools/app3_update.py deliberately drops the first rollback launch. In update-red the same deliberate fault on installed f7bfbd6 restored the pointer but timed out after 100 seconds without another app start. In update7 the new helper recovered and the old host displayed the failure automatically. The normal launcher is forwarded on the second attempt.

The bridge ran the f8eef60 helper with a copied virtual environment, synthetic data, a unique disposable Credential Manager service and a real release archive. Its first package deliberately lacked ONNX Runtime. It rolled back to Python, then upgraded to Rust with intact profile files and launcher entries. The restored Python process runs its self-check in place of opening the production tray. The test removes the temporary key.

## Native UI

Package 6 was built from 5c5b6db. Its archive SHA-256 starts with 3E9B4AE8 and the versioned executable with 39CD715F. The install6 section of checks.txt gives the complete hashes in that order. Earlier installed versions had the same UI but could refresh Today before meeting startup completed. The 890989a UI run timed out waiting for "Taking notes now". On 5c5b6db the command waits for the capture transition. The retry at 00:57 passed provider changes, the mock key test, start and stop, collapsed and expanded transcript and summary rewrite. The 00:59 settings retry passed MME enumeration, version, Run, bar, automatic updates and manual check.

Rejected runs include an unexpected 28-character selection where the probe selected 756, three early process exits around 00:55 under memory pressure, and a 00:54 speaker-open failure. The installed executable also passed --selfcheck separately. The workspace retries included a clipboard snapshot exceeding the 150 ms budget (suite5) and a linker failure while the prior executable was still open (suite6). The clipboard test passed on suite7 with four test threads.

Windows rejected some hook renewals around 01:00 and 01:01. A failed replacement leaves the prior hook in place. The cause was not established. At 01:00 the read probe timed out waiting for the WebView driver, and at 01:02 the meeting toggle RPC timed out. The 01:05 probe stopped responding before it sent the sample command. The host logged start/stop at 01:06:04 and again at 01:06:44 without a chord from the probe. I ended that scratch process tree at 01:09. The --fixture option uses the input recording directly for the recovery journey, with its own expected sentence. It cannot establish speaker parity.

The --tray driver starts with a local calendar event, checks the no-activate style on both the bar and the calendar card and posts a mouse-up to the card's Take notes button. It verifies the resulting meeting title, that the card goes away, and that the meeting finishes. It posts the tray left-click callback to the bar window and checks that a minimized WebView is restored and a closed one is reopened. This exercises the real window handlers, not Explorer's notification-area hit testing.

## Audio and scheduling

**Installed acceptance is incomplete.** The 01:09 --fixture retry created a meeting directory but the start RPC did not finish within 90 seconds. At 01:12 both --during and --read exited before the driver could find the window. The latter trial reported zero MiB available. The latest installed attempts do not establish selection playback with clipboard restoration, the exact practice-box paste during a meeting, or the full crash/relaunch journey. Existing app2 results for these paths are historical evidence. The app3 --ui trial did verify normal meeting completion, transcript expansion and resummarization. Recovery unit tests passed. The row counts include source and earlier app2 evidence and should not be interpreted as 453 successful installed journeys.

The same input WAV is used for both sides of the meeting and for the practice box. In the original trials Python logged 0.83, 0.42 and 0.92 seconds from release to ready. Rust logged 14.76 seconds, of which 14.73 were STT, and 1.39 seconds on a retry. The tests started near CPU saturation. The first chunk is normally 300 seconds long. There was no earlier full meeting chunk in these short trials. These data do not establish that a meeting segment was holding the recognition lock for 17 seconds.

The process now returns to normal priority during foreground recognition even when one or more meeting tasks have lowered it. The nested_priority test checks priority before, during and after overlap. Segment boundaries already release the model fairly. The post-change trials at 00:27, 00:29 and 00:45 logged Rust 0.21 s on 2.3 seconds of input, Python 5.69 s on 2.9 seconds and Rust 0.27 s on 2.9 seconds. The intervening Rust window startup failed. In the last trial the window driver timed out after recognition. The Python run at 00:13 had an extra hotkey start and cannot be paired. These numbers describe readiness only. They do not establish matched paste latency or a controlled non-regression result.

The playback probe obtains 48 kHz samples from the default WASAPI loopback, averages channels, resamples to 16 kHz and plays that capture through the meeting fixture. Two Python trials decoded the expected words at 1x. At 2x Parakeet misrecognized the Python voice even with zero gaps and no device underflows. The installed app also misrecognized 2x. That round-trip failure alone does not demonstrate missing synthesized words.

The event-driven Rust render thread now runs at above-normal priority. A reader gap means there were no samples ready from synthesis. A device underflow means the Windows audio buffer drained. The two counters are independent. In the 00:31 Rust trial the queue was empty for 2.35 s at 1x and 0.86 s at 2x with no device underflows. The 00:47 Python trial had zero gaps at both speeds. The following Rust trial began at 99.2% CPU with 13 MiB available. First synthesis alone took 3.976 and 7.704 s, with 9.03 and 4.32 s of queue gaps and one device underflow at 2x. Increasing render priority cannot supply audio that has not finished synthesizing. The earlier Python run at 23:41 also had a 0.92 s queue gap. P451 stays open pending comparable, unloaded results.
