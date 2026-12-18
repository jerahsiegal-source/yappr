# Yappr benchmark harness (Python vs Rust)

`compare.py` starts each build with the same settings, test inputs and measurement code, interleaves
them across rounds (A B, B A, A B, ...), and writes every raw sample plus a median/p95 table. It does not
import the `yappr` package; it only talks to the apps through the environment variables, hotkeys, the
bar's button and the log file listed under "Contract" below.

## Run it

Use a Python that has psutil, numpy, soundfile and pyaudiowpatch. The baseline checkout's venv has all
four. Run from the worktree root:

```
set VENV=<python checkout>\.venv
%VENV%\Scripts\python.exe tools\bench\compare.py ^
    --app python=<python checkout> ^
    --app rust=target\release\yappr.exe ^
    --rounds 4 --dictations 6 --out loop\evidence\bench\final
```

- `--app label=path`: `python=<checkout>` runs `<checkout>\.venv\Scripts\pythonw.exe -m yappr` with
  cwd = the checkout. Add `;venv=<dir>` for another venv. `rust=<yappr.exe>` runs the exe with cwd = its
  folder. A path ending in `.exe` is treated as Rust, anything else as Python; add `;kind=python|rust` to
  say which.
- `--rounds N`: each round runs every app once, and the order flips every round.
- `--metrics startup,idle,dictation,foreground,unload,read,meeting` picks what to run (default: all).
- `--clips short,dictation30` and `--dictations N`: N runs per clip per round. The first dictation of each
  instance is marked as a warm-up and left out of the medians.
- `--cleanup off|fake`: AI cleanup of dictations is off by default. `fake` sends it through the local
  fake LLM (same request and reply for both apps).
- `--meeting meet3 --meeting-speed 8`: the recorded call that gets played in (folder under `--test-dir`).
- `--busy-pct 15 --load-wait 60`: before each measurement, wait up to 60 s for machine CPU to drop
  under 15%. If it doesn't, the sample is kept but flagged. The summary counts flagged samples, and
  `summarize.py --exclude-flagged` drops them.
- `--no-loopback`: read-aloud timings come from the log only.
- `--no-real-click`: never move the mouse (see "Meeting start/stop").
- `--keep-profiles`: keep the temp data folders. They hold transcripts of the test audio, so they are
  deleted by default.

Re-make the table from raw data: `python tools\bench\summarize.py <out folder> [--exclude-flagged]`.

### The 90-minute meeting (run later)

```
%VENV%\Scripts\python.exe tools\bench\compare.py ^
    --app python=<python checkout> ^
    --app rust=target\release\yappr.exe ^
    --metrics meeting --meeting meet90 --meeting-speed 8 --rounds 2 ^
    --notes-timeout 3600 --meeting-bench-s 120 --out loop\evidence\bench\meet90
```

At 8x, the 91-minute call plays in about 11.4 minutes per app, plus the time to write the notes. With
`--rounds 2` and two apps, that is about an hour in total. Use speed 4 for a less compressed load
(about 23 minutes per app). Each 5-minute chunk is transcribed while the call is still playing in, so
the meeting's peak memory and CPU cover a long run of chunk work.

## What each session measures

Each app, in each round, gets a fresh temp data folder and two launches:

**Session "cold"** (first launch on a fresh data folder)
| metric | how |
|---|---|
| `cold_start_s` | Popen to the moment the harness sees `Yappr started` in `<data>\yappr.log`. The log is polled every 20 ms. The row records `same_image_running_elsewhere` and `launches_before_in_this_run`, which say whether the OS file cache was probably warm (see caveats). |
| `voice_load_s` | The value in `voice model loaded in %.1fs`. Python preloads the voice 3 s after start. |
| `mem_idle_voice_ready_{ws,private}_mb` | Median over 3 s, taken `--idle-after` (12) s after start and after the voice line. Process **tree** sums. |
| `cpu_idle_pct_core` / `_machine` | Tree CPU time over `--idle-cpu-s` (30) s of idle. |

**Session "warm"** (second launch, same data folder)
| metric | how |
|---|---|
| `warm_start_s` | As above. |
| `dictation_<clip>_external_s` | Hold Ctrl+Shift for clip length + 0.3 s, then release. The value is the paste target's first text change (Tk text box polled every 5 ms, wall clock) minus the release. |
| `dictation_<clip>_internal_ready_s` | `ready in` from the log line. The row also carries `stt_s`, `audio_s`, the method and `words_pasted`. |
| `mem_peak_dictation_<clip>_*`, `cpu_s_dictation_<clip>`, `cpu_s_after_release_<clip>` | Peak tree memory from press to paste + 0.5 s, sampled at `--hz` (20); the row has the real `rate_hz`. Tree CPU seconds over the same span, and from release only. |
| `mem_idle_after_dictation_*` | 5 s after the first dictation (speech model loaded). |
| `foreground_bench_unit_idle_s`, `foreground_slowdown_dictation_pct` | `cpubench.py` runs in its own process: single-threaded, fixed-size work units, timestamped with QPC. The value compares the mean unit time while a 30 s dictation records and transcribes with the mean unit time while the app is idle. |
| `mem_idle_after_unload_*` | Waits for `STT model unloaded (idle)`. `stt_idle_unload_min` is 0.5, and Python checks every 15 s, so this takes 30 to 45 s after the last use. |
| `read_short_first_audio_log_s`, `read_long_first_audio_log_s` | `first audio %.3fs` from the `read ...` log line. Ctrl+Alt+X is pressed in a Tk window whose text is all selected. |
| `read_*_first_sound_loopback_s` | Press to first loud 10 ms block on the speaker loopback (WASAPI). |
| `read_pause_latency_s`, `read_resume_latency_s`, `read_stop_latency_s` | Long text, from the loopback. Ctrl+Alt+P to the end of the last sound before ≥0.8 s of quiet; P again to the first sound; the second Ctrl+Alt+X to silence. |
| `mem_peak_read_*`, `cpu_s_read_*` | Peak tree memory and CPU seconds over each read. |
| `meeting_stop_to_notes_s` | Stop click to the moment `summary.md` exists and `state.json` has `"finished": true`. |
| `mem_peak_meeting_*`, `mem_peak_meeting_recording_ws_mb` | Peak tree memory from start to notes, and while the call is still playing in. |
| `cpu_s_meeting_total`, `cpu_s_meeting_stop_to_notes` | Tree CPU seconds. |
| `foreground_slowdown_meeting_notes_pct` | The CPU benchmark while the notes are written. |

**Machine load**: before and after every measurement there is a `kind: "load"` row. It holds total
machine CPU% over 1 s and the top 5 other processes by CPU (image names only). The summary lists all of
them. Samples taken while the machine was above `--busy-pct` carry `load_flag: true`. Every sample also
carries `load_before_pct`, `load_after_pct`, `foreign_app_procs_before` and `foreign_app_procs_after`.

**Process tree**: the launched process plus every descendant. It is rediscovered every second, with
parent links checked against creation times. For Python that is the venv launcher `pythonw.exe`, the
real `pythonw.exe`, `-m yappr.hotkey_host`, and a `-m yappr.window` child if a window opens. For Rust
it is `yappr.exe` and any `yappr.exe --window` child. Working set = `memory_info().rss`; private bytes
= `memory_info().private`. CPU time of members that exit is kept.

## Output

`<out>/raw.jsonl` has one JSON object per sample, load record or note. `<out>/run.json` has the apps
(git head or exe size and mtime), the arguments, and the order. `<out>/summary.md` has median (p95)
[n, flagged, warm-up, errors] per metric per app, plus a ratio column when there are two apps.
`<out>/logs/<app>-r<N>-yappr.log` holds each instance's log, redacted: only known metric and status
lines are kept, and every other message becomes `[redacted: N words]`. Transcripts never reach the
output. The paste target records only lengths and word counts, and the fake LLM records only request
sizes.

## Safety (the owner is using this PC)

- Every instance has its own temp `YAPPR_DATA_DIR`, so it gets its own single-instance mutex and runs
  next to the owner's Yappr. Each instance also gets `YAPPR_TEST_CHORD=ctrl+shift`, so dictation never
  triggers Wispr Flow or the owner's Ctrl+Win. The harness never sends Ctrl+Win.
- Only processes this harness started are killed: their pids and creation times are tracked from
  launch. The owner's Yappr, Wispr Flow and other agents' processes are never touched.
- One instance per harness, and a machine-wide mutex stops two copies of this harness running together.
  The harness never inspects, signals or waits on processes it didn't start. It only counts them by
  image name (`foreign_app_procs`: yappr.exe / python.exe / pythonw.exe not in our tree), before and
  after every measurement.
- **Another app on the same Ctrl+Shift test chord can interfere.** Another experiment's Yappr test
  instance with `YAPPR_TEST_CHORD=ctrl+shift` would also start dictating when we hold Ctrl+Shift, and its
  harness's presses would also start ours. Both apps could then paste into whichever window has focus.
  So every hotkey-driven result is checked to come from **our** instance and **our** key press:
  - dictation: our data folder's log has the `dictation ... ready in` line after our release; its
    `audio_s` matches how long we held the chord (within 1 s); and our paste target received text after
    the release (`paste_events`). Python also logs `hotkey start`, and the harness counts those.
  - read aloud: our log has `read: N chars selected`, and N is the length of the text in our read window.
  - meeting: the folder appears in our temp `meetings_dir`.
  Rows that fail the check get `origin_unverified: true` and are left out of the medians (counted as
  errors). At the end of each instance, a note records `unexpected_dictations` and
  `unexpected_hotkey_starts`: activity in our log outside the spans we drove. A non-zero count means
  something else pressed the chord.
- `--contended` marks every sample `contended: true`, and the summary counts them as flagged. Use it
  whenever other experiments, builds or test instances share the PC. Final numbers should come from a
  run on a quiet PC without `--contended`, with zero unexpected activity and a low load table.
- The seeded `settings.json` sets `auto_update: false` (so nothing touches the checkout), points the
  LLM at the in-process fake (`llm_provider: openai`, `http://127.0.0.1:<port>/v1`, `YAPPR_API_KEY=test`),
  turns screen context off, and puts `meetings_dir` in the temp folder. `.onboarded` skips the welcome
  window, and `.migrated-from-murmur` stops any Murmur import. Inherited `YAPPR_*`, `MURMUR_*` and
  `*API_KEY*` variables are removed from the child environment.
- **Read aloud uses Ctrl+Alt+X / P, which the test chord does not change.** The owner's Yappr has the
  same hotkeys. It doesn't react, because the test instance's low-level hook was installed later. Windows
  calls the newest hook first, and Yappr swallows the key without passing it on. If the owner's hotkey
  host restarts while a test instance runs, both apps would read the selection. Use `--metrics` without
  `read` to avoid this.
- The apps use the system clipboard to paste and to copy the selection, and they restore it afterwards.
  The harness takes keyboard focus for each dictation and read. Typing during a run spoils that sample.
  Each dictation row records `target_kept_focus`.

## Meeting start/stop

There is no hotkey for meetings. The harness clicks the right-hand button on the instance's own bar
("Notes" when idle, "■ Stop" during a meeting). It finds the bar among the visible top-level windows of
the instance's process tree: the bar-sized one, about 44 px high at 100% DPI. It then:

1. Posts `WM_LBUTTONDOWN`/`WM_LBUTTONUP` at (width − 24 px, height − 22 px), DPI-scaled, to that window
   (or to the child window under that point, which is Tk's canvas). This never moves the mouse and can't
   reach another app. The Rust bar handles posted clicks: it hit-tests the lParam of `WM_LBUTTONUP`.
2. If no meeting folder appears within 4 s, and `--no-real-click` is not set, it makes a real click. It
   moves the cursor there, checks with `WindowFromPoint` that the window under the point belongs to the
   instance's tree, clicks, and puts the cursor back. If any other window is on top, it refuses.

In the smoke run, Python's Tk bar ignored the posted click: Tk reads the real mouse-button state. The
real click (step 2) started and stopped the meeting. Each run records which method worked in a
`meeting_start_click` note. With `--no-real-click`, the Python meeting metrics are not measured.

The harness waits `--quiet-before-click` (7) s first, so no toast is covering the button. If a click
opens the Yappr window instead (`window opened` in the log), the harness closes that window process
(it's ours) and records an error. The bar is moved away from the owner's bar with `bar_position`
[0.18, 0.62].

## Contract the Rust build must keep for this harness

Environment: `YAPPR_DATA_DIR`, `YAPPR_TEST_CHORD=ctrl+shift`, `YAPPR_FAKE_MIC=<wav>`, `YAPPR_API_KEY`,
`YAPPR_FAKE_MEETING=<folder>` and `YAPPR_FAKE_MEETING_SPEED=<x>`.
- `YAPPR_FAKE_MIC` must be read **again at every dictation start**. The harness swaps the file behind
  that path between clips; Python and the current Rust capture code both do this.
- `YAPPR_FAKE_MEETING` must not stop the meeting when the file ends (the harness clicks Stop).
- `.onboarded` in the data folder means "no welcome window". `.migrated-from-murmur` means "no import".
- Settings keys read from `settings.json`: `llm_provider`, `llm_base_url`, `llm_model`,
  `use_llm_cleanup`, `screen_context`, `stt_idle_unload_min`, `meetings_dir`, `calendar_ics_url`,
  `auto_update`, `show_bar` and `bar_position`.

Log lines in `<data>\yappr.log`. The harness matches these regexes anywhere in a line, so the timestamp
format can differ:
| regex | used for |
|---|---|
| `Yappr started` | start times |
| `dictation ([\d.]+)s audio -> ready in ([\d.]+)s \(stt ([\d.]+)s, (\w+)\)` | internal latency. It must be written **after** the paste. |
| `read (\w+) at ([\d.]+)x: (\d+) chars, (\d+) chunks, first audio (-?[\d.]+)s` | read-aloud first audio. It must be written when a read finishes or is stopped. |
| `read: \d+ chars selected` | read started (fallback without loopback) |
| `meeting chunk (\d+) transcribed` | meeting progress |
| `voice model loaded in ([\d.]+)s` | voice-ready |
| `STT model loaded in ([\d.]+)s` | marks a dictation as warm-up (model load inside it) |
| `STT model unloaded \(idle\)` | the after-unload snapshot |
| `window opened` | detects a click that missed the button |

Files: meeting folders directly under `meetings_dir`, each with `summary.md` and `state.json`
(`"finished": true` when done), and `transcript.md` lines that start with `[`, which the harness counts.

Bar: a visible top-level window in the app's process tree, about 25–80 px high (DPI-scaled), with the
Notes/Stop button at its right end.

## Caveats

- **OS file cache.** Without admin rights the standby list can't be flushed, so "cold" means a fresh
  data folder and the first launch in this harness run. It does not mean a cold disk cache. The owner's
  installed Yappr runs on the same Python 3.12 interpreter and the same Hugging Face model files, so
  Python's files are almost always cached. `same_image_running_elsewhere` (a count of processes with the same image name) records this. For a fair
  comparison, look at `warm_start_s`.
- **Busy machine.** Rust builds and other agents' tests run on this PC. Look at the load table and the
  flagged counts before trusting a number. Raise `--load-wait` for the real run.
- **Speaker loopback** needs the default output device to be the speakers the app plays to, and a quiet
  PC. Every read row records `quiet_before`. Without loopback, use `--no-loopback`; pause, resume and
  stop latencies are then not measured.
- **The first dictation** of each instance includes loading the speech model (Python loads it when you
  press the hotkey). It is a warm-up row, not part of the medians.
- The external dictation latency includes the target window's 5 ms poll. The internal value comes from
  the app's own clock. The two differ by the paste itself (clipboard, Ctrl+V, the target's redraw).
