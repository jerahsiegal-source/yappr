# app4: release blockers and installed-app acceptance

Why: the app works on this PC, but the owner will accept it only if the *installed* package works on a clean PC
and every current feature is shown working in it. The orchestrator's audit of 453 inventory "passes" found
57 rest on reading the source, about 268 on unit tests, and only about 128 on output from a running app.

## 1. Clean-PC start (blocker)
yappr.exe, launcher.exe, update-assets.exe and onnxruntime.dll import vcruntime140/_1 (and the DLL msvcp140/_1).
Nothing supplies them, so a PC without the Visual C++ runtime cannot start Yappr. Python used to bring its own copy.
Fix it without needing admin rights. Prove from the installed folder that every non-system import resolves to the
app's own files (import table of every shipped exe/DLL incl. espeak-ng.dll, plus the loaded-module list of the running app).
Make the package build fail if an unresolved non-system import appears.

## 2. Ship the ONNX Runtime that was tested
packaging/build.ps1 pins 1.24.4. All parity evidence used 1.32.0, which is also what the Python app runs.
Pin the official onnxruntime-win-x64-1.32.0.zip by SHA-256 (aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127, transcripts verified identical by the orchestrator) and correct the crate READMEs that mention wheels.

## 3. Hotkey hook recovery without constant reinstalling
hotkeys.rs reinstalls the global low-level keyboard hook every 750 ms for the life of the app. That wakes an idle
app, keeps moving it to the front of the hook chain (Wispr Flow and others share it), and logged failed renewals.
Keep the recovery (hotkeys back within about 1 s of real loss) but reinstall only on evidence of loss.
Prove: no reinstalls across 10 idle minutes and normal typing; recovery after a forced unhook and after the hook
thread dies; no key lost or duplicated around a reinstall.

## 4. Installed-app acceptance
Run against the installed package only. Add an "Evidence type" column to loop/evidence/parity-inventory.md:
`installed`, `app-run` (real app, not the installed package), `unit`, `source`.
- No row may finish as `source`. Give each a test that fails when the behaviour is broken, or an installed journey.
- Rows a user can see or trigger need `installed` or `app-run`. `unit` is fine for error paths that cannot be
  triggered safely and for pure text rules.
- Redo the journeys app3 could not finish: selected-text read-aloud with clipboard restored, dictation pasted during
  a meeting, crash then relaunch recovery, read-aloud after idle, each of the eight voices producing sound.
- A failed or interfered run is recorded as such. Never mark a row pass from an earlier build if the code changed since.
- P451 (playback gaps): establish whether synthesis keeps ahead of playback at 2.0x when the CPU is available.
  Record CPU and free memory for each trial. Do not attribute a gap to load without a paired Python trial showing it.

## Running on this PC
- It is shared and short of memory (about 3 GB free). CARGO_BUILD_JOBS=4, one build or app journey at a time,
  nothing else of yours running during a timed trial. Wait on conditions, not fixed sleeps.
- app3 left 18 baseline window processes (about 9 GB) running, which spoiled its own timings. Every driver must close
  the whole process tree it started, also on failure. Finish with a listing that shows none of yours remain. Only ever
  close processes you can show are yours; never the owner's Yappr, Wispr Flow or another experiment's processes.
- YAPPR_TEST_CHORD=alt+win, scratch YAPPR_DATA_DIR, redirected Start Menu and Run entries.

## Not yours
README, SECURITY, CHANGELOG, docs/ and removal of the old Python modules belong to another builder. Do not edit them
or delete anything under yappr/ or tests/.

## Done when
`cargo test --workspace`, clippy with warnings denied, package build and install pass; each new test is shown failing
without its fix; evidence is in loop/evidence/app4/. Report branch, commit, counts per evidence type, every row not
passing and why, and anything you could not verify.
