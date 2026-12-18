# Native engine journeys on Windows 11

The release host uses the real shared ONNX runtime, Parakeet and Kokoro. Only the audio inputs and AI endpoint are controlled. The WebView text captures come from the app's own test bridge. No desktop screenshots, audio, browser profile or clipboard contents are included.

## Reproduction

Run from this checkout in Windows PowerShell. The baseline virtual environment supplies native libraries and Python packages for the external test driver. It does not run the app. Allow exclusive use of the test chord and a quiet default speaker endpoint. Run one probe at a time. Each invocation makes a new isolated profile, generates 16 kHz input tracks from the speech fixture and starts a loopback-only fake AI endpoint.

```powershell
$env:PATH="$HOME/.cargo/bin;$env:PATH"
$env:YAPPR_TEST_CHORD='ctrl+shift'
$env:YAPPR_DATA_DIR="$PWD/target/scratch-app2"
$v='C:/Users/<user>/Documents/Projects/Voice-to-text/.venv'
$py="$v/Scripts/python.exe"
$lib="$v/Lib/site-packages"
$env:ORT_DYLIB_PATH="$lib/onnxruntime/capi/onnxruntime.dll"
$env:ESPEAK_DIR="$lib/espeakng_loader"
$env:PORTAUDIO_DLL="$lib/_sounddevice_data/portaudio-binaries/libportaudio64bit.dll"
$env:HF_HUB_OFFLINE='1'
$env:KOKORO="$HOME/.cache/huggingface/hub/models--onnx-community--Kokoro-82M-v1.0-ONNX/snapshots/1939ad2a8e416c0acfeecc08a694d14ef25f2231"
$env:PYTHONUTF8='1'
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release
& target/release/yappr.exe --selfcheck
Add-Type -AssemblyName System.Speech
$s=New-Object System.Speech.Synthesis.SpeechSynthesizer
$s.SetOutputToWaveFile("$PWD/target/speech.wav")
$s.Speak("Please send the report today.")
$s.Dispose()
foreach ($mode in @('--pages','--ui','--errors','--keys','--during','--read','--fast','')) {
    $env:YAPPR_DATA_DIR="$PWD/target/journey-$([guid]::NewGuid())"
    & $py crates/app/examples/real_probe.py $mode
    if ($LASTEXITCODE) { throw "Failed $mode" }
}
```

The test build used a local dev profile with debug info and incremental compilation off to fit available disk space. Release used the repository profile. Cargo output in test.txt, lint.txt, release.txt and compat.txt omits PowerShell stderr formatting and abbreviates the checkout path. Workspace totals are 124 passed, one ignored. The paste test runs itself on an isolated desktop, so its child prints a duplicate pass. The ignored cross-language credential test passed separately using disposable vault names and an archive of f8eef60 under target/base.

```powershell
$env:BASE_PYTHON=$py
$env:PYTHONPATH="$PWD/target/base"
cargo test -p yappr-core python_compat -- --ignored --nocapture
```

## Observations and scope

* probe.txt is an append-only driver transcript, including pilot attempts. The 285fc0? build produced the empty page captures, welcome steps, word editing and validation checks. The 8cb658? build at b28714d produced the normal and fast speaker runs, selection, recovery and provider UI checks. The dd16fb? build at c2ea6ae includes timestamp-first history output and was used for the final key and window-error probes. Full SHA-256 values appear in probe.txt.
* The default run records the WASAPI default speaker loopback while Hear sample plays. Both simulated meeting inputs replay this recording. The meeting transcript matches the sample at 1? after expanding Ctrl to Control. The duplicate track is suppressed. The driver then resummarizes with synthetic event metadata, kills the app mid-recording and starts it again. See meeting, resummarized.md, recovered, today.txt, notes.txt and llm.jsonl. All three requests were JSON text. No audio was attached. The same was true for the UI connection test and two summaries in ui.jsonl.
* The 2? run persisted Heart and speed 2.0. It recorded 232,800 loopback frames at 48 kHz with nonzero RMS. fast.log shows no reported gaps or device underflows. fast.md **does not match** the intended sentence. tempo.json shows a separate Parakeet decode after FFmpeg atempo factors 0.5, 0.7 and 1.0. Slower decoding recovered some words. This does not isolate the cause. The 1? run had a 60 ms gap. These checks do not establish sustained performance or listening quality.
* With the unload threshold set to 0.01 minutes, the process held 898,605,056 private bytes after 19 seconds in the meeting and 209,276,928 after finishing and waiting 17 seconds. Sampling during finish saw priority classes 32 and 16384, then 32. This is a functional pin and release check on a busy machine.
* selection.log records a 756-character selection, pause, speed change, resume and interruption by dictation. Only a Boolean clipboard text equality check was recorded. No late clipboard write, device unplug or system-wide network trace was tested.
* during.log, during.jsonl, during.md, both.txt and said.txt show dictation pasted while a meeting stayed active. This run under contention took 17.48 s from release to ready. No cause was established.
* The UI probe changed providers twice in onboarding and Settings, used a dummy typed key with the local service, started and stopped notes from Today, opened a collapsed transcript and rewrote its summary. See advanced.txt, active.txt and expanded.txt. errors.log records synthetic errors including a 500-character truncation. A missing page showed retry UI. A mutation observer measured a 2.21-second toast.
* Desktop interference affected early runs. A foreground lock prevented the first practice attempt. An early recovery probe timed out waiting for the WebView. Both were retried. Overlapping test windows on the final build also received one another's chord events, causing a cancelled hands-free start and a failed practice assertion. Those overlapping results were excluded from key acceptance and rerun sequentially. The deliberately injected error messages in errors.log are independent of keyboard activity.
* early-keys.log and early-keys.jsonl correspond to the successful 22:51 practice and hands-free run at b28714d. On c2ea6ae one retry reported a missed paste during 10.94 s of processing (missed.jsonl). A subsequent retry returned two pasted=true rows but failed exact combined practice text comparison (mismatch.jsonl). The final sequential retry at 23:12 passed both exact text checks (keys.log, keys.jsonl and the last entry in probe.txt). The driver compares text internally without collecting unexpected input.
* audit.txt compares the embedded web assets and cleanup prompt against f8eef60, checks ignored paths and confirms one map row per Python function. A named test may cover a group of cases or the native equivalent of a Python seam. The count alone does not establish exhaustive behavioral parity.
* Local OAuth server tests cover client discovery, browser hand-off URL, state, PKCE, token response, refresh, cancellation, source preference and revoke. No owner sign-in was attempted. The offline tests reused populated Hugging Face caches. Cold downloads and a freshly installed package remain unverified. The inventory lists outstanding differences, unverified journeys and deferred updater and benchmark work.
