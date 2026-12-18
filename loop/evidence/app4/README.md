# App4 installed acceptance

The starting revision was 9965946 on top of the t3-loop arm. The original Python baseline was f8eef60. This checkout had no local edits at the branch switch. The machine was shared Windows 11 x64 with MSVC 14.44 and Rust 1.100.1. Initial available RAM was 3,183,848 KiB and free disk was about 1.6 GB. NTFS compression was enabled on this checkout's build output to avoid filling the disk.

## Reproduction

Use Windows PowerShell in this checkout. All mutable app state goes to scratch. For the real keyboard test use an interactive desktop where Alt+Win is free.

~~~powershell
$env:PATH="$HOME\.cargo\bin;$env:PATH"
$env:CARGO_BUILD_JOBS=4
$env:CARGO_INCREMENTAL=0
$env:CARGO_PROFILE_DEV_DEBUG=0
$env:RUST_TEST_THREADS=4
$env:YAPPR_TEST_CHORD='alt+win'
$env:YAPPR_DATA_DIR="$PWD\target\scratch"
$env:YAPPR_RUN_FILE="$PWD\target\run"
$env:YAPPR_START_MENU="$PWD\target\menu"
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
$env:YAPPR_WATCH_SECONDS=600
cargo test -p yappr --lib hotkeys::watchdog_recovery -- --ignored --exact --nocapture
powershell -NoProfile -ExecutionPolicy Bypass -File packaging/build.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools/app3_install.ps1
$dir="$PWD\target\install\versions\$(Get-Content target/install/current.txt)"
powershell -NoProfile -ExecutionPolicy Bypass -File packaging/check-imports.ps1 -Directory $dir -Speech "$PWD\target\install\espeak-ng.dll"
New-Item -Type Directory -Force target/base
git archive -o target/base.tar f8eef60 yappr
tar -xf target/base.tar -C target/base
Add-Type -AssemblyName System.Speech
$s=New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
    $s.SetOutputToWaveFile("$PWD/target/speech.wav")
    $s.Speak("Please send the report today.")
} finally { $s.Dispose() }
$py="$HOME\Documents\Projects\Voice-to-text\.venv\Scripts\python.exe"
& $py tools/app4_probe.py --fixture
~~~

The probe uses the baseline interpreter for UI automation and WASAPI loopback. The installed executable reads synthetic WAVs instead of capturing private conversations. A text-only local HTTP stand-in handles AI calls. The Python comparison additionally redirects its keyring, profile and Run key. A supervising Windows Job Object contains the probe, mock service, host, WebView and descendants before the first app launch. Its process list is queried after termination, including on failed trials.

## Runtime dependencies

The launcher is statically linked because it runs outside the version directory. The updater now starts the helper in the retained previous version, beside the same DLLs as the running application. The build checks each image with MSVC dumpbin against an explicit inbox list and the version-local DLLs. The developer PC's system-wide redistributable is never counted as a local dependency. A directory containing only the VS redistributable msvcp140.dll failed with "Unresolved import VCRUNTIME140.dll in msvcp140.dll". The installed-folder audit is evidence for loader resolution on this machine. It cannot substitute for a fresh Windows image.

The archived package SHA-256 was 7CBB4D78977455F17170D047B395222C87712A3E22DF0D38E9EE56AFBEEFE37B. Its installed host SHA-256 was 0D3316C5AFB44781ABC0DE0326BA3E9E4F67C1F8CB7DBB9C9906B8A716B27F3E. The compiled version string is 2e871b9. The extraction and COM allowlist changes were in the build working tree and committed in 1dfa04b. Later Rust additions are test-only. The root launcher's hash matched the version's launcher.exe. The installed host returned zero for --selfcheck. See imports.txt for the dependency edges and modules.txt for the running host after the voice samples. Windows loaded third-party Nahimic audio components from ProgramData. These are not imports of the package. ORT, eSpeak and all four CRT files resolved inside the private installation. The root launcher must have no local imports. It runs outside the version folder.

An initial full SDK extraction exhausted disk space. Selective ZIP extraction now reads the two runtime DLLs and their notices directly. A subsequent audit rejected combase.dll until it was included in the Windows system list. The release compiled, the native ZIP was built and the installer ran with no Python on PATH. The machine already had cached model snapshots. Fresh downloads and a machine without a system redistributable were not tested.

## Keyboard hook

The 100 ms state reconciliation timer was already necessary for missed releases. A modifier that Windows reports down on two consecutive checks after a fresh transition, without a matching callback or pending synthetic repair, now triggers replacement. The replacement starts before the previous hook is removed. Confirmed held presses are reconciled. A dead worker restarts separately. No recovery keystrokes are injected by the production monitor.

The interactive test installed the real hook once over 600 idle seconds. A forced unhook followed by a held Alt took 129.7 ms to recover. A worker quit took 261.0 ms. Both yielded one start and one stop and no extra event. The later two-second repeat measured 230 and 261 ms. The installed --keys run entered the expected string exactly once, observed no reinstallation, cancelled a short tap, pasted once on normal release, once on hands-free stop and once on delayed repaste. It observed 0.469 s from release to the expected field content including polling.

The detection interval starts at evidence of loss. Silent removal during complete inactivity is invisible. A tap entirely between checks during an outage can be missed. The test did not establish delivery of arbitrary short taps during total hook loss. The default Ctrl+Win chord and interaction with other users' shortcuts were deliberately left alone.

## Installed audio and meeting results

Every host journey used a separate scratch profile. Trial parameters, CPU percentage, available memory in MiB, output measurements and host log excerpts are in probe.txt. CPU during playback is the system average since the preceding sample. Log times are local. Job membership and exits, including failed runs, are in jobs.txt. Paths use a placeholder for the Windows user name. Fixture copies of transcript.md and summary.md have a fixture- prefix in this directory.

- --read selected 756 characters, checked the pre-existing Unicode clipboard value after selection capture without logging it, paused, increased speed to 1.4, resumed and interrupted playback with dictation. See selection.log.
- --during matched the exact practice field while recording a meeting, then completed a transcript. See during.log, during.jsonl, during.md, both.txt and said.txt.
- --fixture verified the pending view, exact two-track synthetic transcript after duplicate suppression, summary rewrite and link filtering, then killed the host mid-meeting and started it again with the same scratch profile. The recovered state and transcript are in recovered/.
- --voices played all eight persisted choices through the default output and observed nonzero 48 kHz WASAPI loopback for each. RMS ranged from 0.213 to 0.316. After 65.047 seconds idle, the 2x sample started in 0.261 s with no gaps. This measures audibility on a shared output, not voice identity or ten-minute warming.

### P451

| Trial | CPU during (%) | Free MiB after | First audio (s) | Gaps | Underflows |
|---|---:|---:|---:|---:|---:|
| Installed 107 chars 1x | 43.0 | 2112 | 0.515 | 0 | 0 |
| Installed 107 chars 2x | 46.2 | 1895 | 0.230 | 0 | 0 |
| Installed 107 chars 2x | 50.7 | 1230 | 0.246 | 0 | 0 |
| Installed selection 755 cleaned chars 2x | 34.2 | 1870 | 0.807 | 0 | 0 |
| Installed after idle 107 chars 2x | 32.1 | 1107 | 0.261 | 0 | 0 |
| Python 107 chars 1x | 53.1 | 1706 | 0.610 | 0 | 0 |
| Python 107 chars 2x | 78.2 | 1449 | 0.343 | 0 | 0 |
| Python 107 chars 2x | 100.0 | 1428 | 0.797 | 1 (0.03 s) | 0 |

Synthesis kept ahead across eight chunks of the installed long selection. The first audio was 7 ms over the approximate 0.8 s high end. Both long Python attempts logged the shortcut or attempted selection, but neither reported a successful copy before timeout. Only the short trials are paired. CPU conditions differed. These trials establish no causal explanation for earlier gaps and give no guarantee under saturation.

## Regression sensitivity

checks.txt includes intentionally failing runs as well as green runs. The initial control restored unconditional installation on timer ticks and the watchdog counted 18 installations instead of one. The six-test mutation run changed the startup budget from 5 to 15 seconds, shortened the mic toast, omitted watcher cancellation, shortened device retry from 30 to 20 seconds, changed clipboard attempts from 50 to 49 and removed a terminal exclusion. All six checks failed. The first clean run caught a test-string encoding error, corrected with Rust Unicode escapes. The next run passed all six.

~~~powershell
cargo test -p yappr --lib -- startup_errors capture_failures_and_recovery reconnect_deadlines clipboard_failures terminal_copy context_and_announcements
cargo test -p yappr --lib -- reader_failure_toasts watchdog_requires_a_fresh_sustained_miss
$env:BASE_PYTHON=$py
$env:PYTHONPATH="$PWD\target\base"
cargo test --workspace --lib llm::tests::python_compat -- --ignored --exact --nocapture
~~~

Two more negative controls forced a single missed sample to count as loss and changed a reader failure message. Both tests failed, then passed with the original behavior restored. The final workspace run passed 165 tests with three ignored, excluding nested process output. The interactive watchdog and Python compatibility tests passed separately. The ignored daily build was not run. Clippy with warnings denied passed. The commit hook rejected an isolated index containing a synthetic WAV path.

## Installed trials

For the extended fixture repeat the SAPI generation above with target/extra.wav and the sentence "The team will review the budget and discuss the calendar for our next planning meeting on Friday." For the workspace checks with local libraries, set ORT_DYLIB_PATH to the version directory's onnxruntime.dll and ESPEAK_DIR to target/install. The probe clears these overrides before launching the installed app.

Repeat one invocation at a time with the same interpreter and tools/app4_probe.py. jobs.txt lists the argument combinations, process IDs, exits, failed assertions, updater output and final membership. probe.txt records the other measurements. Each trial used a new profile. The clipboard checks compare restored Unicode content. Synthetic meeting tracks were identical. The selection trial read the selected text, paused, resumed, and yielded to dictation. During a separate recording the dictation appeared in the target field while the meeting continued. Killing the recording host and reopening its profile produced recovered notes. All eight voice trials had nonzero loopback RMS. The endpoint mixes system playback, so RMS cannot establish speaker identity by itself. Only aggregate audio measurements are retained here.

### Failure journal

- The long Python selection attempts timed out. See the playback table above.
- A history fixture suppressed onboarding. The separate retention trial then passed. In the page walk, checking hidden raw text with innerText failed. Subsequent runs timed out entering Settings. The updated check expands the disclosure and reads textContent.
- The WebView did not expose editable text to UI Automation. A native edit trial then timed out before paste. The retry learned Reporte from report and undid the change. The first extended trial recognized two of four repeated sentences. Two distinct sentences then produced an AI response but paste timed out. The final trial waited for released modifiers and pasted successfully. These observations do not establish why the earlier attempts failed.
- The first failure-path trial left WebView descendants at the inner cleanup check. The supervising job terminated them and the retry passed. Posting mouse messages did not select the tray command. Operating the owned popup at its checked location succeeded.
- The first update driver stalled waiting for a meeting after open-window deferral. Its verified driver PID was stopped and the supervising job cleared the remaining processes. The separate lost-launch test verified a second attempt after rollback.
- The first two memory probes timed out at the meeting RPC. The first credential probe completed wizard save but stalled in Settings and again during RPC cleanup. The path-derived scratch service was checked independently and the synthetic credential removed. The supervisor now checks this service after job cleanup even if the UI hangs.
- Some source lines in failed tracebacks changed as the probes were refined. Earlier voice probes used transient WAV files for loopback. The current driver computes levels in memory. No private recording is part of this evidence.

## Final accounting

The isolated history retry verified expanded original text, the copy payload and toast. Credential retry passed both wizard and Settings checks and confirmed removal twice. Meeting private bytes rose from 201,908,224 to 897,019,904 across the idle sweep and fell to 207,929,344 after finishing. Both normal and below-normal priority were observed, ending at normal. The full updater retry passed, including a deliberately hung target, a crash, a failed self-check, deferral and manual notifications. channels.txt covers a scratch activation with no shortcut or launch, default releases, explicit main, preservation on omission, off and releases.

There were 43 supervised trials, 28 clean exits, 14 failed exits and one manually stopped driver. All 43 jobs returned an empty process list after cleanup. The final checkout-specific process query matched zero processes. See processes.txt. Scratch audio inputs were removed after the trials.

| Evidence type | Passing | Other | Total |
|---|---:|---:|---:|
| Installed | 215 | 48 | 263 |
| App-run | 0 | 0 | 0 |
| Unit | 86 | 105 | 191 |
| Source | 0 | 0 | 0 |
| No current check | 0 | 12 | 12 |
| All | 301 | 165 | 466 |

The evidence column identifies the available check, including partial attempts. A dash means there is no applicable current check. There are 158 pending, five blocked for live Google consent and two retired helper rows. See [every unresolved row and its reason](open.txt). Unit evidence includes isolated integrations and controlled fault injection. The installed suite does not establish full release acceptance. A pristine PC, real microphone/device changes, live Google, longer performance runs and the remaining interactions still need independent verification.
