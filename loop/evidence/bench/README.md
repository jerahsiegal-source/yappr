# Python baseline evidence

**Provisional, incomplete.** These are measurements from the shared Windows
machine, not a comparison or a release verdict. Other CPU ranged from 72.58%
to 99.29% across retained runs. In particular, the foreground loop sometimes
sped up under load. Rerun both apps interleaved without competing experiments.

See [raw runs and summary](baseline/summary.md) and the
[protocol and commands](../../../tools/bench/README.md). The machine had
16 logical processors. Baseline source was the f8eef60 git archive using
the existing Python 3.12 environment and cached local CPU models. No app
source changed. All runs used isolated settings, a null keyring backend,
test API credentials and a loopback fake text endpoint. The input hashes,
times, app process membership, memory series, CPU, load and relevant logs
are in the individual JSON files.

## Retained observations

- Three startup pairs, five open windows, three short meetings, one clean
  600-second idle interval and one local-rules dictation. Its 12.4-second
  recording produced one insertion matching the history text hash. The STT
  unload followed the paste. This single observation cannot show variation.
- A 5,410-second two-track file at 20x, using the baseline's FileCapture.
  All 18 full chunks and the 10-second tail produced segments on both
  tracks. The app reported finished, no failures, and made one local
  summary request. The longest interval between the 11,981 samples was
  0.485 seconds. The 30-second peak table includes startup and draining.
  Queueing dominated the 1,116.68 seconds after stop. This does not
  establish wall-clock 90-minute behavior or a memory bound for Rust.
- Passive trials ran on a private Windows desktop. The foreground workload
  is a separate normal-priority timing loop. Cold launch follows a 512 MiB
  hash workload with no administrator cache flush. Startup and chunk
  boundaries are the proxies documented in LOG_CONTRACT.md.

## Exclusions and remaining work

The rejected directory preserves unsuccessful diagnostics outside the
summary. Initial visible-desktop idle trials caught unrelated key events.
The first long trial timed out before chunk zero finished. A window driver
file was briefly inaccessible. Interactive trials lost focus, caught
external hotkeys, timed out waiting for paste or saw extra editor changes.
The retained rules run was additionally verified against history after
tightening validation. The apparent 8.6-second success was rejected for
truncated input and a pre-release unload. No external editor contents are
included. A second fake-LLM trial was interrupted when desktop contention
was confirmed and has no completed record. Early setup diagnostics included
a Windows job size error before valid sampling and an initial window smoke
trial superseded by the isolated runs.

Real input delivery needs the interactive Windows desktop. Other hotkey
hosts were running and a terminal repeatedly took focus. No other app
was stopped or disabled. The private desktop cannot receive the requisite
real SendInput gestures without switching the user's desktop. Complete
the remaining rules repeats, fake-LLM dictation, back-to-back, read13,
read20, interrupt and concurrent on an uncontested interactive desktop.
The WASAPI loopback opened at 48 kHz, but playback timing is unverified.
No synthetic sink or dispatch-only result is substituted.
