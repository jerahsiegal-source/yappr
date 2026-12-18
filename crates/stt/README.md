# yappr-stt

The public Transcriber accepts mono f32 samples at 16 kHz. Use
`Transcriber::new(yappr_stt::MODEL, "int8", 4, 10.0)`. Clones share the same
sessions. Keep the guard from `background_priority()` alive during background
work. Pin and unpin around a meeting to prevent idle eviction. Unload waits
for a running inference to finish. The fair lock is released every 64 VAD frames and
after each decoded segment.

## Distribution

Use stable Rust 1.92+ for ort rc.15 (tested with the installed MSVC toolchain).
At packaging time unpack the official onnxruntime 1.32.0 cp312 Windows x64
CPU wheel as a ZIP. Run the following with the extracted folder as WheelRoot
and the shipping executable directory as Destination.

```powershell
./crates/stt/stage-runtime.ps1 -WheelRoot $unpacked -Destination $bin
```

The script checks the native library hash and copies only the DLL and notices.
Ship the Microsoft Visual C++ x64 runtime as an installer prerequisite.
There is no Python runtime dependency. For development ORT_DYLIB_PATH can
override the executable-relative DLL path. Telemetry is disabled.
The int8 model revisions are pinned in src/model.rs to the baseline cache.
Missing files stream from Hugging Face to a temporary file in that snapshot.
HF_HUB_OFFLINE=1 disables downloads. The sparse mel coefficients in src/mel.bin
come from MIT-licensed onnx-asr 0.12.0, as checked by tests/features.py.

## Reproduce from workspace root in PowerShell

Use the baseline venv for the reference and generation scripts only.
Microsoft David and Zira Desktop voices must be installed. The scripts use the
baseline meeting generator with an eight-minute request, then take 25 windows
and the first 300 seconds of the mixed recording. The full five-minute clip is
evaluated through the meeting API and the 25 shorter ones through dictation.

```powershell
$env:YAPPR_DATA_DIR="$pwd/target/scratch"
$env:PYTHONPATH="$pwd/target/base"
$env:HF_HUB_OFFLINE="1"
New-Item -ItemType Directory -Force target/base
git archive -o target/base.tar f8eef60 yappr tools/make_meeting.py
tar -xf target/base.tar -C target/base
$py="$venv/Scripts/python.exe"
& $py crates/stt/tests/corpus.py
& $py crates/stt/tests/features.py
cargo build --release -p yappr-stt --example compare
./crates/stt/stage-runtime.ps1 -WheelRoot "$venv/Lib/site-packages" -Destination target/release/examples
$env:ORT_DYLIB_PATH="$pwd/target/release/examples/onnxruntime.dll"
cargo test -p yappr-stt -- --nocapture
cargo clippy -p yappr-stt -- -D warnings
Remove-Item Env:ORT_DYLIB_PATH
& $py crates/stt/tests/bench.py
```

Each fresh process reports load plus warm-up, then elapsed seconds and output
for each clip. The first pair covers all clips. The next four pairs cover 5,
30, and 300 seconds. The meeting time includes VAD initialization. File reads
are outside the timers. Memory arrays contain working set, private bytes,
peak working set, and peak pagefile usage (Windows peak process commit), in
bytes. Peaks are process lifetime high-water marks. Machine CPU samples include
competing workloads. With five samples nearest-rank p95 equals the maximum.

## Shared runtime smoke test

Set KOKORO and ESPEAK_DIR as in the TTS README, use the cached int8 model,
and provide the absolute ORT_DYLIB_PATH or stage the DLL beside the example.
Run from the workspace root with YAPPR_DATA_DIR pointing to scratch.

    cargo run --release -p yappr-stt --example shared_runtime

This generates a local speech clip, checks overlapping transcription and
synthesis, and requires both working set and private bytes to fall on STT
unload. The final read uses the original Kokoro session. No audio device is used.
