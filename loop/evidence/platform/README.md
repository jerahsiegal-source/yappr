# Windows platform evidence

Run on Windows 11, 17 December 2026. The implementation started at 8c4e0b2 and the release binary was verified at 702c7e3. The parent branch had advanced to c829585 when work began. Only the assigned platform branch was used. All application runs used a scratch YAPPR_DATA_DIR and Ctrl+Shift as the test chord.

Run the commands in [the demo guide](../../../crates/app/examples/README.md). The library is ready for application wiring. The executable handles the window child only.

| Check | Result |
| --- | --- |
| cargo test -p yappr | 18 passed, none failed or ignored. The clipboard test launches an isolated child on a noninteractive station. |
| cargo clippy -p yappr -- -D warnings | Passed. Cargo separately warns about the three unused workspace dependencies in the original skeleton. |
| cargo build --release -p yappr | Passed. Binary SHA-256 66B5E21785670074358737BD109A36A68F90A03D80952E31279A6C52527CC6C7. |
| platform pipe with the baseline Python 3.12 interpreter | Python AF_PIPE interoperability passed. The Rust tests also rejected a wrong key and a private method. |
| platform capture with YAPPR_FAKE_MEETING | Two ten-second sine fixtures, 440 and 880 Hz. Python soundfile decoded 160000 samples per FLAC at 16000 Hz with the respective dominant peaks. |
| platform mic with YAPPR_FAKE_MIC | Ten-second 440 Hz WAV, RMS 0.14142 followed by silence, 161600 samples including one trailing silence block. |
| WebView2 fixture process | [Rendered text](pages.txt) from Today, Notes, My words, Settings and the welcome overlay. These probes used the demo before the test driver gained atomic output writes. |
| 60 s release idle, bar plus tray and hook | [Raw sample](idle.json). 0.0% at psutil precision, working set 13795328 bytes, private 2519040 bytes. Overall CPU 91.6%. This is a single observation under load, unsuitable for comparison. |

## Bar captures

Python f8eef60 on the left and Rust on the right. The two widths and heights matched for every state at the tested 96 DPI. GDI rounding, edges, badge resampling and animated phases differ. The processing capture was retaken after an overlapping bar obscured it. The executable used for these captures and the idle sample predates the last clipboard and window test-driver edits. Bar code was unchanged.

| State | Size in pixels |
| --- | --- |
| [Idle](idle.png) | 241 × 44 |
| [Listening](listening.png) | 284 × 44 |
| [Hands-free](handsfree.png) | 371 × 44 |
| [Processing](processing.png) | 178 × 44 |
| [Meeting](meeting.png) | 321 × 44 |
| [Countdown](countdown.png) | 273 × 44 |

## Remaining checks

Live Notepad input and selection, hotkey conflicts, physical microphone and speaker loopback, device changes, live password and Chromium controls, correction learning, registry migration, startup, tray clicks, multiple displays and higher DPI need integrated desktop verification. The UIA tests cover privacy and scope decisions, not a full provider tree. The meeting prompt card and app-level queued dictation behavior are outside these demos. Registry writes and capture of real conversation audio were not exercised.
