# Shared ONNX Runtime verification

Started from a clean rust/t3-loop at 5a03d20a39cc16f9b53c3444ae5fbf9615c38876.
The checked-in logs cover this change on Windows x64. CPU was saturated by
concurrent work. These are functional smoke measurements, not a comparison
against baseline performance.

From the checkout root, use the baseline venv for native libraries and
NumPy reference generation only. The Rust examples run directly. Use the
existing cached models and a clean target directory for the generated fixture.

```powershell
$env:YAPPR_DATA_DIR="$PWD/target/ort-scratch"
$env:HF_HUB_OFFLINE="1"
$env:ORT_DYLIB_PATH="$venv/Lib/site-packages/onnxruntime/capi/onnxruntime.dll"
$env:ESPEAK_DIR="$venv/Lib/site-packages/espeakng_loader"
$env:KOKORO="$HOME/.cache/huggingface/hub/models--onnx-community--Kokoro-82M-v1.0-ONNX/snapshots/1939ad2a8e416c0acfeecc08a694d14ef25f2231"
$py="$venv/Scripts/python.exe"
& $py -c "import pathlib,numpy as np; p=pathlib.Path('target/corpus/005.f32'); p.parent.mkdir(exist_ok=True); np.random.default_rng(1).normal(0,0.1,80000).astype('<f4').tofile(p) if not p.exists() else None"
& $py crates/stt/tests/features.py
cargo test -p yappr-stt -p yappr-tts
cargo clippy --workspace -- -D warnings
cargo build --release
cargo build --release -p yappr-stt -p yappr-tts --examples
./target/release/examples/shared_runtime.exe
1..3 | ForEach-Object { ./target/release/examples/read_bench.exe voices }
```

The NumPy parity test used seeded noise. The concurrency test used a separate
Kokoro-generated clip and no playback device. The runtime DLL matched the
SHA-256 in crates/stt/stage-runtime.ps1. Tests exercised the absolute override.
Kokoro retains its default allocator and spinning settings and six threads.
Only the environment is global so unloading the model releases STT sessions.
