# STT evidence

Run on Windows 11 x64, 16 logical CPUs, rustc 1.100.1 MSVC. Clean start at
8c4e0b2 on rust/t3-loop. Python source exported from f8eef60. Baseline venv
with NumPy 2.5.5, onnx-asr 0.12.0, ONNX Runtime 1.32.0. Native release code
40490f013a79b20a83936526ca50cc84454cbaed. SHA-256 of compare.exe
B7E6EA87F731D3AE2D2BEF93C59335F6277C51D77D50669E905FDC202C2F118E.
See crates/stt/README.md for commands, input generation and measurement definitions.

- cargo build --release -p yappr-stt and cargo build --release -p yappr-stt --example compare passed.
- cargo test -p yappr-stt -- --nocapture passed 12 tests, including real model and feature checks. Maximum absolute error 7.153e-7 on 005.
- cargo clippy -p yappr-stt -- -D warnings passed. Cargo separately warns about the unused root workspace.package.rust-version.
- Baseline Python ran crates/stt/tests/bench.py with locally staged runtime and offline model cache. The JSON files contain raw times and output. All 25 dictations matched. All 67 segments matched including exact floating-point timestamps across all ten processes.
- Final measured median / nearest-rank p95 in seconds, five processes per implementation.

| Work | Python | Rust |
| --- | --- | --- |
| Load and warm | 4.485 / 6.977 | 3.128 / 4.489 |
| 5 s | 0.677 / 0.923 | 0.596 / 0.717 |
| 30 s | 5.006 / 8.681 | 4.526 / 7.329 |
| 300 s meeting | 30.207 / 41.898 | 29.520 / 48.388 |

Median working set / private committed MiB at peak was 945.0 / 1428.5
for Python and 879.6 / 866.5 for Rust. After unload it was 93.8 / 576.3
and 37.2 / 22.5 respectively. Rust began at 4.3 / 0.7. Unload releases
model memory, with runtime and allocator overhead remaining.

Machine CPU utilization during runs was 83.5–100%. The last Rust process
ran at 99.1% machine load and had the slowest meeting. The median improved
for all workloads. Meeting p95 was worse. No uncontended performance claim
is possible from these samples. Rerun on an idle machine before acceptance.
A fresh installation, uncached download and live concurrent microphone
journey were not exercised. Synthetic voices only.

The initial directory retains the earlier five pairs for transparency.
That binary (SHA-256 F3217C67A0A872B1D1C714589C91651FDDDED4E90A512FC9183A5CC6FDFCEEF3)
predates the Clippy adjustments and VAD lock changes. After the initial
Windows executable path error the first Python result was reused with
--resume. The final series ran from scratch.
