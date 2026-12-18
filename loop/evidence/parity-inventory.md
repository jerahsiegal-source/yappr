# Yappr feature-parity inventory (Python baseline f8eef60)

**App4 verification.** See [the current build, trials, limitations and failures](app4/README.md). Evidence type describes the strongest available check. A pending row still needs proof. A unit check alone does not establish installed UI parity. Older references on pending rows are historical only.

Acceptance checklist for the Rust rewrite. Every row is one user-visible behaviour, integration, setting, error path, data format/location, privacy rule, or feature interaction of the Python app in `yappr/` (plus `install.ps1`, `.github/`, docs). Sources are `file:line` at the baseline (the `loop/` commits on top of f8eef60 do not touch `yappr/`, `tests/`, docs or `install.ps1`).

Proof column: **J** = real-app journey (drive the built Rust app on Windows, observe), **U** = Rust unit/integration test, **F** = inspect a file/registry/credential/log on disk after a journey. Status starts as `pending` for every row.

Exact user-facing strings are quoted; parity means the same words unless a row is deliberately changed and noted.

## Dictation

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P001 | Dictation | Holding Ctrl+Win opens the mic and records; releasing the chord transcribes, cleans and pastes into the text box that had focus. | app.py:288-289,399-418; hotkeys.py:96-112; README "Hotkeys" | J: hold Ctrl+Win in Notepad, speak, release; text appears | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P002 | Dictation | A chord held for less than 0.30 s is treated as an accidental tap and cancelled (nothing transcribed or pasted). | hotkeys.py:52,111 | U: state machine tap 0.1 s → cancel; J: quick tap pastes nothing | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P003 | Dictation | While holding the chord, pressing Space switches to hands-free: recording continues after the keys are released and the bar shows the hands-free state. | hotkeys.py:124-129; app.py:290-292; ui.py:307-308 | U: machine emits handsfree; J: Ctrl+Win, Space, release, keep talking | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P004 | Dictation | In hands-free mode, pressing Ctrl+Win again stops recording and pastes. | hotkeys.py:102-105 | U; J | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P005 | Dictation | The bar's "■ Stop" button in hands-free mode stops the dictation and pastes, and resets the hotkey state machine. | app.py:395-397; ui.py:308 | J: click ■ Stop on bar | pass: app4/probe.txt --button, Stop dispatched while hands-free, practice field matched | installed |
| P006 | Dictation | Pressing any other key while holding Ctrl+Win cancels the dictation (no paste) so Windows shortcuts like Ctrl+Win+→ / Ctrl+Win+D still work; the key reaches Windows. | hotkeys.py:130-135; README "Hotkeys" | U; J: Ctrl+Win+→ switches desktop, nothing pasted | pending: checks.txt covers capture and cancellation logic. No installed waveform, cancellation or watcher timing observation | unit |
| P007 | Dictation | After a cancel the bar goes to "processing" if earlier dictations are still finishing, otherwise to idle (or the meeting state if a meeting is recording). | app.py:420-427,363-364 | U | pending: checks.txt covers capture and cancellation logic. No installed waveform, cancellation or watcher timing observation | unit |
| P008 | Dictation | The microphone stream is opened only while dictating (Windows mic-in-use icon only then) and closed at stop/cancel. | audio.py:3,102-134 | J: watch mic privacy icon | pending: during.jsonl uses a WAV. Physical mic-in-use icon cannot be inferred | installed |
| P009 | Dictation | If the mic cannot be opened: recording flag reset, hotkey machine reset, bar toast "Microphone unavailable". | app.py:381-389 | J: disable mic, hold Ctrl+Win | pass: app4/checks.txt capture_failures_and_recovery (fixture WAV, detached bar) | unit |
| P010 | Dictation | Dictation audio is 16 kHz mono float32 in 100 ms blocks, held only in memory; never written to disk or sent anywhere. | audio.py:1-22; README "Storage" | F: no audio files in data dir; network monitor during dictation | pass: app4/checks.txt capture_failures_and_recovery (fixture WAV, detached bar) | unit |
| P011 | Dictation | The bar's sound wave follows the live mic level (RMS per block); the level is set to 0 at stop. | audio.py:133,151; ui.py:203 | J | pending: checks.txt covers capture and cancellation logic. No installed waveform, cancellation or watcher timing observation | unit |
| P012 | Dictation | Dictations of 15 s or less are transcribed in one pass over the whole recording at stop (best punctuation). | app.py:69,405,412-414 | U: duration ≤15 → full-audio path | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P013 | Dictation | Dictations longer than 15 s are split at pauses while talking; each phrase is transcribed during recording and only the tail is transcribed at stop; parts joined with spaces. | app.py:87,392-393,416-417,433-434; audio.py:148-164 | U; J: 40 s dictation pastes ~1 s after release | pass: app4/probe.txt --extended and --models. See extended-success.jsonl, extended-request.jsonl and extended-usage.jsonl for both phrases, dictionary mapping, 256-token budget and successful retry | installed |
| P014 | Dictation | A segment cut is placed in the middle of the longest quiet run (≥0.6 s of 50 ms windows below max(0.004, 0.12×p95 level)) within the last 2.5 s, never before the minimum length. | audio.py:29-58 | U (port test_audio cases) | pass: stt/audio::middle, longest, too_early | unit |
| P015 | Dictation | If more than 4× the segment minimum passes with no pause, the pending audio is cut anyway. | audio.py:159-160 | U | pass: audio::tests::pauses (continuous 40 s boundary) | unit |
| P016 | Dictation | Leading/trailing silence is trimmed (0.25 s pad kept); audio whose 95th-percentile level is below 0.01 counts as empty. | audio.py:61-75 | U | pass: stt/audio::trim, quiet | unit |
| P017 | Dictation | Audio shorter than 0.25 s after trimming returns empty text without loading the speech model. | stt.py:285-287 | U | pass: stt::skips_short_and_silent_audio | unit |
| P018 | Dictation | When nothing was recognised (or cleanup leaves nothing) the bar toasts "Didn't catch that" and nothing is pasted or saved. | app.py:436-438,447-449 | J: hold Ctrl+Win silently 1 s | pending: checks.txt runtime and message tests exercise this branch, no installed toast capture | unit |
| P019 | Dictation | A new dictation may start while the previous one is still being cleaned/pasted; results are pasted strictly in order by a single finish worker. | app.py:88-89,366-368 | U; J: two quick dictations paste in order | pending: checks.txt queued_target and update_exclusion. Concurrent starts not directly exercised | unit |
| P020 | Dictation | A start event while already recording, or while Yappr is closing for an update, is ignored. | app.py:369-371 | U | pending: checks.txt queued_target and update_exclusion. Concurrent starts not directly exercised | unit |
| P021 | Dictation | The foreground window at dictation start is remembered; the automatic paste only goes to that window. | app.py:373,407,451 | U; J | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P022 | Dictation | After a successful paste the bar toasts "✓ Pasted N words" (singular "word" for 1) for 1.6 s. | app.py:459-461 | J | pending: checks.txt runtime and message tests exercise this branch, no installed toast capture | unit |
| P023 | Dictation | When the paste is skipped, the bar toasts "Click where you want the text, then press Alt+Shift+Z" for 5 s. | app.py:457-458 | J: switch window before text ready | pending: extended-history.jsonl records skipped paste. Specific fallback announcement only tested via queued_target | installed |
| P024 | Dictation | Any unexpected error in transcription/cleanup/paste toasts "Something went wrong. Please try again" and leaves the app usable. | app.py:463-465 | U (inject failure) | pass: app4/checks.txt capture_failures_and_recovery (fixture WAV, detached bar) | unit |
| P025 | Dictation | Every completed dictation (pasted or not) is appended to history.jsonl with raw, text, method, audio_s, stt_s, ready_s, pasted. | app.py:452-455 | F: history.jsonl line after dictation | pass: app4/probe.txt --extended and --models. See extended-success.jsonl, extended-request.jsonl and extended-usage.jsonl for both phrases, dictionary mapping, 256-token budget and successful retry | installed |
| P026 | Dictation | The last cleaned text is kept for Alt+Shift+Z even if its paste failed, and is initialised at startup from the newest history line. | app.py:95-97,450 | J: restart app, Alt+Shift+Z pastes previous dictation | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P027 | Dictation | Starting a dictation stops any read-aloud in progress (so the mic doesn't hear it). | app.py:378-379; README "Read aloud" | J | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P028 | Dictation | Starting a dictation preloads the speech model in the background so it loads while the user talks. | app.py:380; stt.py:250-251 | J: first dictation after unload still pastes | pending: during.log shows quick STT in parallel with meeting. No model allocation or preload trace | installed |
| P029 | Dictation | Starting a dictation stops the learn-from-fixes watcher of the previous paste (before screen reading starts). | app.py:375; test_the_window_is_read_only_when_screen_context_is_on | U | pending: checks.txt covers capture and cancellation logic. No installed waveform, cancellation or watcher timing observation | unit |
| P030 | Dictation | When the last pending dictation finishes and nothing is recording, the bar returns to idle, or to the meeting state if a meeting is recording. | app.py:466-471,363-364 | U | pending: checks.txt covers capture and cancellation logic. No installed waveform, cancellation or watcher timing observation | unit |
| P031 | Dictation | Speech-engine output gets a space inserted between a letter and a currency sign ("on$42" → "on $42"). | stt.py:205-207 | U | pass: stt::spacing | unit |
| P032 | Dictation | Speech-to-text is NVIDIA Parakeet TDT 0.6B v2 (int8) run locally on the CPU via ONNX, 4 threads; warmed up with 0.5 s of silence on load. | config.py:143-145; stt.py:236-248 | J; F: no network during transcription | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P033 | Dictation | The log records dictation timings and method only, never the dictated text. | app.py:456 | F: grep yappr.log after dictation | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P034 | Dictation | YAPPR_FAKE_MIC=<16 kHz WAV> plays that file in real time as the mic (then silence) for end-to-end tests; a non-16 kHz file raises an error. | audio.py:107-111,166-185 | J (test harness) | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |

## Hotkeys

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P035 | Hotkeys | The chord works in either order (Ctrl then Win, Win then Ctrl), with left or right keys, and releasing either key ends the hold. | hotkeys.py:38-41,96-112 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P036 | Hotkeys | When a dictation starts or a hands-free stop fires, an unassigned key (VK 0xE8) is tapped so releasing Win does not open the Start menu. | hotkeys.py:36,101-107,338-341 | J: long hold, release; Start stays closed | pending: checks.txt hook machine verified mask event, output not captured independently | unit |
| P037 | Hotkeys | Win auto-repeat key-downs after the mask are swallowed until the real Win key-up (even after Ctrl is released or the machine is reset), so a long hold cannot open Start. | hotkeys.py:88-95; CHANGELOG "Fixed Start opening" | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P038 | Hotkeys | Modifier key events (Ctrl/Win/Alt/Shift) are never swallowed (except masked Win repeats), so other apps still see them. | hotkeys.py:86-114 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P039 | Hotkeys | The chord does not start a dictation while Alt or Shift is also held (e.g. Ctrl+Alt+Win). | hotkeys.py:98 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P040 | Hotkeys | After a Ctrl+Win+key cancel or a hands-free stop, the chord must be fully released before it can start another dictation. | hotkeys.py:65-66,98,103-104,112,132-133 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P041 | Hotkeys | Space pressed inside the chord is swallowed (down and up) and never types a space. | hotkeys.py:123-129 | U; J | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P042 | Hotkeys | Space without the chord passes through untouched. | hotkeys.py:116-121 | U | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P043 | Hotkeys | Alt+Shift+Z (without Ctrl or Win) triggers "paste last"; Z is swallowed and a mask tap stops Windows switching keyboard layout. | hotkeys.py:152-156 | U; J | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P044 | Hotkeys | Z without Alt+Shift types normally. | hotkeys.py:152 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P045 | Hotkeys | Ctrl+Alt+X triggers read-aloud (or stop); X is swallowed; the hook sends no mask for X (the app's copy keys do that job). | hotkeys.py:139-150 | U; J | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P046 | Hotkeys | Ctrl+Alt+P toggles pause; P is swallowed and a mask tap is sent so Office doesn't show key tips. | hotkeys.py:34,139-150 | U | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P047 | Hotkeys | Ctrl+Alt+] reads faster, Ctrl+Alt+[ slower; holding them auto-repeats the change, while X and P act once per press. | hotkeys.py:33-35,141-149 | U | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P048 | Hotkeys | Read keys fire only with Ctrl+Alt held and neither Win nor Shift. | hotkeys.py:139-140 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P049 | Hotkeys | AltGr (Left Ctrl + Right Alt) with X/P/[/] is not swallowed, so AltGr characters still type. | hotkeys.py:137-138 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P050 | Hotkeys | Right Ctrl + Right Alt + X still triggers read-aloud. | hotkeys.py:138 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P051 | Hotkeys | Typing X (or Ctrl+X) without the read chord is untouched. | hotkeys.py:139 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P052 | Hotkeys | Keystrokes Yappr injects carry the tag 0x59415052 ("YAPR") and the hook ignores them. | hotkeys.py:46,262; paste.py:81 | U | pending: --keys and --read show passthrough and clean commands, no independent hook observed injected tags or co-existence with the default chord | installed |
| P053 | Hotkeys | The keyboard hook lives in a separate small process (python -m yappr.hotkey_host) at above-normal priority with no window, so heavy work in the main process can't make Windows drop the hook. | hotkeys.py:348-375; hotkey_host.py | J: hotkeys responsive during meeting transcription; F: process list | n/a: replaced by in-process hook thread (decision in progress.md) | — |
| P054 | Hotkeys | Helper protocol: prints "ready" then one event per line (start, stop, cancel, handsfree, paste_last, read, read_pause, read_faster, read_slower); accepts "reset" and "copy <vk>" on stdin; exits when stdin closes. | hotkey_host.py:1-34; hotkeys.py:378-407 | U | n/a: replaced by in-process hook thread (decision in progress.md) | — |
| P055 | Hotkeys | If the hook helper exits unexpectedly it is restarted within ~1 s. | hotkeys.py:387-392 | J: kill helper process, hotkeys recover | pass: app4/checks.txt interactive watchdog, recovery measured from first missed modifier or worker exit | unit |
| P056 | Hotkeys | Every 100 ms the real key state is checked; a modifier the hook still thinks is down (held >0.3 s) but is physically up for two checks gets a synthetic key-up, so a chord can't get stuck. | hotkeys.py:312-330 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P057 | Hotkeys | An exception in the hook callback is logged and the key is passed on; keyboard input is never blocked. | hotkeys.py:258-267 | U | pending: checks.txt startup_errors covers startup only. No panic injected into live callback | unit |
| P058 | Hotkeys | The hook must report ready within 5 s; a failed SetWindowsHookEx is logged. | hotkeys.py:219-240 | F: log | pass: startup_errors | unit |
| P059 | Hotkeys | YAPPR_TEST_CHORD (two of ctrl/win/alt/shift) replaces Ctrl+Win for tests; the product chord is then ignored; a bad chord is rejected. | hotkeys.py:54-60,207; README "Development" | U | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P060 | Hotkeys | The helper's copy command presses Left Ctrl first, releases held Alt/Shift/Win, taps the copy key, releases Left Ctrl unless the user holds it, then presses back down modifiers still physically held and taps the mask, so X/P never reach the app as Ctrl+X/Ctrl+P. | hotkeys.py:269-298 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P061 | Hotkeys | While the user holds Right Ctrl, the injected Left Ctrl is always released again. | hotkeys.py:281-289 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P062 | Hotkeys | A modifier pressed back down after a copy that the user released meanwhile is released (with a mask tap) after 0.15 s if it is still logically down. | hotkeys.py:300-310 | U | pending: checks.txt exercises transitions. No independent desktop trace for this key sequence | unit |
| P063 | Hotkeys | Every hotkey event updates "last used" time, which update installs wait on. | app.py:287; updater.py:340 | U | pending: --keys confirms key events, no independent measurement of last-use resets | installed |
| P064 | Hotkeys | Yappr does not grab the hotkey exclusively: another app bound to Ctrl+Win (e.g. Wispr Flow) also reacts; README tells users to quit it. | README "Hotkeys" note | J (documented limitation) | pending: --keys and --read show passthrough and clean commands, no independent hook observed injected tags or co-existence with the default chord | installed |

## Paste & clipboard

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P065 | Paste & clipboard | A paste waits until Ctrl, Win, Alt and Shift are all physically released (up to 30 s) so Ctrl+V can't become another shortcut; after 30 s it gives up (result left for Alt+Shift+Z). | paste.py:96-105,285-289 | U; J: keep Ctrl held after release of Win | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P066 | Paste & clipboard | If the remembered window is 0 (focus was changing at start) the automatic paste is skipped. | paste.py:285; test_no_paste_if_target_missing_or_changed | U | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P067 | Paste & clipboard | If a different window has focus when the text is ready, the paste is skipped and the clipboard is not touched. | paste.py:291-292; README "Hotkeys" | U; J | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P068 | Paste & clipboard | If focus moves while the clipboard is being prepared, the user's clipboard is restored and no keys are sent. | paste.py:307-310 | U | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P069 | Paste & clipboard | Alt+Shift+Z (or tray "Paste last dictation") pastes the last result into whatever window now has focus (no original-window check). | app.py:297-299; paste.py:277-292 | J | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P070 | Paste & clipboard | Alt+Shift+Z with no dictation yet toasts "Nothing to paste yet". | app.py:300-301 | J: fresh data dir | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P071 | Paste & clipboard | The paste is an injected Left Ctrl down, V down, V up, Left Ctrl up. | paste.py:311 | U | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P072 | Paste & clipboard | Before pasting, the whole clipboard is snapshotted (Unicode text first, privacy markers, then other memory formats such as rich text, HTML, images, files); GDI-handle and synthesized formats are skipped. | paste.py:171-244 | U (port test_clipboard); J: copy an image, dictate, image back | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P073 | Paste & clipboard | The snapshot stops after 0.15 s or 32 MB; text is always kept and a partial snapshot is logged. | paste.py:176-179,225-243 | U | pass: paste::tests::roundtrip (budget and privacy markers) | unit |
| P074 | Paste & clipboard | 1 s after pasting, the previous clipboard is put back, but only if the clipboard still holds the dictation (anything the user copied meanwhile is kept). | paste.py:265-269,313-321; README "Hotkeys" | U; J | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P075 | Paste & clipboard | Back-to-back pastes keep the user's original clipboard (not the previous dictation); only the newest paste restores it. | paste.py:293-296,316-317 | U; J | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P076 | Paste & clipboard | If the clipboard can't be opened to snapshot, nothing is pasted and the clipboard is left alone. | paste.py:296-298 | U | pass: paste::targets, roundtrip | unit |
| P077 | Paste & clipboard | If putting the text on the clipboard fails, the original clipboard is restored and the paste reports failure. | paste.py:299-304 | U | pass: clipboard_failures | unit |
| P078 | Paste & clipboard | Dictations put on the clipboard carry "ExcludeClipboardContentFromMonitorProcessing" so Windows clipboard history and cloud clipboard don't keep them. | paste.py:75-76,153-168 | F: Win+V history after dictation is empty of it | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P079 | Paste & clipboard | Privacy markers set by password managers (Exclude…, CanIncludeInClipboardHistory, CanUploadToCloudClipboard) survive the restore. | paste.py:180-181,218-222 | U | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P080 | Paste & clipboard | Opening the clipboard is retried 50 times, 10 ms apart, before giving up. | paste.py:108-113 | U | pass: clipboard_failures | unit |
| P081 | Paste & clipboard | A dictation queued behind another keeps its own target window and text. | test_queued_dictation_keeps_its_own_window_and_text | U | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P082 | Paste & clipboard | Reading the selection presses Ctrl+Insert first (waits 0.2 s), then Ctrl+C outside terminals (0.6 s); copy success is detected by the clipboard sequence number. | paste.py:374-395 | U; J | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P083 | Paste & clipboard | In terminals (ConsoleWindowClass, CASCADIA_HOSTING_WINDOW_CLASS, mintty, VirtualConsoleClass, PuTTY, Alacritty, org.wezfurlong.wezterm) only Ctrl+Insert is used (0.6 s wait), never Ctrl+C. | paste.py:331-333,387-392 | U; J in Windows Terminal | pending: checks.txt covers clipboard and target guards. No installed reproduction of this focus, format or terminal case | unit |
| P084 | Paste & clipboard | After grabbing the selection the user's clipboard is restored immediately; if the app copies late (within 2 s) the clipboard is restored again. | paste.py:363-371,393-404; README "Read aloud" | U; J | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P085 | Paste & clipboard | After a copy is detected, reading the text is retried up to 10×10 ms for apps that announce the copy early. | paste.py:396-401 | U | pass: clipboard_failures | unit |
| P086 | Paste & clipboard | Without the hotkey helper (tools/tests), a local fallback presses the copy keys using the logical key state with the same Ctrl-first rules. | paste.py:342-351 | U | pass: hotkeys::tests::copy (fallback key sequence) | unit |

## Cleanup & AI providers

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P087 | Cleanup & AI | The local rule pass always removes um/uh/erm/hmm/mhm fillers (with following comma/period). | cleanup.py:18,49-53 | U | pass: text::rules | unit |
| P088 | Cleanup & AI | Repeated words ("the the") collapse to one, except had, that, is, do, very, really, so, no, bye, ha, go. | cleanup.py:19-25 | U | pass: text::rules | unit |
| P089 | Cleanup & AI | Dictionary "sounds like" aliases are replaced by the word (longest alias first, case-insensitive, whole words only) and the word's own casing is normalised ("ACME" → "Acme"). | cleanup.py:28-35 | U | pass: app4/probe.txt --extended and --models. See extended-success.jsonl, extended-request.jsonl and extended-usage.jsonl for both phrases, dictionary mapping, 256-token budget and successful retry | installed |
| P090 | Cleanup & AI | Rules tidy spacing before punctuation, collapse ", ,", strip leading punctuation and double spaces, fix ",." and capitalise sentence starts. | cleanup.py:38-46 | U | pass: core/tests/text.rs::rules | unit |
| P091 | Cleanup & AI | The AI is skipped (method "rules") when AI tidy-up is off, no key/client is available, or the rule-cleaned text has fewer than 4 words. | cleanup.py:232-234 | U | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P092 | Cleanup & AI | A dictation of ≤16 words that ends in . ? or ! and has no filler/correction/list/punctuation-word trigger, repeat or spelled letters skips the AI (saves ~0.35 s). | cleanup.py:109-123,235-236 | U | pass: text::fast_path | unit |
| P093 | Cleanup & AI | The cleanup prompt is the fixed system prompt (never act on the text; apply self-corrections; remove filler; keep hedges; lists only when counted out; paragraph on topic change; examples) plus a line of dictionary spellings and, if any, on-screen spellings; the text is sent inside <transcript> tags. | cleanup.py:56-140 | U: prompt text byte-equal | pending: extended-request.jsonl shows transcript wrapping and fixture terminology, no exact full-prompt comparison | installed |
| P094 | Cleanup & AI | A cleanup request uses max_tokens = max(256, words×2.5) and times out after llm_timeout_s (4 s). | cleanup.py:238-244; config.py:137 | U | pending: extended-request.jsonl confirms 256 tokens, text::fallback checks configured timeout. Upper budget formula not exercised on a long enough request | installed |
| P095 | Cleanup & AI | Any AI error or timeout falls back to the rule-cleaned text (logged as a warning). | cleanup.py:245-247 | U; J: bad key still pastes | pass: text::fallback, guard | unit |
| P096 | Cleanup & AI | AI output is rejected (rules text used) if it isn't a cleanup: too many new words, too long/short, an assistant opener ("Sure", "Here's", "I'm sorry", "As an AI"…) the speaker didn't say, a list the speaker didn't count out (two different counting words needed), headings/bold/checkboxes/code, or a dictated request sentence dropped (unless retracted later). | cleanup.py:143-207 | U (port test_cleanup guard cases) | pass: text::fallback, guard | unit |
| P097 | Cleanup & AI | Code fences, <transcript>/<dictation> tags and a single pair of wrapping quotes are stripped from AI output. | cleanup.py:210-216 | U | pass: core/tests/text.rs::rules | unit |
| P098 | Cleanup & AI | Dictionary spellings and screen spellings are re-applied to accepted AI output; method recorded as "llm". | cleanup.py:252 | U | pass: app4/probe.txt --extended and --models. See extended-success.jsonl, extended-request.jsonl and extended-usage.jsonl for both phrases, dictionary mapping, 256-token budget and successful retry | installed |
| P099 | Cleanup & AI | If the rule pass leaves nothing, the result is empty with method "empty". | cleanup.py:229-231 | U | pass: core/tests/text.rs::rules | unit |
| P100 | Cleanup & AI | Provider "claude" calls Anthropic's Messages API (official SDK, 1 retry); dictation and test requests have thinking disabled and effort "low"; meeting summaries use the model's default thinking; max_tokens default 16000. | llm.py:383-440 | U with mock server | pass: llm::messages | unit |
| P101 | Cleanup & AI | With Claude, the long fixed prompt part is cached for 1 hour; cache reads (0.1×) and writes (2×) are priced in the cost log and recorded as cache_read/cache_write. | llm.py:363-377,410-413,437-439 | U | pass: llm::messages | unit |
| P102 | Cleanup & AI | Claude errors become short errors: "Claude rejected the API key", "Claude rate limit reached", "Claude HTTP <code>: …", "Claude request failed: …"; a refusal stop reason raises "Claude declined this request" so dictation falls back to rules. | llm.py:426-435 | U | pass: llm.rs chat, available and test_connection branches + mock provider tests | unit |
| P103 | Cleanup & AI | Provider "openai" POSTs JSON to <base URL>/chat/completions with Bearer key, temperature 0, system parts joined with blank lines; unexpected JSON raises an error. | llm.py:321-361 | U | pass: llm::openai | unit |
| P104 | Cleanup & AI | The OpenAI-compatible base URL must be https://; plain http:// is allowed only for localhost, 127.0.0.1 or ::1; otherwise the key is never sent ("Base URL must start with https:// (plain http is allowed only for localhost)", or "Base URL is not a valid address"). | llm.py:273-293,329-331 | U | pass: llm::openai | unit |
| P105 | Cleanup & AI | HTTP redirects from the AI endpoint are refused, so the key is never re-sent elsewhere. | llm.py:296-304 | U | pass: llm::openai | unit |
| P106 | Cleanup & AI | An AI client counts as available only with a key, a base URL and a model; with none, "no API key configured" is raised. | llm.py:317-326 | U | pass: llm.rs chat, available and test_connection branches + mock provider tests | unit |
| P107 | Cleanup & AI | Provider defaults: claude → claude-haiku-5-5 at $0.10/$0.50 per 1M tokens; openai → gpt-4.1-nano at $0.10/$0.40. | config.py:44-48 | U | pending: checks.txt covers provider logic. No complete installed default, usage or test-request comparison | unit |
| P108 | Cleanup & AI | Provider names: "Claude (Anthropic)" and "OpenAI-compatible". | llm.py:443 | U | pending: checks.txt covers provider logic. No complete installed default, usage or test-request comparison | unit |
| P109 | Cleanup & AI | Every AI call appends a line to usage.jsonl: {ts, kind (dictation/test/meeting-summary), model, in, out, usd (6 dp), secs[, cache_read, cache_write]}. No text. | llm.py:363-380 | F | pass: app4/probe.txt --extended and --models. See extended-success.jsonl, extended-request.jsonl and extended-usage.jsonl for both phrases, dictionary mapping, 256-token budget and successful retry | installed |
| P110 | Cleanup & AI | Usage summary covers the last 30 days: calls, tokens, usd (4 dp), days with use, span, and a monthly projection = usd ÷ span days × 30 (0 with no calls). | llm.py:453-486 | U | pending: checks.txt covers provider logic. No complete installed default, usage or test-request comparison | unit |
| P111 | Cleanup & AI | Test connection sends "um so this is uh a quick test of the the cleanup" with the cleanup prompt (no dictionary), 15 s timeout, kind "test", and returns "Connected. Replied in X.X s" plus the cleaned sample. | api.py:380-397 | J: Settings → Test connection | pass: app4/probe.txt --ui and ui.jsonl fixture connection test | installed |
| P112 | Cleanup & AI | Test connection with no typed or saved key answers "Add your key first."; a typed key is used without saving it. | api.py:388-390 | J | pass: app4/probe.txt --credentials, credential-cleanup.txt and jobs.txt, wizard and Settings validation, test key replacement, checked scratch vault deletion and absence in profile text files. See isolated_provider_keys for account separation | installed |
| P113 | Cleanup & AI | Test connection for the OpenAI-compatible provider refuses a bad base URL with the base-URL problem message. | api.py:384-387 | U | pending: checks.txt covers provider logic. No complete installed default, usage or test-request comparison | unit |
| P114 | Cleanup & AI | Connection-test failures are shown in plain words: bad key (401) / not allowed (403) / unknown address or model (404) / out of credit or busy (429, quota, billing) / too slow (timeout) / can't reach (DNS, connection, SSL) / generic "Couldn't connect to the AI service. Check the key and try again." | api.py:92-107 | U (port test_connection_errors_are_plain) | pass: regression::plain_connection_errors | unit |
| P115 | Cleanup & AI | Saving a key, provider, model, URL or prices rebuilds the AI client immediately (no restart). | app.py:120-131; api.py:353,362 | J: add key, next dictation uses AI | pass: app4/probe.txt --ui, live provider switch and immediate local connection test | installed |
| P116 | Cleanup & AI | Meeting summaries use llm_summary_model when set, otherwise llm_model. | meeting.py:632-633; config.py:134 | U | pass: app4/probe.txt --models, default and override observed in separate summary requests, fixture spelling present and attendee email absent | installed |

## Dictionary & learning

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P117 | Dictionary & learning | dictionary.json in the data folder is a JSON list of {"word", "sounds_like": [...]}, UTF-8 with non-ASCII kept, indent 2, written atomically via a .tmp file. | config.py:207-239 | F | pass: app4/probe.txt --models, default and override observed in separate summary requests, fixture spelling present and attendee email absent | installed |
| P118 | Dictionary & learning | On load, words and aliases are trimmed, entries without a word dropped, blank aliases dropped; an unreadable file gives an empty dictionary. | config.py:212-221 | U | pass: regression::profile_files_and_usage | unit |
| P119 | Dictionary & learning | Adding a word trims it (blank ignored), splits "sounds like" on commas, replaces any existing entry with the same word ignoring case, and appends it at the end. | api.py:419-429 | U; J: My words → Add word | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P120 | Dictionary & learning | Removing a word removes every entry matching it ignoring case. | api.py:431-436 | U; J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P121 | Dictionary & learning | Every dictionary change is one locked read-modify-write, so the window and learning never overwrite each other. | config.py:227-233 | U | pass: profile::concurrent_updates_and_onboarding | unit |
| P122 | Dictionary & learning | The dictionary applies to dictation, meeting transcript lines and meeting-summary spellings. | cleanup.py:229; meeting.py:573,578; README "Dictionary" | U | pass: app4/probe.txt --extended and --models. See extended-success.jsonl, extended-request.jsonl and extended-usage.jsonl for both phrases, dictionary mapping, 256-token budget and successful retry | installed |
| P123 | Dictionary & learning | After a successful paste, Yappr watches the focused text box (UI Automation) for up to 120 s, polling every 0.6 s for the first 20 s and every 1.5 s after, only while that box keeps focus. | learn.py:169-235 | J: dictate, fix a name within 2 min | pass: app4/probe.txt --learn --native and native-editor.log. Public EDIT control, report changed to Reporte, dictionary observed, native Undo, edited spelling absent from log | installed |
| P124 | Dictionary & learning | If the pasted words (≥60% of them) can't be found in the focused box, nothing is watched. | learn.py:69-93,255-257 | U | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P125 | Dictionary & learning | An edit counts only once the text has sat still for 3 s; leaving the box judges only text that had already settled; each settled state is judged once. | learn.py:214,269-274 | U (scripted box) | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P126 | Dictionary & learning | Only true respellings of names/terms are learned: 1-3 said words replaced by 1-2 typed words, at most two edits, all inside the pasted text; the new spelling must look like a name (capital not just at sentence start for an everyday word, inner capitals, digit); plurals, tenses, possessives, contractions, regional spellings, numbers, email addresses, everyday-word swaps, emphasis capitals and different names (similarity <0.65 for names) teach nothing. | learn.py:106-165 | U (port LEARN / NO_LEARN tables) | pass: text::edits | unit |
| P127 | Dictionary & learning | Everyday words that are also names (mark, will, may, rose, bill…) and common words are never stored as a "sounds like", so they can't rewrite ordinary text. | learn.py:56-59,185-187 | U | pass: text::undo | unit |
| P128 | Dictionary & learning | A learned spelling adds the typed word with the heard word (lowercased) as a "sounds like"; if the old spelling is a word of its own with the new one as alias, that alias is removed. | learn.py:168-205 | U | pass: app4/probe.txt --learn --native and native-editor.log. Public EDIT control, report changed to Reporte, dictionary observed, native Undo, edited spelling absent from log | installed |
| P129 | Dictionary & learning | A learned spelling shows "Added <word> to dictionary" with an Undo button on the bar for 6 s; if the bar is hidden, a Windows notification "Added <word> to dictionary" / "To take it back, remove it in My words." appears instead. | app.py:260-265; learn.py:306 | J both bar states | pass: app4/probe.txt --learn --native and native-editor.log. Public EDIT control, report changed to Reporte, dictionary observed, native Undo, edited spelling absent from log | installed |
| P130 | Dictionary & learning | Undo removes a newly created entry completely, or just the added alias from an existing entry, and puts back any alias taken off the old spelling; pressing Undo twice does nothing more. | learn.py:191-205,295-301 | U; J | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P131 | Dictionary & learning | Re-editing a just-learned spelling ("Brain" → "Bryan") undoes the earlier one and learns the new spelling against the originally heard word. | learn.py:279-291 | U | pass: app4/probe.txt --learn --native and native-editor.log. Public EDIT control, report changed to Reporte, dictionary observed, native Undo, edited spelling absent from log | installed |
| P132 | Dictionary & learning | A shorter word with the same first letter left sitting ("Bry") is not learned; it is judged against the original once finished. | learn.py:310-311,315-327 | U | pass: watcher_rebases_and_undoes | unit |
| P133 | Dictionary & learning | After an edit that teaches nothing, watching continues with the pasted words as they now read. | learn.py:312,330-334 | U | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P134 | Dictionary & learning | With "Learn from my fixes" off, no box is watched. | learn.py:230-231 | U; J | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P135 | Dictionary & learning | Moving focus out of the box ends the watch. | learn.py:264-274 | U | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P136 | Dictionary & learning | Nothing from the watched box is stored except the learned dictionary entry; the log says only "learned a spelling from an edit". | learn.py:1-10,305 | F: log + data folder | pass: app4/probe.txt --learn --native and native-editor.log. Public EDIT control, report changed to Reporte, dictionary observed, native Undo, edited spelling absent from log | installed |
| P137 | Dictionary & learning | Apps that don't expose their text through UI Automation are skipped silently (log "can't see the pasted text in this app"). | learn.py:255-257 | J: dictate into an app without UIA text | pass: app4/keys.log generic UIA failure, no editor text logged | installed |

## Screen spellings

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P138 | Screen spellings | "Use spellings from my screen" is off by default; with it off the window is never read. | config.py:140; test_spelling_switches_default_and_save | U; F settings default | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P139 | Screen spellings | With it on, the foreground window is read in the background when a dictation starts (1.5 s budget); at finish Yappr waits at most 0.25 s for it, else dictates without it. | app.py:377,429,439-444; screen.py:196-218 | J; U | pending: partial test only. runtime context_and_announcements, text::hints and uia::tests::privacy | unit |
| P140 | Screen spellings | When the window shows documents (web page, email, Word), only their text is read; tabs, tab items, toolbars, menus, menu items, menu bars and title bars are skipped; password fields always skipped; ≤300 000 chars. | uia.py:420-426,523-567 | U with fake UIA tree; J in browser | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P141 | Screen spellings | For Chrome/Edge/Electron windows with no page tree yet, Yappr waits 0.3 s and retries; if still none it reads nothing (never the address bar/frame). | uia.py:517-548 | U | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P142 | Screen spellings | From the window text only email addresses (≤50) and name/brand-like words (capitalised or inner capitals, ≥3 letters, not everyday words, possessive 's stripped, ≤400) are kept, in memory, for that one dictation. | screen.py:23-52 | U | pass: text::screen_cases | unit |
| P143 | Screen spellings | A capitalised word in the dictation that sounds the same as exactly one on-screen word (y/i, c/k/ck, ph/f, silent h, -ie/-ey, doubled letters, Mac/Mc) takes the screen spelling; lowercase words, everyday words, name-words at sentence start, near-but-different names and ambiguous matches never change. | screen.py:56-83 | U (port USES_SCREEN / STAYS) | pass: text::screen_cases | unit |
| P144 | Screen spellings | A written or spoken email address ("s dot ortega at example dot com", letters said as words) becomes the exact on-screen address only when the local part matches with spelling variants and the domain matches exactly; two candidates → no change; trailing punctuation kept. | screen.py:86-163 | U | pass: text::screen_cases | unit |
| P145 | Screen spellings | Words inside email addresses and web addresses/domains in the dictation are never respelled. | screen.py:175-180 | U | pass: text::screen_cases | unit |
| P146 | Screen spellings | Only the on-screen spellings actually used (≤12) are added to the AI prompt; an unrelated screen changes nothing, not even the prompt. | screen.py:26,189; cleanup.py:126-136 | U | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P147 | Screen spellings | Screen spellings apply with AI tidy-up off (rules) and on (applied before and re-applied after the AI). | cleanup.py:229,252 | U | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P148 | Screen spellings | If the window can't be read, the dictation proceeds without screen spellings (logged at info). | screen.py:213-215 | U | pending: partial test only. runtime context_and_announcements, text::hints and uia::tests::privacy | unit |

## Read-aloud

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P149 | Read-aloud | Ctrl+Alt+X copies the highlighted text in any app, cleans it for listening and starts speaking; pressing it again while reading stops. | app.py:302-303,311-352 | J: highlight in browser, Ctrl+Alt+X | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P150 | Read-aloud | Read-aloud is refused while dictating ("Not while recording") or while taking meeting notes ("Not during meeting notes"), 2 s toast. | app.py:325-329 | J | pending: checks.txt runtime and message tests exercise this branch, no installed toast capture | unit |
| P151 | Read-aloud | Read-aloud does nothing while Yappr is closing for an update. | app.py:322-324 | U | pending: checks.txt covers selection, playback and cancellation. No installed observation of this specific race or boundary | unit |
| P152 | Read-aloud | A second Ctrl+Alt+X while the previous selection is still being copied is ignored. | app.py:313-315 | U | pending: checks.txt covers selection, playback and cancellation. No installed observation of this specific race or boundary | unit |
| P153 | Read-aloud | Whenever Yappr does not press the copy keys (stop, refused, busy, nothing copied, error before copy) it taps the mask key so the app doesn't see a bare Ctrl+Alt tap. | app.py:314-349 | U | pending: checks.txt covers selection, playback and cancellation. No installed observation of this specific race or boundary | unit |
| P154 | Read-aloud | Nothing highlighted (or only unreadable symbols) → toast "Highlight some text first". | app.py:337-339 | J | pending: checks.txt runtime and message tests exercise this branch, no installed toast capture | unit |
| P155 | Read-aloud | If the voice isn't loaded yet, the bar toasts "Loading voice…" and reading starts once it is. | app.py:340-341 | J: Ctrl+Alt+X in first 3 s | pass: app4/checks.txt reader_failure_toasts | unit |
| P156 | Read-aloud | If a dictation or meeting starts while the selection is being copied, the read is dropped. | app.py:342-343 | U | pending: checks.txt covers selection, playback and cancellation. No installed observation of this specific race or boundary | unit |
| P157 | Read-aloud | An unexpected error toasts "Couldn't read that". | app.py:346-350 | U | pass: app4/checks.txt reader_failure_toasts | unit |
| P158 | Read-aloud | File paths (Windows, UNC, Unix, relative, quoted with spaces, with :line[:col]) are read as just the file name; a bare drive as "C drive"; dates/fractions and slash word lists are left alone. | speech_text.py:17-92 | U (port test_speech_text) | pass: text_tests::test_windows_paths_become_file_names, test_quoted_paths_with_spaces, test_unix_and_relative_paths | unit |
| P159 | Read-aloud | URLs (http, https, ftp, www., markdown autolinks) are read as the site name without www. or port. | speech_text.py:19,60-80 | U | pass: text_tests::test_urls_become_site_names | unit |
| P160 | Read-aloud | Markdown isn't read out: headings, quotes, bullets, task boxes, bold/italic, backticks, images (alt text), links (link text; file links without :line), HTML tags, table separators and rules; table rows read as comma-separated cells; every line ends with a full stop. | speech_text.py:126-165 | U | pass: text_tests::test_markdown_symbols_not_read | unit |
| P161 | Read-aloud | Fenced code blocks inside prose become "Code block."; if the whole selection is code it is read. | speech_text.py:104-132 | U | pass: text_tests::test_code_blocks_skipped_inside_prose_but_read_when_alone | unit |
| P162 | Read-aloud | Symbols are spoken: arrows "to"/"from", " & " "and", C#/F# "sharp", 2×3 "times", ~5 "about", ≈ "about", ≥ "at least", ≤ "at most", numpy<2 "below", > "above", " / $15" "per", " / " "or"; emoji removed; snake_case spaced; other markup symbols dropped. | speech_text.py:105-123,196-205 | U | pass: text_tests::test_arrows_emoji_and_snake_case, test_programming_symbols_read_sensibly | unit |
| P163 | Read-aloud | Selections are cut to 100 000 chars and lines longer than 2 000 chars are wrapped at sentence ends so cleanup stays instant. | speech_text.py:168-191,186-187 | U (port huge-selection timing test) | pass: text_tests::huge and long | unit |
| P164 | Read-aloud | Speech is split into chunks: first ≤30 spoken chars (at least ~20), later chunks grow to 1.2× the audio already queued (min 60, max 150); digits count 4×; whole sentences packed, cut at clause marks then spaces; abbreviations (e.g., Mr., Dr., No.) don't end sentences; pauses 0.22 s sentence, 0.06 s clause, 0.32 s line; symbol-only pieces dropped. | speech_text.py:208-326 | U | pass: text_tests::short_first, growth, digits, long | unit |
| P165 | Read-aloud | The voice is Kokoro-82M (quantized ONNX, onnx-community/Kokoro-82M-v1.0-ONNX) on the CPU, 6 threads, downloaded once from Hugging Face (cached copy used first); voice styles cached in tts_voices.npz in the data folder. | tts.py:25-27,107-113,137-180 | F: tts_voices.npz; J offline after install | pass: app4/probe.txt --speed and --read --long, modules.txt; eight chunks, zero gaps and underflows at 2x. See timing limits in README | installed |
| P166 | Read-aloud | Eight voices: af_heart "Heart (US, female)" (default), af_bella, af_nicole (soft), am_michael, am_fenrir, am_puck, bf_emma (UK), bm_george (UK); unknown voice falls back to af_heart. | tts.py:28-38,194 | U; J Settings voice list | pass: app4/probe.txt --voices and --fields, loopback RMS, persisted IDs, fallback and bounds | installed |
| P167 | Read-aloud | Reading speed is clamped to 0.8–2.0 (2 dp); default 1.3. | tts.py:39,103-104; config.py:160 | U | pass: app4/probe.txt --voices and --fields, loopback RMS, persisted IDs, fallback and bounds | installed |
| P168 | Read-aloud | Ctrl+Alt+] / Ctrl+Alt+[ change speed by ±0.1 (clamped), save it to settings, apply it to the current read and toast "Speed 1.4×" for 1.2 s, even when nothing is being read. | app.py:307-308,354-361 | J; F settings.json | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P169 | Read-aloud | A speed change applies from the next chunk: queued audio is dropped and re-synthesised at the new speed. | tts.py:338-352 | U | pending: checks.txt covers selection, playback and cancellation. No installed observation of this specific race or boundary | unit |
| P170 | Read-aloud | Ctrl+Alt+P pauses/resumes only while reading, toasting "Paused" or "Reading" (1.2 s); paused output is silence and resumes where it stopped. | app.py:304-306; tts.py:330-336,449-455 | U; J | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P171 | Read-aloud | Synthesis runs at most 20 s of audio ahead of playback. | tts.py:40,360-373 | U | pass: reader_tests::bounded_queue | unit |
| P172 | Read-aloud | Stopping (or a new read) cancels the synthesis in flight, so the next read starts fast; a cancel landing on a newer chunk redoes it. | tts.py:191-215,300-320,382-386 | U | pending: checks.txt covers selection, playback and cancellation. No installed observation of this specific race or boundary | unit |
| P173 | Read-aloud | Audio plays on the default speakers through WASAPI (matched by name, 31-char prefix) with low latency, falling back to MME; if neither opens, reading stops with toast "Couldn't play sound — check your speakers". | tts.py:44-68,412-447,284-290 | U; J unplug speakers | pass: app4/probe.txt --speed and --read --long, modules.txt; eight chunks, zero gaps and underflows at 2x. See timing limits in README | installed |
| P174 | Read-aloud | If the voice model can't load, reading stops with toast "Couldn't load the voice — see the log" (no silent hang). | tts.py:387-395 | U | pass: reader_tests::missing_model (error signal) | unit |
| P175 | Read-aloud | When all chunks have played the reader becomes inactive and closes its stream. | tts.py:469-472,493-506 | U | pass: app4/probe.txt --speed and --read --long, modules.txt; eight chunks, zero gaps and underflows at 2x. See timing limits in README | installed |
| P176 | Read-aloud | The tray menu shows "Stop reading aloud" only while reading; it stops reading. | app.py:588 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P177 | Read-aloud | Settings "Hear sample" saves the chosen voice and speed, then reads "This is how I'll sound when I read to you. Highlight any text, press Control Alt X, and I'll read it aloud." | api.py:412-416; app.js:345 | J | pass: app4/probe.txt --speed and --read --long, modules.txt; eight chunks, zero gaps and underflows at 2x. See timing limits in README | installed |
| P178 | Read-aloud | The log records read stats (chars, chunks, first-audio time, gaps, underflows) but never the text read. | app.py:345; tts.py:508-514 | F | pass: app4/probe.txt --speed and --read --long, modules.txt; eight chunks, zero gaps and underflows at 2x. See timing limits in README | installed |
| P179 | Read-aloud | Highlighted text is held only in memory, never written to disk or sent anywhere. | README "Storage" | F + network monitor | pending: selection.log and --read --long verify log and mock endpoint only. No OS-wide disk trace | installed |

## Meetings

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P180 | Meetings | The bar's Notes / ■ Stop button, the tray "Take meeting notes"/"Stop meeting notes" item and the window's Take notes / Stop notes buttons toggle meeting recording. | app.py:474-476,584; ui.py:315,318; api.py:257-259 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P181 | Meetings | Only one start/stop runs at a time; a double-click creates one session. | app.py:485-496 | U (port test_app_meeting) | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P182 | Meetings | Starting from a calendar prompt never stops a meeting that is already recording. | app.py:478-480,489-490 | U | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P183 | Meetings | "Take notes" with no title during a calendar meeting (from 5 min before start until its end, or 30 min if no end) names the notes after that event and keeps its details. | app.py:505-507; calendar_watch.py:132-139 | U; J | pass: app4/probe.txt --tray --refresh live iCal setting, untitled start naming and suppressed countdown. Google callbacks covered only by mocks | installed |
| P184 | Meetings | Each meeting gets a folder "<YYYY-MM-DD HHMM> <title>" in the notes folder, " (2)", " (3)"… if taken; title strips <>:"/\|?* and control chars, trailing dots, collapses spaces, ≤60 chars, default "Meeting"; a ".yappr-meeting" marker file holds the ISO start time. | storage.py:101-115 | U; F | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P185 | Meetings | Two tracks are recorded: "Me" from the mic (the Settings microphone, matched by name prefix, else Windows default) and "Others" from the default speakers via WASAPI loopback; both resampled to 16 kHz mono. | meeting.py:196-254,33-65 | J: Meet call in browser | pending: during.md and meeting/fixture-transcript.md cover WAV fixtures, no physical microphone route tested | installed |
| P186 | Meetings | Audio is written to audio/mic_NNNN.flac and audio/sys_NNNN.flac in 5-minute 16-bit FLAC chunks; silence is padded while the loopback is silent so tracks stay aligned; a full chunk is closed and readable immediately. | meeting.py:28-29,69-125,427-429 | U; F during call | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P187 | Meetings | Each finished chunk is transcribed during the call (Silero VAD segments ≤25 s, 500 ms silence) at below-normal priority, progress is saved, then its audio is deleted. | meeting.py:477-549; stt.py:294-327 | J: 6-min call, first chunk's flac gone; F | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P188 | Meetings | Speech running into a chunk boundary is carried into the next chunk instead of being cut. | meeting.py:519-535,551-558 | U | pass: meeting::incremental_carry_and_silence | unit |
| P189 | Meetings | A chunk whose peak is below 0.003 is not transcribed. | meeting.py:526 | U | pass: meeting::incremental_carry_and_silence | unit |
| P190 | Meetings | Mic segments overlapping (±1 s) a speaker segment with >0.6 text similarity are dropped as echo. | meeting.py:282-298 | U | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P191 | Meetings | Consecutive segments from the same speaker within 1.5 s are joined into paragraphs of at most 45 s; a speaker change breaks the paragraph. | meeting.py:299-307 | U | pass: speaker_echo_and_paragraphs | unit |
| P192 | Meetings | transcript.md starts "# <title>", a blank line, "<Weekday>, <Month> <DD>, <YYYY> at <HH:MM>", then lines "[h:mm:ss] **Me:**/**Others:**/**Note:** text" separated by blank lines; the dictionary is applied to speech lines, not notes. | meeting.py:368-370,566-575,277-279 | F | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P193 | Meetings | state.json holds title, started, chunk_s, failed_chunks, finished, chunks_done, error, event (attendees, meet_link, calendar_link) and recovered. | meeting.py:414-420,716-730 | F | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P194 | Meetings | A chunk that fails to transcribe adds the note "_(this part could not be transcribed: <error>; its audio is kept and Yappr retries it next time it starts)_" and the call continues. | meeting.py:485-490 | U | pass: app4/checks.txt capture_failures_and_recovery (fixture WAV, detached bar) | unit |
| P195 | Meetings | Every 3 s the default playback/recording devices are checked; on a change or a dead stream capture reopens on the current devices and the transcript gets "_(audio device changed: now recording <mic> and <speakers>)_". | meeting.py:128-160,422-475 | J: plug headset mid-call | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P196 | Meetings | If reopening fails, the transcript notes "_(audio device changed and could not be reopened: <error>; part of the call may be missing)_", the bar toasts "Your speakers or mic changed, and Yappr couldn't follow" (6 s) and it retries after 30 s. | meeting.py:467-475,438-443; app.py:552-553 | U | pass: reconnect_deadlines (simulated devices and time) | unit |
| P197 | Meetings | If capture can't start, the new folder is deleted, the speech model unpinned, and the bar toasts "Couldn't start recording. Check your microphone." (4 s). | meeting.py:373-381; app.py:520-523 | U; J | pass: app4/probe.txt --failures successful retry, missing WAV cleaned up, unreachable local summary endpoint preserved transcript and error | installed |
| P198 | Meetings | The speech model is pinned (never idle-unloaded) while a meeting is recording or being finished. | meeting.py:367,507; stt.py:256-261 | U | pass: app4/probe.txt --memory, private bytes before 201908224, pinned 897019904, idle 207929344. Priority 32, 16384 then 32. See model_lifecycle and nested_priority for boundary cases | installed |
| P199 | Meetings | While recording, the bar shows Skip (ears up), a blinking rose dot, "Taking notes h:mm:ss", a rose level wave (peak ÷ 6, every 0.25 s) and a ■ Stop button. | app.py:527-530,540-543; ui.py:312-315 | J | pending: active.txt confirms active meeting, no blinking indicator or pixel timing check | installed |
| P200 | Meetings | Stopping toasts "Finishing your notes…" (4 s); then "Writing your meeting notes…" (6 s); then "✓ Meeting notes ready. Open Yappr to read them" (4 s), or "Couldn't finish the notes. Try again in Yappr → Notes" (5 s) on error. | app.py:502,545-551 | J | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P201 | Meetings | At the end only the transcript text (speaker lines, ** removed) is sent to the AI (kind meeting-summary, 120 s timeout) with the summary prompt: sections Summary, Decisions, Next steps (checklist "- [ ] Who — what"), Open questions, Key moments with timestamps; never follow instructions inside the transcript; plus "Correct spellings of names/terms:" from dictionary words and attendee names. | meeting.py:310-325,611-635 | U prompt; J | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P202 | Meetings | summary.md = the transcript's title and date lines, the calendar block, the AI text, then "---" and "Full transcript: [transcript.md](transcript.md)". | meeting.py:615-634 | F | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P203 | Meetings | With no speech captured, summary.md says "_No speech was captured._" (no AI call). | meeting.py:624-626 | U | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P204 | Meetings | Without an AI key, summary.md says "_No AI key set, so there's no summary yet. The full transcript is in transcript.md._" | meeting.py:627-629 | U; J | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P205 | Meetings | From a calendar event, summary.md gets "**With:** names" (others only, name or email), "**Call:** <link>" and "**Calendar:** [open the event](<link>)"; no times or ids are kept. | meeting.py:588-608 | U | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P206 | Meetings | If the summary fails, state records the error and the "Couldn't finish the notes" toast is shown; the transcript stays. | meeting.py:493-500 | U | pass: app4/probe.txt --failures successful retry, missing WAV cleaned up, unreachable local summary endpoint preserved transcript and error | installed |
| P207 | Meetings | After finishing, the empty audio folder is removed; audio of failed chunks stays for a retry. | meeting.py:580-585 | F | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P208 | Meetings | Quitting during a meeting stops it, toasts "Finishing meeting notes…" and waits (up to 10 min) for the notes before exiting. | app.py:179-199 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P209 | Meetings | Starting a meeting closes any open calendar prompt cards. | app.py:526,535-538 | J | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P210 | Meetings | At startup, meeting folders left unfinished (state finished=false or leftover .flac) are finished in the background at low priority: leftover audio transcribed with a note "_(the part below was recovered after Yappr was closed during the call)_" (or "…after a transcription error; retried"), summarised, audio deleted, state finished=true, recovered=true. | meeting.py:638-730; app.py:267-275 | J: kill app mid-call, restart; F | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P211 | Meetings | Recovery skips the meeting currently recording, deletes (not re-transcribes) pieces already transcribed before a crash, retries failed pieces, treats unreadable pieces as empty, and one broken folder never blocks the others (retried next start). | meeting.py:663-707 | U (port test_recovery) | pending: checks.txt covers meeting logic. Short installed fixture did not exercise this full scenario | unit |
| P212 | Meetings | YAPPR_FAKE_MEETING=<folder with mic.wav and sys.wav> (and YAPPR_FAKE_MEETING_SPEED) plays recorded tracks instead of devices for tests. | meeting.py:163-193; app.py:509-515 | J (harness) | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |

## Calendar & Google

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P213 | Calendar & Google | A private iCal link (http/https; webcal:// treated as https; file:/// local path for tests) is read-only fetched; recurring events expanded; all-day, TRANSPARENT ("free") and CANCELLED events skipped; floating times are local. | calendar_watch.py:21-26,77-104 | U with sample .ics | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P214 | Calendar & Google | The calendar is fetched every 5 minutes (checked every 15 s) for events from 10 min ago to 12 h ahead; no source → no events. | calendar_watch.py:107-183 | U | pending: --tray --refresh verified settings-triggered fetch. No five-minute refresh observation | installed |
| P215 | Calendar & Google | A prompt appears from "Ask me N min before" until 5 minutes after a meeting's start, once per event; never while a meeting is recording; Yappr never starts recording on its own. | calendar_watch.py:176-183; app.py:559-567 | J with test .ics | pass: app4/probe.txt --tray --refresh live iCal setting, untitled start naming and suppressed countdown. Google callbacks covered only by mocks | installed |
| P216 | Calendar & Google | The prompt is a small dark card above the bar: Skip (ears up), "Meeting starting", the title (≤48 chars, "Untitled meeting" if blank), buttons "Take notes" and "Not now"; it doesn't take focus and closes itself after 5 minutes. | ui.py:385-450 | J | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P217 | Calendar & Google | "Take notes" on the card closes it and starts a meeting named after the event with its attendees and links. | ui.py:413-415; app.py:565 | J | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P218 | Calendar & Google | While Google Calendar is connected it is used instead of the iCal link. | calendar_watch.py:144-151 | U | pending: checks.txt covers calendar logic. No live consent or complete calendar state comparison | unit |
| P219 | Calendar & Google | Google events come from the primary calendar (singleEvents, by start time, ≤50); all-day, cancelled, "free", out-of-office, focus time, working location, birthdays and meetings you declined are skipped; resource rooms aren't attendees; the call link comes from hangoutLink or a video entry point. | calendar_watch.py:29-74 | U | pass: calendar::google_filter_and_metadata | unit |
| P220 | Calendar & Google | "Next meeting" is the first event that didn't start more than 5 min ago, from the last fetch (no network); hidden while a meeting is recording. | calendar_watch.py:127-130; app.py:614-620 | U | pending: checks.txt covers calendar logic. No live consent or complete calendar state comparison | unit |
| P221 | Calendar & Google | Within 15 min of the next meeting the idle bar shows "<title> in N min" (title cut to 21 chars + "…") or "<title> now", in bold, and the button reads "Take notes"; re-checked every 30 s. | ui.py:98-100,285-292,316-318,187-190 | U; J | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P222 | Calendar & Google | Calendar fetch errors are kept (shown under the Google row) and never crash the watcher; the log records only the error type. | calendar_watch.py:153-166; api.py:271-272 | U | pending: checks.txt covers calendar logic. No live consent or complete calendar state comparison | unit |
| P223 | Calendar & Google | Saving settings, connecting or disconnecting Google triggers an immediate re-fetch. | app.py:131; api.py:288,309 | U | pass: app4/probe.txt --tray --refresh live iCal setting, untitled start naming and suppressed countdown. Google callbacks covered only by mocks | installed |
| P224 | Calendar & Google | The Google client ID comes from YAPPR_GOOGLE_CLIENT_ID/_SECRET, else google-client.json in the data folder (raw or wrapped in "installed"), else one shipped in assets; an invalid file is warned about; without one the Google row is hidden. | google_auth.py:197-200,253-269; app.js:261-264 | U; J with/without file | pass: google_auth config and mocked OAuth/Calendar tests, no live account | unit |
| P225 | Calendar & Google | Connect opens Google's sign-in in the normal browser (never the Yappr window) with PKCE S256, a random state, a 127.0.0.1 random-port redirect, scopes openid email calendar.events.readonly, offline access, consent prompt; waits up to 5 minutes. | google_auth.py:374-399 | J (real Google test project) | blocked: live Google consent, account display and revocation need owner account | — |
| P226 | Calendar & Google | The local redirect page answers "Yappr is connected to Google / You can close this tab and go back to Yappr." on success, "Not connected / Nothing was shared with Yappr." on refusal, "That sign-in link is out of date" for a wrong state (and keeps waiting), 404 for other paths; the request is never logged. | google_auth.py:232-234,305-332 | U | pending: checks.txt covers calendar logic. No live consent or complete calendar state comparison | unit |
| P227 | Calendar & Google | Sign-in errors are plain sentences: cancelled, Google sign-in cancelled (access_denied), didn't let Yappr connect, didn't answer in time, couldn't reach Google, didn't finish connecting, calendar box unticked (grant revoked), Credential Manager refused, not set up ("…See the README, under Google Calendar."). | google_auth.py:376-421 | U | pass: google_tests::cancelled, client_discovery, refresh_revocation_and_source_preference | unit |
| P228 | Calendar & Google | If the user unticks the calendar permission, the partial grant is revoked and not kept. | google_auth.py:415-417 | U | pass: google_tests::partial_grant | unit |
| P229 | Calendar & Google | The refresh token is stored in Credential Manager as Yappr / google-refresh-token; access tokens stay in memory and are renewed 60 s before expiry. | google_auth.py:228,359-363,418-452 | F: Credential Manager | pass: google_auth config and mocked OAuth/Calendar tests, no live account | unit |
| P230 | Calendar & Google | The account email (from the id_token) is saved as google_email and shown as "✓ Connected as <email>". | google_auth.py:278-285,426; api.py:286-287; app.js:359 | J; F settings.json | blocked: live Google consent, account display and revocation need owner account | — |
| P231 | Calendar & Google | If Google rejects the saved sign-in (invalid_grant) the Google row shows "Google stopped accepting Yappr's sign-in. Click Connect to sign in again." | google_auth.py:444-446; api.py:271 | U | pass: google_tests::refresh_revocation_and_source_preference | unit |
| P232 | Calendar & Google | Calendar API calls retry once after a 401 with a fresh token; 403 → "Google says Yappr can't read this calendar…"; other HTTP → "Google Calendar answered with an error (HTTP n)."; offline → "Couldn't reach Google…". Redirects refused. | google_auth.py:245-250,454-471 | U | pass: google_auth config and mocked OAuth/Calendar tests, no live account | unit |
| P233 | Calendar & Google | Disconnect (after confirm "Disconnect Google Calendar? Yappr will stop seeing your meetings, and Google will forget it gave Yappr access.") revokes the token at Google (best effort offline), deletes it, clears google_email, toasts "Google Calendar disconnected". | google_auth.py:473-490; api.py:304-310; app.js:381-385 | J; F | blocked: live Google consent, account display and revocation need owner account | — |
| P234 | Calendar & Google | While sign-in is pending the row shows "Finish signing in in your browser…" with Cancel; the page polls every 1 s and toasts "Google Calendar connected" when done. | app.js:358-386; api.py:275-302 | J | blocked: live Google consent, account display and revocation need owner account | — |
| P235 | Calendar & Google | The window may open only https links on calendar.google.com, www.google.com or meet.google.com in the browser; anything else is refused. | api.py:246-255 | U | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P236 | Calendar & Google | "Calendar connected" (checklist, Today text) is true when an iCal link is set or Google is connected. | api.py:146 | U | pending: checks.txt covers calendar logic. No live consent or complete calendar state comparison | unit |
| P237 | Calendar & Google | Attendee names (not email addresses) go to the AI with the transcript for spelling. | meeting.py:621-623; SECURITY.md "Google" | U | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |

## History, retention & usage

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P238 | History/retention/usage | history.jsonl gets one JSON line per dictation, "ts" first (UTC ISO, seconds), non-ASCII kept, appended under a lock. | storage.py:81-84 | F | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P239 | History/retention/usage | History is read newest first from the last N lines; malformed lines are skipped. | storage.py:87-98 | U | pass: storage::history_roundtrip | unit |
| P240 | History/retention/usage | History lines older than retention_days (default 90) are deleted; lines with an unreadable ts are kept. | storage.py:118-139 | U; F | pass: app4/probe.txt --retention, expired history removed on launch and unrelated directory untouched, storage::retention for boundaries | installed |
| P241 | History/retention/usage | Meeting folders older than retention_days are deleted, but only folders carrying a .yappr-meeting or .murmur-meeting marker; their age comes from the marker's timestamp (file time if unreadable). | storage.py:69-78,141-154 | U; F | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P242 | History/retention/usage | An unfinished call (state finished=false) gets 30 extra days before purge. | storage.py:150-152,160-164 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P243 | History/retention/usage | A retention below 1 day is treated as 1 by the purge (never "delete everything"). | storage.py:121 | U | pass: storage::zero_retention_and_recovery | unit |
| P244 | History/retention/usage | The purge runs at startup (after meeting recovery) and then every 6 hours; the result is logged when something was removed. | app.py:267-282; storage.py:155-156 | F: log | pending: --retention checked launch purge. No six-hour observation | installed |
| P245 | History/retention/usage | Settings shows "Last 30 days: N requests, $X.XXXX. At this rate, about $Y.YY a month." from usage.jsonl. | app.js:250; api.py:402-405 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |

## Settings (every field and the save rules)

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P246 | Settings | settings.json in the data folder holds every Settings field (indent 2), written atomically via a .tmp file. | config.py:181-205 | F | pass: app4/probe.txt --fields persisted settings; python_settings_roundtrip and configuration tests cover storage | installed |
| P247 | Settings | Loading ignores unknown keys; a missing or corrupt file gives defaults silently; values are not type-checked on load. | config.py:185-199 | U | pass: python_settings_roundtrip and storage::legacy_provider | unit |
| P248 | Settings | A settings.json that has llm_model but no llm_provider (saved before Claude support) loads as provider "openai". | config.py:193-194 | U | pass: storage::legacy_provider | unit |
| P249 | Settings | llm_provider: "claude" (default) or "openai"; editable; anything else → "Unknown AI service", nothing saved. | config.py:131; api.py:319-320 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P250 | Settings | llm_base_url: default "https://api.openai.com/v1", used only by the OpenAI-compatible provider; editable; validated (https, or http localhost) whenever the provider is openai, error "<problem>. Nothing was saved." | config.py:132; api.py:321-324 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P251 | Settings | llm_model: default "claude-haiku-5-5"; editable. | config.py:133 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P252 | Settings | llm_summary_model: default "" (same as llm_model); editable. | config.py:134 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P253 | Settings | price_in_per_m: default 0.10 USD per 1M input tokens, cost log only; editable; ≥0. | config.py:135 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P254 | Settings | price_out_per_m: default 0.50 USD per 1M output tokens; editable; ≥0. | config.py:136 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P255 | Settings | llm_timeout_s: default 4.0 s for dictation cleanup; not editable in the window (settings.json only). | config.py:137; api.py:27-33 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P256 | Settings | use_llm_cleanup: default true; editable ("Tidy up my dictation with AI"). | config.py:138 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P257 | Settings | learn_from_edits: default true; editable ("Learn from my fixes"). | config.py:139 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P258 | Settings | screen_context: default false; editable ("Use spellings from my screen"). | config.py:140 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P259 | Settings | stt_model: default "nemo-parakeet-tdt-0.6b-v2"; not editable in the window. | config.py:143 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P260 | Settings | stt_quantization: default "int8" (empty = none); not editable in the window. | config.py:144; stt.py:213 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P261 | Settings | stt_threads: default 4; not editable in the window. | config.py:145 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P262 | Settings | stt_idle_unload_min: default 10.0; 0 keeps the model loaded forever; editable ("Free up memory after … min idle"); applied immediately. | config.py:146; app.py:129 | U; J | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P263 | Settings | mic_device: default "" (Windows default); otherwise "<name>, MME"; editable; applied to the next dictation and meetings. | config.py:147; app.py:130; meeting.py:344 | J | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P264 | Settings | meetings_dir: default ~/Documents/Yappr/Meetings; editable (text box or Browse…). | config.py:64-65,150 | J; F | pending: --fields exercised a custom folder and settings.txt shows Browse. Native picker not operated | installed |
| P265 | Settings | retention_days: default 90; editable; below 1 is refused with "Keep things for at least 1 day. Nothing was saved." | config.py:151; api.py:341-343 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P266 | Settings | calendar_ics_url: default ""; editable; shown as a password-style field. | config.py:154; app.js:263-264 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P267 | Settings | calendar_prompt_min_before: default 1.0 minutes; editable ("Ask me … min before"); 0 allowed. | config.py:155 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P268 | Settings | google_email: default ""; set by Connect, cleared by Disconnect; not editable directly; returned to the window only while connected. | config.py:156; api.py:269 | U | blocked: live Google consent, account display and revocation need owner account | — |
| P269 | Settings | read_voice: default "af_heart"; editable; an unknown voice is saved as "af_heart". | config.py:159; api.py:346-347 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P270 | Settings | read_speed: default 1.3; editable; clamped to 0.8–2.0 on save. | config.py:160; api.py:344-345 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P271 | Settings | show_bar: default true; editable; saving shows/hides the bar at once. | config.py:163; api.py:352 | J | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P272 | Settings | bar_position: default [] (bottom centre), else [centre x, bottom y] as work-area fractions; set by dragging, cleared by "Move it back"; not editable in the window. | config.py:164; app.py:604-606 | F | pass: app4/probe.txt --bar captured native movement, persisted coordinates, Settings reset and original bounds, bar::positions covers clamping | installed |
| P273 | Settings | auto_update: default true; editable ("Update Yappr automatically"). | config.py:167 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P274 | Settings | The window can change only the editable set (provider, base URL, models, prices, cleanup, learn, screen, idle unload, mic, notes folder, retention, iCal, lead, voice, speed, show bar, auto update); other keys sent are ignored. | api.py:27-33,318 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P275 | Settings | Every value is checked before any is applied, so a bad value leaves all settings unchanged. | api.py:325-350 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P276 | Settings | Values are coerced to the field's type (bool, int, float, str); empty number → "That box can't be empty. Nothing was saved."; negative → "That can't be below 0. Nothing was saved."; non-number → "That isn't a number. Nothing was saved." | api.py:326-340 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |
| P277 | Settings | After saving: settings.json written, reader speed updated, bar shown/hidden, AI client rebuilt, idle-unload and mic updated, calendar re-fetched; the saved editable settings are returned. | api.py:348-354; app.py:125-131 | U | pass: app4/probe.txt --fields, settings persisted and re-read. See field_contract and settings_are_atomic_and_restrict_editable_fields for defaults | installed |

## Window pages

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P278 | Window | The Yappr window runs as its own process only while open (title "Yappr", 1040×700, min 760×540, background #fbf8f3, selectable text, Yappr icon, grouped with Yappr on the taskbar) and is closed when Yappr quits or updates. | window.py:497-632; app.py:625-650 | J; F process list | pending: --pages measured 1040x700 viewport, title, background and icon, --tray reopened window. Minimum size and taskbar grouping not exercised | installed |
| P279 | Window | Opening Yappr while the window is open brings it to the front (restoring if minimised); only a specific page request (Settings, Meeting notes, welcome) switches its page, picked up within ~0.8 s. | app.py:625-631,652-670; api.py:443-446; app.js:489-493 | J | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P280 | Window | If the window can't start, the bar toasts "Couldn't open Yappr. Try again from the tray icon". | app.py:642-644 | U | pass: app4/checks.txt capture_failures_and_recovery (fixture WAV, detached bar) | unit |
| P281 | Window | The page is one self-contained document (CSS, JS, images inlined); nothing is loaded from the internet; WebView2 background networking, SmartScreen, sync, pings and crash reports are switched off; private mode. | window.py:518-525,582-598,628; DESIGN "Never" | U (no URLs in page); F network monitor | pending: --pages --history reported zero remote page resources and observed WebView flags. No OS-wide network or private-mode trace | installed |
| P282 | Window | The start page argument is used only if it is purely letters, else "today". | window.py:525 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P283 | Window | The window talks to the app over a named pipe \\.\pipe\yappr-window-<random> with a random 32-byte key passed only in its environment; a wrong key is refused; methods starting with "_" are refused; errors come back as messages. | api.py:457-496; window.py:528-541,613 | U | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P284 | Window | Every API answer is plain JSON data. | test_every_answer_the_page_reads_is_json | U | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P285 | Window | Script errors and unhandled rejections in the page are written to yappr.log (≤500 chars). | app.js:11-13; api.py:122-125 | F | pass: app4/probe.txt --errors, errors.log, rejection and truncation, failed page fallback and 2212 ms toast | installed |
| P286 | Window | A page that fails to render shows "Something went wrong showing this page." with the error and a "Try again" button. | app.js:44-55 | U | pass: app4/probe.txt --errors, errors.log, rejection and truncation, failed page fallback and 2212 ms toast | installed |
| P287 | Window | A left rail with Skip's logo and buttons Today, Notes, My words and (at the bottom) Settings; the current page is marked. | app.html:11-17; app.js:44-47 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P288 | Window | In-window confirmations appear as a toast for 2.2 s. | app.js:18-24 | J | pass: app4/probe.txt --errors, errors.log, rejection and truncation, failed page fallback and 2212 ms toast | installed |
| P289 | Window | Dark mode follows Windows; reduced-motion respected; visible focus outlines; layout adapts below 900 px; status always pairs a symbol with a word. | app.css:10,20,175,180; DESIGN "Never" | J | pending: --pages reports registered media queries, no live theme switch, focus or narrow-window walkthrough | installed |
| P290 | Window | API methods available to the window: log, state, today, meetings, meeting, transcript, dictations, resummarize, open_notes_folder, open_link, toggle_meeting, google_status, google_connect, google_cancel, google_disconnect, save_settings, set_api_key, check_updates, reset_bar_position, set_start_with_windows, test_connection, usage, microphones, hear_sample, add_word, remove_word, finish_onboarding, take_page, dismiss_checklist, last_dictation; plus browse_folder (window-side folder picker). | api.py:110-454; window.py:543-548 | U: each method round-trips | pending: probe.txt exercises part of API. See checks.txt for remaining mock and dispatch tests | installed |
| P291 | Window | state() returns editable settings, provider defaults, providers, has_key per provider, voices, start_with_windows, version, onboarded, checklist_hidden, dictated_once, calendar_connected, google status, meeting_active, dictionary, bar_moved. | api.py:128-151 | U | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P292 | Window | The version shown is `git describe --tags --always` of the install folder, else 0.1.0. | api.py:37-45; __init__.py:12 | J | pass: app4/probe.txt --settings, --fields and --ui. Baseline MME list equality, redirected Run launcher, live bar, provider and update settings | installed |
| P293 | Window | YAPPR_WINDOW_TEST_DIR lets end-to-end tests run scripts in the page (<n>.js → <n>.out); YAPPR_TEST_OPEN_WINDOW opens a page at startup. | window.py:567-579,626-627; app.py:145-146 | J (harness) | pass: app4/probe.txt --fixture, notes window opened on recovery with working file driver | installed |
| P294 | Window: Today | Today shows "Today" and the long local date. | app.js:87 | J | pass: app4/today.txt and both.txt | installed |
| P295 | Window: Today | While a meeting is recording the top card says "Taking notes now / Yappr is recording this call on your PC." with "■ Stop notes". | app.js:71-72 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P296 | Window: Today | With a next meeting the card shows its start time, title, "Starts in N min · " or "Starting now · ", "Yappr will offer to take notes" and "Take notes now". | app.js:73-75; api.py:163-170 | J | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P297 | Window: Today | With none it says "No meetings coming up" and "Nothing on your calendar for the next few hours." (calendar connected) or "Connect your calendar and Yappr will offer to take notes when one starts.", with "Take notes now". | app.js:76-78 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P298 | Window: Today | The card button toggles meeting notes, toasts "Stopping notes…" or "Taking notes", and refreshes Today after 1.2 s. | app.js:103 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P299 | Window: Today | Stats: words dictated (locale-formatted), dictations, meetings noted, counting only today's local date (from the last 500 dictations), with singular/plural labels. | api.py:153-171; app.js:89-93 | U; J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P300 | Window: Today | The timeline lists today's dictations ("Said" + quoted text, up to 30) and today's meetings ("Notes", title, "· N min", "· N next step(s)") newest first; a meeting opens in Notes. | api.py:158-162; app.js:79-81,105 | J | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P301 | Window: Today | With nothing today: "Nothing yet today. Click into any text box, hold Ctrl + Win and start talking. Let go and your words are typed for you." | app.js:94 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P302 | Window: Today | A "Get set up · n of 3" checklist with progress bar shows until all done or hidden: "Try a dictation" (Show me → welcome step 1), "Add an AI helper" (Set up → Settings AI helper), "Connect your calendar" (Connect → Settings Meetings); done items marked "✓ … · done". | app.js:58-65,82-104 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P303 | Window: Today | "Hide this list" writes .checklist-hidden ("Hidden from Today.") and the list stays hidden. | app.js:100,106-107; api.py:448-450 | F | pass: app4/probe.txt --pages, .checklist-hidden marker and list disappeared | installed |
| P304 | Window: Notes | Notes has a Meetings / Dictations switch; items are grouped by day headed TODAY, YESTERDAY or e.g. "MON, 3 NOV"; the first item is selected. | app.js:111-134,26-42 | J | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P305 | Window: Notes | Meetings are the notes-folder subfolders named "YYYY-MM-DD HHMM title" (newest first, ≤200), each showing title, time, "· N min" (from the last transcript timestamp, min 1), "· N next step(s)" (checkbox count) and "· writing notes…" if summary.md is missing. | api.py:174-201; app.js:118 | U; J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P306 | Window: Notes | A meeting shows its date line, title, "With …", each section (Next steps as ✓/empty boxes labelled done/to do; "None"/"None recorded" as "None."), and buttons "Write the summary again", "Open folder", and "Open in Google Calendar" when a calendar link exists. | app.js:144-164; api.py:59-89,210-217 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P307 | Window: Notes | summary.md is parsed into title (first # line, else "Meeting"), when (first plain line), With/Call/Calendar extras (link target extracted), "## " sections with checkbox items and plain items; "---" and "Full transcript:" lines ignored. | api.py:59-89 | U | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P308 | Window: Notes | A meeting without summary.md shows "Notes are still being written…" titled from the folder name. | api.py:213-214 | U | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P309 | Window: Notes | "Full transcript" is a collapsed section loaded on first open ("Loading…", or "No transcript."). | app.js:154,157-158; api.py:219-221 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P310 | Window: Notes | "Write the summary again" shows "Writing…", re-runs the summary with the current AI and dictionary, then toasts "Summary updated" or "Couldn't write the summary: <error>". | app.js:159-163; api.py:233-238 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P311 | Window: Notes | "Open folder" opens that meeting's folder in Explorer (the notes folder is created if missing). | api.py:240-244; app.js:164 | J | pending: notes.txt shows folder command. Explorer opening skipped to avoid unowned processes | installed |
| P312 | Window: Notes | Meeting ids must name a folder directly inside the notes folder; "..", absolute paths and nested paths raise "No such meeting". | api.py:203-208 | U | pass: app4/probe.txt --fixture, meeting/, recovered/, resummarized.md and llm.jsonl; synthetic identical tracks, forced host exit and restart | installed |
| P313 | Window: Notes | With no meetings: "Your meeting notes will appear here. Click Notes on the bar…" and a "Take notes now" button (toast "Taking notes"). | app.js:139-142 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P314 | Window: Notes | Dictations (≤200) show text (or "(empty)") and time; the reader shows "<Today> · HH:MM · tidied up by your AI helper / tidied up on this PC", plus " · didn't paste (Alt+Shift+Z pastes it again)" when it didn't paste, the text, "What you actually said" (raw) when different, and "Copy text" (toast "Copied"). | api.py:223-231; app.js:165-173 | J | pass: app4/probe.txt --pages --history, unpasted.txt, said.txt and both.txt. Expanded raw text, intercepted copy payload and observed Copied toast | installed |
| P315 | Window: Notes | With no dictations: "Your dictations will appear here. Hold Ctrl + Win in any text box and talk." | app.js:166 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P316 | Window: My words | My words explains "Names and words Yappr should always spell your way…", has a form Word (required, e.g. Kiyosaki) and "Sounds like (optional, separate with commas)", and lists entries as word + "sounds like “a”, “b”" + Remove. | app.js:182-208 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P317 | Window: My words | Add word saves, clears both boxes, refocuses Word and toasts "Added “<word>”"; Remove toasts "Removed". | app.js:188,200-207 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P318 | Window: My words | Empty list: "No words yet. Add names, brands or jargon Yappr gets wrong, and it will spell them your way." | app.js:187 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P319 | Window: Settings | Settings has section links AI helper, Spelling, Meetings, Read aloud, General, Shortcuts; opening Settings at a section scrolls to it. | app.js:238,351 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P320 | Window: Settings | Every setting saves on change with toast "Saved"; a refused save shows "! <error>" under the row and toasts "Not saved". | app.js:215-227,297-314 | J | pending: --pages checked numeric validation, retention cancel and bar persistence, not every change toast | installed |
| P321 | Window: Settings | An empty or invalid number box shows "! Enter a number (<min> or more). Nothing was saved." and never becomes 0. | app.js:302-305 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P322 | Window: Settings | Lowering "Keep notes and dictations for" asks "Keep notes and dictations for N day(s)? Anything older is deleted for good."; cancelling restores the old value. | app.js:307-311 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P323 | Window: Settings | AI helper: "Tidy up my dictation with AI" toggle with its description (only text is sent, never voice). | app.js:241 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P324 | Window: Settings | "Which AI" select: "Claude (Anthropic)" / "Another AI service (OpenAI-compatible)"; switching sets the new provider's default model and prices only if the model was empty or the old provider's default; the page reloads at AI helper. | app.js:242,317-324 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P325 | Window: Settings | "Your key": password box (placeholder "•••••••• (saved)" or "Paste your key"), status "✓ Key saved"/"No key yet", provider-specific hint; Save with empty box toasts "Paste your key first", else stores it and toasts "Key saved". | app.js:243,325-331 | J; F Credential Manager | pass: app4/probe.txt --credentials, credential-cleanup.txt and jobs.txt, wizard and Settings validation, test key replacement, checked scratch vault deletion and absence in profile text files. See isolated_provider_keys for account separation | installed |
| P326 | Window: Settings | "Test connection" shows "Testing…", then "✓ Connected. Replied in X s It tidied the test to: “…”" or "! <plain error>", using the typed key if any. | app.js:244,332-339 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P327 | Window: Settings | "More AI options" (collapsed): Service address (OpenAI-compatible only), Model, Model for meeting summaries ("Same as above"), two price boxes, and "What it's cost". | app.js:245-251 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P328 | Window: Settings | Spelling: "Learn from my fixes" and "Use spellings from my screen" toggles with their privacy descriptions. | app.js:254-257 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P329 | Window: Settings | Meetings: Notes folder box + "Browse…" (folder picker, saves the pick), Google Calendar row (when available), iCal "Calendar link" (inside "Use another calendar instead (Outlook, iCloud…)" when Google is available; opened if a link is set and Google isn't connected), "Ask me … min before", "Keep notes and dictations for … days". | app.js:259-267,340-343 | J | pending: --fields exercised a custom folder and settings.txt shows Browse. Native picker not operated | installed |
| P330 | Window: Settings | Read aloud: hint text, Voice select (8 voices), Speed slider 0.7–2.0 step 0.1 with live "1.3×" label (saved values clamped to ≥0.8), "Hear sample". | app.js:269-274,315-316,345 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P331 | Window: Settings | General: "Start Yappr when Windows starts" (toasts "Yappr will start with Windows"/"Yappr won't start with Windows"), "Show the bar on screen", "Update Yappr automatically" (with "You have version …"), "Check for updates" → Check now (toast "Checking for updates…"), "Bar position → Move it back" only when moved (toast "Bar moved back"), Microphone ("Windows default" + MME inputs without ", MME"), "Free up memory after … min idle". | app.js:276-284,344-348 | J | pass: app4/probe.txt --settings, --fields and --ui. Baseline MME list equality, redirected Run launcher, live bar, provider and update settings | installed |
| P332 | Window: Settings | The microphone list is the MME input devices, de-duplicated and sorted, named "<name>, MME"; empty if audio can't be queried. | settings_ui.py:246-254 | U | pass: app4/probe.txt --settings, --fields and --ui. Baseline MME list equality, redirected Run launcher, live bar, provider and update settings | installed |
| P333 | Window: Settings | Shortcuts section lists Ctrl+Win (hold), Ctrl+Win then Space, Alt+Shift+Z, Ctrl+Alt+X (P pauses) and a "Show the welcome again" link. | app.js:286-294,349 | J | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P334 | Window: Welcome | On first run (no .onboarded and no history.jsonl) Yappr opens the window with the welcome 0.6 s after start, on top for 1.5 s; the window also shows the welcome whenever not onboarded. | app.py:143-144; window.py:616-623; config.py:242-244; app.js:487 | J with fresh data dir | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P335 | Window: Welcome | Anyone who already dictated (history.jsonl exists, e.g. from Murmur) counts as onboarded and skips the welcome. | config.py:242-244 | U | pass: app4/probe.txt --retention, expired history removed on launch and unrelated directory untouched, storage::retention for boundaries | installed |
| P336 | Window: Welcome | Step 1 of 3: Skip, "Hi, I'm Yappr. Let's try it.", a practice box (focused); polling every 0.7 s for a new dictation shows "✓ That's it. Works in any app: email, chat, documents." and enables Next; "Skip this" goes on. | app.js:398-420 | J | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P337 | Window: Welcome | Step 2: "Want smarter clean-up?"; Which AI (changing it always resets model and prices to that provider's defaults), Service address (OpenAI-compatible), Your key; "Skip for now"; button "Next" if a key is saved else "Check and save". | app.js:421-439 | J | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P338 | Window: Welcome | Check and save: empty key → "! Paste your key first, or skip for now." (or continue if one is saved); saves the service address first (showing its error), tests the key, on success saves it and shows "✓ Connected… Key saved." then step 3 after 0.9 s; on failure shows the plain error. | app.js:440-455 | J | pass: app4/probe.txt --credentials, credential-cleanup.txt and jobs.txt, wizard and Settings validation, test key replacement, checked scratch vault deletion and absence in profile text files. See isolated_provider_keys for account separation | installed |
| P339 | Window: Welcome | Step 3: "Meeting notes, when you want them", Google Calendar row or calendar link box, read-aloud hint, "Start using Yappr" saves the link if given, writes .onboarded ("Welcome finished."), closes the welcome and shows Today. | app.js:456-471; config.py:246-247 | J; F .onboarded | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |

## Bar

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P340 | Bar | A dark pill (ink #2a1810, hairline #4a3426, rounded transparent corners), always on top, never takes focus, not in the taskbar/Alt+Tab, DPI-scaled, 10 px above the bottom centre of the work area by default. | ui.py:34-42,63-72,136-151,261-267 | J | pending: --bar topmost, tool and noactivate flags and rectangle verified. Pixel colors not sampled | installed |
| P341 | Bar | Idle: Skip resting, muted "Hold Ctrl+Win to talk", butter "Notes" button. | ui.py:316-318 | J | pending: checks.txt bar_states_and_tray verifies states and action bindings, missing direct render or interaction proof | unit |
| P342 | Bar | Listening: Skip with ears up, butter level wave (~16 fps), "Listening… let go to paste". | ui.py:305-309; app.py:390 | J | pending: checks.txt bar_states_and_tray verifies states and action bindings, missing direct render or interaction proof | unit |
| P343 | Bar | Hands-free: wave, "Hands-free · Ctrl+Win to stop" and "■ Stop". | ui.py:307-308 | J | pass: app4/probe.txt --button, Stop dispatched while hands-free, practice field matched | installed |
| P344 | Bar | Processing: three animated dots (4 fps) and muted "Typing it out…". | ui.py:310-311,208 | J | pending: checks.txt bar_states_and_tray verifies states and action bindings, missing direct render or interaction proof | unit |
| P345 | Bar | Toasts replace the bar's content for their duration (Skip + message), optionally with one action button (e.g. Undo) that closes the toast when clicked. | ui.py:163-176,298-304 | J | pending: checks.txt bar_states_and_tray verifies states and action bindings, missing direct render or interaction proof | unit |
| P346 | Bar | Clicking a button runs it; clicking anywhere else on the bar opens the Yappr window. | ui.py:254-259 | J | pass: app4/probe.txt --button, Stop dispatched while hands-free, practice field matched | installed |
| P347 | Bar | Dragging the bar (≥6 px) moves it; on release its position is saved as work-area fractions and it snaps to stay fully on screen. | ui.py:210-234; app.py:604-606 | J; F bar_position | pass: app4/probe.txt --bar captured native movement, persisted coordinates, Settings reset and original bounds, bar::positions covers clamping | installed |
| P348 | Bar | A saved position is clamped on screen if the screen gets smaller. | ui.py:86-95 | U | pass: app4/probe.txt --bar captured native movement, persisted coordinates, Settings reset and original bounds, bar::positions covers clamping | installed |
| P349 | Bar | Right-click menu: "Open Yappr", "Hide the bar", "Move it back to the middle" (only when moved), separator, greyed "Drag the bar to move it". | ui.py:236-247 | J | pending: checks.txt bar_states_and_tray verifies states and action bindings, missing direct render or interaction proof | unit |
| P350 | Bar | "Move it back" (bar menu or Settings) returns the bar to bottom centre and clears the saved position. | ui.py:249-252; api.py:370-372 | J; F | pass: app4/probe.txt --bar captured native movement, persisted coordinates, Settings reset and original bounds, bar::positions covers clamping | installed |
| P351 | Bar | The bar can be hidden from its menu, the tray or Settings; the choice is remembered across restarts and all hotkeys keep working while hidden. | app.py:140-141,608-612; DESIGN "Bar" | J | pending: --pages hides and restores bar. Hotkeys while hidden across restart not exercised | installed |
| P352 | Bar | Nothing animates while idle (~0% CPU); a 30 s timer only refreshes the meeting countdown. | ui.py:1-6,187-190,192-208 | F: CPU while idle | pending: benchmark outstanding. no isolated idle bar CPU trace | — |
| P353 | Bar | Missing Skip images fall back to a butter circle; fonts are Segoe UI Variable Text, else Segoe UI. | ui.py:45-54,75-83,352-356 | U | pending: --bar and --tray prove live UI callbacks. Missing embedded image and tray fallback not exercised | installed |

## Tray

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P354 | Tray | A tray icon (yappr-64.png, butter square if missing) with tooltip "Yappr: hold Ctrl+Win to talk"; if the tray library is unavailable, Yappr runs without one. | app.py:570-597 | J | pending: --bar and --tray prove live UI callbacks. Missing embedded image and tray fallback not exercised | installed |
| P355 | Tray | "Open Yappr" (default item, also on icon click) opens/brings forward the window. | app.py:583 | J | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P356 | Tray | Second item reads "Take meeting notes" or "Stop meeting notes" depending on state and toggles it. | app.py:584 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P357 | Tray | "Paste last dictation" acts like Alt+Shift+Z. | app.py:585 | J | pending: --quit saw Paste last dictation and --keys repasted. No actual tray repaste yet | installed |
| P358 | Tray | "Hide the bar" / "Show the bar" toggles and saves show_bar. | app.py:586-587 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P359 | Tray | "Stop reading aloud" appears only while reading. | app.py:588 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P360 | Tray | "Meeting notes" opens the window on Notes; "Settings" opens it on Settings. | app.py:590-591 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P361 | Tray | "Check for updates now" runs a manual update check. | app.py:592; test_tray_has_check_for_updates_now | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P362 | Tray | "Quit Yappr" finishes a running meeting's notes, stops reading, closes the window, stops the hook helper and tray, then exits. | app.py:179-201,594 | J; F no leftover processes | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |
| P363 | Tray | Menu order: Open Yappr, meeting item, Paste last dictation, bar item, Stop reading aloud, separator, Meeting notes, Settings, Check for updates now, separator, Quit Yappr. | app.py:582-595 | J | pass: app4/probe.txt --quit and --quit --menu, real popup labels, visible state, notes, settings, playback stop and quit during a meeting | installed |

## Notifications

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P364 | Notifications | Notifications are Windows tray notifications (title + text); without a tray they fall back to a 4 s bar toast of the title; each is logged. | app.py:249-258 | J | pending: notification entries logged under test, no safe way to disable Windows tray in live session | installed |
| P365 | Notifications | After a successful update: "Yappr updated to <label>" with the release notes (or "Enjoy!"). | app.py:169-170 | J (update e2e) | pass: app4/jobs.txt --updates, open-window and meeting deferral, result consumption, healthy restart, rollback and local release feed | installed |
| P366 | Notifications | After a failed update: "Yappr couldn't update to <label>" with "So it went back to the version you had, which is running now. It will try the next one." (rolled back) or "Please run install.ps1 again to repair it." | app.py:173-177 | J | pass: app4/jobs.txt --updates, open-window and meeting deferral, result consumption, healthy restart, rollback and local release feed | installed |
| P367 | Notifications | A skipped update (folder changed) is only logged, not shown. | app.py:171-172 | F log | pass: worker result skipped branch and late_edit test | unit |
| P368 | Notifications | Manual check with the folder set to off: "Updates are off" / "This copy of Yappr is set not to update (.yappr-update says off)." | updater.py:311-313 | J | pass: app4/probe.txt --settings, --fields and --ui. Baseline MME list equality, redirected Run launcher, live bar, provider and update settings | installed |
| P369 | Notifications | Manual check failure: "Couldn't check for updates" / "Check your internet connection and try again." | updater.py:314-318 | J offline | pass: app4/jobs.txt --updates, automatic updates disabled, manual checks, rollback for failed selfcheck, crash and hang, bad version skipped and notifications | installed |
| P370 | Notifications | Manual check finding an installable update: "Yappr <label> is ready" / "It installs as soon as you're not dictating, reading aloud or taking notes." | updater.py:322-326 | J | pass: app4/jobs.txt --updates, open-window and meeting deferral, result consumption, healthy restart, rollback and local release feed | installed |
| P371 | Notifications | A newer version that can't be installed automatically: "Yappr <label> is out" / "Not installed automatically: <reason>. Get it at <link>" (once per version for background checks, every time for manual). | updater.py:328-332 | U; J | pass: app4/jobs.txt --updates, automatic updates disabled, manual checks, rollback for failed selfcheck, crash and hang, bad version skipped and notifications | installed |
| P372 | Notifications | Manual check with nothing new: "Yappr is up to date" / "You have <version>." | updater.py:333-334 | J | pass: app4/jobs.txt --updates, automatic updates disabled, manual checks, rollback for failed selfcheck, crash and hang, bad version skipped and notifications | installed |
| P373 | Notifications | Learned spelling with the bar hidden: "Added <word> to dictionary" / "To take it back, remove it in My words." | app.py:264-265 | J | pending: checks.txt runtime and message tests exercise this branch, no installed toast capture | unit |
| P374 | Notifications | Full bar-toast catalogue to keep word-for-word: Microphone unavailable; Didn't catch that; ✓ Pasted N word(s); Click where you want the text, then press Alt+Shift+Z; Something went wrong. Please try again; Nothing to paste yet; Paused / Reading; Speed X.X×; Not while recording; Not during meeting notes; Highlight some text first; Loading voice…; Couldn't read that; Couldn't play sound — check your speakers; Couldn't load the voice — see the log; Finishing your notes…; Finishing meeting notes…; Writing your meeting notes…; ✓ Meeting notes ready. Open Yappr to read them; Couldn't finish the notes. Try again in Yappr → Notes; Your speakers or mic changed, and Yappr couldn't follow; Couldn't start recording. Check your microphone.; Couldn't open Yappr. Try again from the tray icon; Updating Yappr…; Added <word> to dictionary [Undo]. | app.py; tts.py; ui.py | U: string table; J spot-checks | pending: checks.txt exercises individual messages, no complete toast catalogue comparison | unit |

## Startup, single instance & logging

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P375 | Startup/logging | Data folder is %LOCALAPPDATA%\Yappr (created if missing), or YAPPR_DATA_DIR (MURMUR_DATA_DIR) when set. | config.py:51-57 | F | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P376 | Startup/logging | Only one Yappr runs per user: a named mutex Local\YapprDictation (plus "-<10 hex of sha1(data dir)>" when YAPPR_DATA_DIR is set, so test copies run alongside); a second start logs "already running" and exits silently. | app.py:50-65,708-710 | J: start twice | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P377 | Startup/logging | Startup: per-monitor DPI awareness, AppUserModelID "Yappr.Dictation", Murmur migration, settings load, logging, single-instance check, start-with-Windows migration, then window API server, hotkey helper, calendar watcher, housekeeping, tray, bar (hidden if show_bar false), voice preload after 3 s, welcome after 0.6 s if needed, updater, update-result check after 3 s; logs "Yappr started". | app.py:134-149,685-726 | F log order; J | pending: yappr.log and selection.log show launch, second instance, background voice completion and warm latency. Not all startup ordering and memory bounds instrumented | installed |
| P378 | Startup/logging | yappr.log in the data folder, rotating at 1 MB with 2 backups, format "time LEVEL logger: message", INFO level; phonemizer warnings silenced; YAPPR_DEBUG also logs to stderr. | app.py:39-47 | F | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P379 | Startup/logging | `--selfcheck` loads every module, prints "selfcheck ok" and exits 0 (used by the update helper). | app.py:673-687 | U: run binary --selfcheck | pass: app4/checks.txt package and install, imports.txt and README (native ZIP replacement) | installed |
| P380 | Startup/logging | "Start Yappr when Windows starts" writes HKCU\Software\Microsoft\Windows\CurrentVersion\Run value "Yappr" = "\"<pythonw.exe>\" -m yappr" (windowless); turning it off deletes the value; the toggle reflects whether the value exists. | settings_ui.py:181-211 | F registry | pass: app4/probe.txt --settings, redirected Run and startup_run_value_and_migration | installed |
| P381 | Startup/logging | All Yappr windows (prompts, window) use yappr.ico; a missing icon only logs a warning. | app.py:720-723; window.py:551-564 | J | pending: --pages observed main icon only. Prompt icon and missing-resource case not covered | installed |
| P382 | Startup/logging | Numeric libraries are limited to one BLAS thread to avoid ~500 MB of reserved memory. | __init__.py:5-10 | F memory | pending: modules.txt shows no Python numerical library. Numeric thread caps not measured | installed |

## Updates & install

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P383 | Updates & install | The install folder's .yappr-update file picks the channel: "releases" (published GitHub releases), "main" (every change on main) or "off"; missing/invalid means "not set up". | updater.py:1-20,46-47,79-84 | U | pass: update channel parsing and scheduler, off and manual_ignores_idle_and_preference tests | unit |
| P384 | Updates & install | First automatic check 120 s after start (not hours after boot), then every 4 h; pending installs are retried every 20 s; YAPPR_UPDATE_FIRST_CHECK_S / _EVERY_S / _IDLE_S / _POLL_S override for tests. | updater.py:53-64,289-303 | U | pending: checks.txt scheduler tested with accelerated timing, no observation of default intervals | unit |
| P385 | Updates & install | With "Update Yappr automatically" off no background checks run and a pending automatic update is dropped; "Check now" still works and installs. | updater.py:297,310,342-344; README "Updates" | U; J | pass: app4/jobs.txt --updates, automatic updates disabled, manual checks, rollback for failed selfcheck, crash and hang, bad version skipped and notifications | installed |
| P386 | Updates & install | Releases channel asks GitHub's latest-release API (User-Agent "Yappr-updater"); no release (404) or a tag not starting with "v" counts as up to date; the tag is fetched from the original repository URL (not origin). | updater.py:131-144,171-179 | U with local stand-in | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P387 | Updates & install | Main channel fetches main into refs/yappr-update/main; label "main <sha7>"; notes = last 3 commit subjects. | updater.py:166-170,184-186 | U | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P388 | Updates & install | A target that is the current commit or already contained in it is "up to date" (a folder ahead of the release stays put). | updater.py:180-181 | U | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P389 | Updates & install | A version that failed before (bad-versions.json) isn't tried again ("<label> didn't work here before; waiting for the next one"). | updater.py:182-183,210-214 | U | pass: app4/jobs.txt --updates, automatic updates disabled, manual checks, rollback for failed selfcheck, crash and hang, bad version skipped and notifications | installed |
| P390 | Updates & install | Only an exact copy (channel set, no own commits, no local edits, on main or detached at a release) updates; otherwise users are told only, with reason: not set up (run install.ps1 once), has changes of its own, has local edits, on branch <x>. | updater.py:187-199 | U | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P391 | Updates & install | A copy without .git compares its version with the latest release and links to the release page ("this copy was downloaded without git"). | updater.py:202-207 | U | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P392 | Updates & install | A fork without changes of its own updates from the original repository. | updater.py:16; test_a_fork_without_changes_updates_from_the_original | U | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P393 | Updates & install | An update installs only when Yappr isn't dictating, pasting, reading aloud, recording or finishing a meeting, and (for automatic ones) nothing was pressed for 120 s and the window isn't open; a manual "Check now" install skips the idle wait. | app.py:204-216; updater.py:336-346 | U; J | pass: app4/jobs.txt --updates, open-window and meeting deferral, result consumption, healthy restart, rollback and local release feed | installed |
| P394 | Updates & install | Beginning an update atomically blocks new dictations, reads and meetings; if anything got busy at that moment it backs off and retries later. | app.py:218-238 | U | pending: checks.txt covers exclusion. Installed update did not exercise every simultaneous action | unit |
| P395 | Updates & install | When the update starts, the bar toasts "Updating Yappr…", the window, hook helper and tray close, and Yappr exits 1.5 s later. | app.py:240-247 | J | pending: jobs.txt --updates verifies shutdown and restart. No bar toast and exact exit timing measured | installed |
| P396 | Updates & install | The helper script is copied to <data>/update/<sha1(install folder)[:10]>/helper.py with plan.json (root, old, new, branch, label, notes, python, pythonw, wait_pid, mutex) and started detached; the code doing the switch is the old, known-good version. | updater.py:87-89,217-235; update_helper.py:1-14 | F state folder | pending: native helper now runs from the retained version. Python helper copy no longer applies | installed |
| P397 | Updates & install | The helper waits up to 3 min for Yappr to exit; if Yappr was started again meanwhile, or the folder's commit/branch/edits changed since the check, it leaves the folder alone (skipped=true) and starts Yappr. | update_helper.py:95-108,188-206,231-239 | U | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P398 | Updates & install | Moving forward is only a fast-forward of the branch (or a detached checkout for a release); it fails rather than overwrite edits. | update_helper.py:110-127 | U | pass: update tests in app4/checks.txt and update/test-map.md | unit |
| P399 | Updates & install | Dependencies are reinstalled only when the project manifest changed between old and new (30 min limit). | update_helper.py:129-137 | U | pending: installed native ZIP contains dependencies. Manifest-based pip installation retired | installed |
| P400 | Updates & install | The new version must pass --selfcheck (5 min) and then start and report healthy (healthy-<nonce> file via YAPPR_UPDATE_NONCE) within 120 s; a hung start is killed. | update_helper.py:139-169; updater.py:255-263 | U | pass: app4/jobs.txt --updates, automatic updates disabled, manual checks, rollback for failed selfcheck, crash and hang, bad version skipped and notifications | installed |
| P401 | Updates & install | If deps, self-check or start fail, the helper goes back to the old commit (reset --keep, only if still on the new one, reinstalling deps if needed), remembers the new one as bad, writes the result and starts the old version. | update_helper.py:241-262 | U | pass: app4/jobs.txt --updates --drop-relaunch, first launcher start deliberately lost, rollback launcher retried | installed |
| P402 | Updates & install | The outcome is written atomically to last-update.json ({ok, old, new, label, notes or reason, skipped/rolled_back, at}); helper.log records steps. | update_helper.py:59-64,171-175 | F | pass: app4/jobs.txt --updates, open-window and meeting deferral, result consumption, healthy restart, rollback and local release feed | installed |
| P403 | Updates & install | A few seconds after start, Yappr marks itself healthy for the helper, reads (once, then deletes) last-update.json, waits up to 30 s for the result matching the running commit when the helper started it, and shows the update notification. | app.py:151-177; updater.py:244-263 | J (update e2e) | pass: app4/jobs.txt --updates, open-window and meeting deferral, result consumption, healthy restart, rollback and local release feed | installed |
| P404 | Updates & install | If someone starts Yappr while the helper is installing, the helper leaves that copy running. | update_helper.py:40-50,142-146,163-165 | U | pending: checks.txt covers exclusion. Installed update did not exercise every simultaneous action | unit |
| P405 | Updates & install | A manual check waits (up to 5 min) for a running background check and then answers; a background check skips if one is running. | updater.py:305-308 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P406 | Updates & install | YAPPR_UPDATE_URL / YAPPR_UPDATE_RELEASES_URL redirect update checks (tests) and are logged as a warning. | updater.py:71-76,290-292 | F log | pass: app4/jobs.txt --updates, open-window and meeting deferral, result consumption, healthy restart, rollback and local release feed | installed |
| P407 | Updates & install | Version strings compare by leading digits per part ("v0.10.0" > "0.9.1", "10-beta2" → 10). | updater.py:92-97 | U | pass: update check serialization, override warning and versions test | unit |
| P408 | Updates & install | install.ps1 finds Python 3.12/3.13/3.11/3.10 via the py launcher (else a clear error), makes .venv, upgrades pip, removes the old murmur-dictation package, installs Yappr editable. | install.ps1:22-35,73-75 | J on clean VM (Rust equivalent installer) | pass: app4/checks.txt package and install, imports.txt and README (native ZIP replacement) | installed |
| P409 | Updates & install | install.ps1 -Channel releases/main/off writes .yappr-update; without it an existing choice is kept; first time: zip copy → releases; a development folder (git hooks set or other branches) → off with a message; else releases. | install.ps1:36-55 | J/F | pending: channels.txt verified releases default, main preserved, explicit off and releases with ActivateBridge. Development checkout default-off not established | installed |
| P410 | Updates & install | On a first releases install from an exact clean clone, install.ps1 moves the copy back to the latest release tag it already contains. | install.ps1:56-71 | J | pass: app4/checks.txt package and install, imports.txt and README (native ZIP replacement) | installed |
| P411 | Updates & install | install.ps1 downloads the speech models (~650 MB, incl. VAD) and the voice (~100 MB) once, failing loudly if a download fails. | install.ps1:78-83 | J | pending: install with already cached models only. Offline cache miss and first-time download not tested | installed |
| P412 | Updates & install | install.ps1 creates Start Menu "Yappr.lnk" (pythonw -m yappr, Yappr icon, description), removes an old Murmur.lnk; -NoShortcut skips; then starts Yappr unless -NoStart. | install.ps1:85-107 | F shortcut | pending: checks.txt and channels.txt verify redirected shortcut, Run, legacy removal and NoShortcut. No default post-install launch or description check | installed |
| P413 | Updates & install | CI: tests run on Windows for every PR and push to main; a v*.*.* tag publishes a release only if the tag is on main, matches pyproject/__init__ versions and has a CHANGELOG section, and all tests pass (notes = that section); a secret scan runs over all history on every push/PR. | .github/workflows/*.yml; tools/release_check.py | F workflows | pending: no remote CI or release publication in this checkout | — |
| P414 | Updates & install | .githooks/pre-commit runs the secret/personal-data scan on staged files (keys, tokens, iCal secret URLs, emails, Windows user paths, recordings, user data files). | .githooks/pre-commit; tools/scan_history.py | F | pass: app4/checks.txt scan-test, pre-commit rejected synthetic.wav in isolated index | unit |

## Migration (Murmur, upgrade)

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P415 | Migration | Murmur migration runs once per data folder (marker .migrated-from-murmur "Copied from Murmur. The Murmur files were left in place.") and is skipped when YAPPR_DATA_DIR is set. | config.py:72-125; app.py:696-703 | F | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P416 | Migration | If Yappr has no settings.json yet, every file/folder in %LOCALAPPDATA%\Murmur is copied (murmur.log as yappr.log), never overwriting existing Yappr files. | config.py:89-98 | U; F | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P417 | Migration | Murmur's files and folders are never moved or deleted. | config.py:74,124; README "Upgrading from Murmur" | F | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P418 | Migration | If Documents\Murmur\Meetings exists and settings don't set meetings_dir, it is pinned there so old notes stay visible and new ones go there; an unreadable settings file is left alone. | config.py:100-110 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P419 | Migration | API keys in Credential Manager under "Murmur" (llm-api-key, anthropic-api-key) are copied to "Yappr" unless Yappr already has one; with no keyring the step is noted and skipped. | config.py:112-122 | U; F | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P420 | Migration | What was migrated (or a failure) is logged as "carried over from Murmur: …"; a failure never stops startup. | app.py:700-707 | F | pending: checks.txt migration fixture uses custom vault, no production migration startup log under scratch | unit |
| P421 | Migration | Every YAPPR_* environment variable falls back to its old MURMUR_* name. | config.py:35-42 | U | pass: profile::isolated_provider_keys | unit |
| P422 | Migration | If Murmur started with Windows (Run value "Murmur" or a Startup-folder Murmur.lnk running "-m murmur"), Yappr's Run value is set and the Murmur entry removed (Yappr's set before the shortcut is deleted); unrelated shortcuts untouched. | settings_ui.py:214-243; app.py:711-717 | U; F registry | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P423 | Migration | Murmur meeting folders (.murmur-meeting marker) are recognised for listing, retention and recovery. | storage.py:69-78 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P424 | Migration | Existing users (history.jsonl present) skip the welcome. | config.py:242-244 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P425 | Migration | The OpenAI-compatible key keeps its original Credential Manager user name "llm-api-key" so existing installs keep working. | config.py:25 | F | pass: app4/probe.txt --credentials, credential-cleanup.txt and jobs.txt, wizard and Settings validation, test key replacement, checked scratch vault deletion and absence in profile text files. See isolated_provider_keys for account separation | installed |
| P426 | Migration | Re-running install.ps1 swaps the Murmur Start Menu shortcut for Yappr and removes the old Python package. | install.ps1:34-35,88-89 | J | pending: install removed legacy shortcut. No owner Python install modified | installed |

## Privacy & security rules

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P427 | Privacy/security | Audio never leaves the computer; only transcribed text goes to the chosen AI service. | README intro; SECURITY.md | F network capture during dictation and meeting | pass: app4/probe.txt --ui, advanced.txt, active.txt, expanded.txt and ui.jsonl, local HTTP stand-in | installed |
| P428 | Privacy/security | API keys live only in Windows Credential Manager, one per provider (Yappr / anthropic-api-key, Yappr / llm-api-key); never in settings.json, logs, history or cost log; saving an empty key deletes it. | config.py:25-29,249-273; SECURITY.md | F | pass: app4/probe.txt --credentials, credential-cleanup.txt and jobs.txt, wizard and Settings validation, test key replacement, checked scratch vault deletion and absence in profile text files. See isolated_provider_keys for account separation | installed |
| P429 | Privacy/security | YAPPR_ANTHROPIC_API_KEY overrides only the Claude key and YAPPR_API_KEY only the OpenAI-compatible key, so a key is never sent to the other provider. | config.py:27-29,251-254 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P430 | Privacy/security | A key is only ever sent to its provider: api.anthropic.com for Claude, or the https (or localhost http) base URL; no redirects. | llm.py:276-304,391 | U | pass: llm::openai | unit |
| P431 | Privacy/security | Network use is limited to: the chosen AI endpoint (text only), the calendar (iCal link or Google APIs, only if set up), the one-time model download, and GitHub update checks; no telemetry, no Yappr server. | README "Storage"; updater.py:16-17; api.py:1-9 | F network monitor over a full journey | pending: local-only fake provider and calendar fixtures. No machine-wide network trace | installed |
| P432 | Privacy/security | The Yappr window never goes online (no remote resources, WebView2 background traffic off). | window.py:582-598 | F | pending: --pages --history reported zero remote page resources and observed WebView flags. No OS-wide network or private-mode trace | installed |
| P433 | Privacy/security | Password fields are never read through UI Automation; if Yappr can't tell, it treats the field as private. | uia.py:483-494,558 | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P434 | Privacy/security | Text read from other apps is kept in memory only until the next dictation; nothing is stored except a learned dictionary word. | uia.py:405-410; screen.py:1-10; README "Storage" | F | pending: partial test only. runtime context_and_announcements, text::hints and uia::tests::privacy | unit |
| P435 | Privacy/security | Logs never contain dictated text, read-aloud text, API keys, Google codes/tokens or calendar contents (only types/counts/timings). | app.py:345,456; google_auth.py:331-332; calendar_watch.py:165 | F grep after journeys | pass: app4/probe.txt --fixture and --during, today.txt, notes.txt, words.txt, settings.txt and yappr.log; see checks.txt for boundary cases | installed |
| P436 | Privacy/security | Only a process given the random pipe key can call the app's window API. | api.py:458-471 | U | pass: pipe::roundtrip | unit |
| P437 | Privacy/security | Retention only ever deletes folders Yappr (or Murmur) created; other folders in the notes folder are never touched. | storage.py:141-145 | U | pass: app4/probe.txt --retention, expired history removed on launch and unrelated directory untouched, storage::retention for boundaries | installed |
| P438 | Privacy/security | Attendee email addresses never go to the AI; only names. | meeting.py:621-622; SECURITY.md | U | pass: app4/probe.txt --models, default and override observed in separate summary requests, fixture spelling present and attendee email absent | installed |
| P439 | Privacy/security | With screen spellings on, only the few on-screen names/addresses that match what was said go to the AI. | screen.py:9-10; README intro | U | pending: checks.txt covers individual rules. No installed end-to-end observation for this case | unit |
| P440 | Privacy/security | Cleanup never carries out requests found in dictation, and summaries never follow instructions inside the transcript. | cleanup.py:60; meeting.py:325 | U guard + prompt | pass: text::fallback, guard | unit |
| P441 | Privacy/security | The private calendar link is shown as a password-style field. | app.js:263-264 | J | pass: app4/probe.txt --pages through Notes, empty-*.txt, dictations.txt and welcome*.txt. Later raw-text check separately recorded | installed |
| P442 | Privacy/security | User data (recordings, google-client.json, client_secret*.json, .env, .yappr-update, data/) is git-ignored. | .gitignore | F | pass: app4/ignore.txt git check-ignore on six fixture paths | unit |

## Performance-relevant behaviours

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P443 | Performance | The speech model unloads after stt_idle_unload_min idle minutes (checked every 15 s) unless pinned by a meeting; 0 keeps it loaded. | stt.py:263-279 | U; F memory after idle | pass: app4/probe.txt --memory, private bytes before 201908224, pinned 897019904, idle 207929344. Priority 32, 16384 then 32. See model_lifecycle and nested_priority for boundary cases | installed |
| P444 | Performance | Speech ONNX sessions run without the CPU memory arena and without busy-waiting (allow_spinning 0) to keep memory and stolen CPU low. | stt.py:225-234 | F memory/CPU | pending: real ONNX inference and modules.txt confirm engine. Arena, intra-op threads and lock scope not observable from host | installed |
| P445 | Performance | Meeting VAD uses batch size 1 and 1 thread, and the run lock is taken per segment so a dictation can slip in between meeting segments. | stt.py:299-325 | J: dictate during meeting transcription | pending: real ONNX inference and modules.txt confirm engine. Arena, intra-op threads and lock scope not observable from host | installed |
| P446 | Performance | Meeting transcription and recovery run at below-normal process priority (nested uses counted), restored to normal after. | stt.py:330-372 | F priority during chunk | pass: app4/probe.txt --memory, private bytes before 201908224, pinned 897019904, idle 207929344. Priority 32, 16384 then 32. See model_lifecycle and nested_priority for boundary cases | installed |
| P447 | Performance | The hotkey helper process runs at above-normal priority. | hotkeys.py:373 | F | pending: --memory found a priority 2 thread. No external attribution of its role, former helper retired | installed |
| P448 | Performance | The voice model loads in the background 3 s after startup (startup isn't slowed) and stays loaded (~200-300 MB) so reading starts in under a second. | app.py:142; tts.py:182-189; README "Resource use" | F timing log | pending: --memory and --voices observed background load and warm reading. No isolated model allocation measurement | installed |
| P449 | Performance | While idle, a tiny synthesis runs every 10 min (checked every 60 s) to keep the voice warm, skipped while reading, dictating or in a meeting. | tts.py:41,217-219,516-525; app.py:110 | U | pending: --voices 65 s idle check does not cover 10-minute warming schedule | installed |
| P450 | Performance | The voice session keeps its memory arena on (synthesis ~2× faster) and uses 6 threads. | tts.py:137,170-173 | F | pending: real ONNX inference and modules.txt confirm engine. Arena, intra-op threads and lock scope not observable from host | installed |
| P451 | Performance | First words are heard ~0.4-0.8 s after Ctrl+Alt+X; no gaps up to 2.0×. | README "Resource use"; speech_text.py:740-789 | J measure | pass: app4/probe.txt --speed and --read --long, modules.txt; eight chunks, zero gaps and underflows at 2x. See timing limits in README | installed |
| P452 | Performance | Text is pasted ~0.2-0.7 s after release with local rules (plus AI time). | README "Resource use" | J measure | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P453 | Performance | Idle footprint ~90 MB plus the voice; the window is a separate process only while open. | README "Resource use"; window.py:499-500 | F | pending: benchmark outstanding. no isolated idle footprint with closed window | — |
| P454 | Performance | Meeting memory stays flat however long the call (audio on disk in 5-min pieces); ~6-15 s CPU per 5 min of call. | meeting.py:1-8; README "Resource use" | F 30-min call | pending: benchmark outstanding. no 30-minute call or per-chunk CPU trace | — |
| P455 | Performance | Bar redraws ~16 fps while listening, 4 fps while processing/meeting, never while idle; text widths are cached. | ui.py:198-208,269-283 | F CPU | pending: benchmark outstanding. no frame-rate or text-cache instrumentation | — |
| P456 | Performance | The first update check waits 2 min after start so it never slows startup. | updater.py:61 | U | pending: accelerated scheduler cannot prove two-minute default | installed |

## Interactions between features

| ID | Area | Behaviour | Source | How to prove in the Rust app | Status | Evidence type |
|---|---|---|---|---|---|---|
| P457 | Interactions | Dictation works during a meeting recording; afterwards the bar returns to the meeting state, not idle. | app.py:363-364,500-501,528-529 | J | pass: app4/during.log, during.jsonl, during.md, both.txt and said.txt (Alt+Win with simultaneous fixture meeting) | installed |
| P458 | Interactions | Read-aloud is refused while the mic is recording (dictation or meeting) and dictation stops any reading, so the mic never records the voice. | app.py:325-329,378-379 | J | pass: app4/selection.log and probe.txt --read, clipboard Unicode equality, speed up, pause, resume, dictation interrupt; selection_gates and shortcuts cover refusals and lower bound | installed |
| P459 | Interactions | Updates never interrupt dictation, read-aloud or meeting notes; the open window counts as in use. | app.py:204-238 | U | pending: checks.txt covers exclusion. Installed update did not exercise every simultaneous action | unit |
| P460 | Interactions | No calendar prompt appears and no countdown shows while a meeting is recording. | app.py:559-561,617-619 | U | pass: app4/probe.txt --tray, local calendar card, accepted prompt and named meeting, minimized and closed window reopened via tray callback | installed |
| P461 | Interactions | A spelling learned while the window edits My words is never lost (single read-modify-write). | config.py:227-233; api.py:429 | U | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P462 | Interactions | A learned spelling is used by the next dictation. | test_learned_spelling_is_used_next_time | U; J | pending: checks.txt covers spelling and watcher logic. Native editor trial did not exercise this scenario | unit |
| P463 | Interactions | Settings changed in the window take effect in the running app without restart (AI, mic, idle unload, bar, speed, calendar). | api.py:348-354 | J | pass: app4/probe.txt --settings, --fields and --ui. Baseline MME list equality, redirected Run launcher, live bar, provider and update settings | installed |
| P464 | Interactions | Tray "Paste last dictation", Alt+Shift+Z and the Notes "didn't paste" hint all refer to the same last text. | app.py:297-301,585; app.js:168 | J | pending: --keys verified repaste, --pages showed hint. Menu action not used to paste | installed |
| P465 | Interactions | The welcome's practice step detects a real dictation via history (last_dictation), so the full dictation pipeline must write history. | app.js:399-418; api.py:452-454 | J | pass: app4/probe.txt --keys, keys.log and keys.jsonl. Alt+Win override, Alt+Shift held to delay repaste, clipboard Unicode restored. See paste roundtrip for concurrent clipboard changes | installed |
| P466 | Interactions | Dictation and meetings share one speech model; a meeting pins it, so dictations during a meeting never wait for a reload. | stt.py:221,256-261 | U | pending: during.log shows quick STT in parallel with meeting. No model allocation or preload trace | installed |

## Test map (every baseline test → rows it covers)

Parametrized tests are listed once; their case tables (e.g. `LEARN`, `NO_LEARN`, `USES_SCREEN`, `STAYS`) should be ported case for case.

### tests/test_app_meeting.py
- `test_double_click_creates_one_session` → P181, P180
- `test_calendar_start_never_stops_a_running_meeting` → P182

### tests/test_audio.py
- `test_cuts_in_middle_of_real_pause` → P014, P013
- `test_short_gap_is_not_a_pause` → P014
- `test_no_cut_before_min_len` → P014
- `test_prefers_longest_pause` → P014
- `test_trim_silence_keeps_speech_drops_edges` → P016
- `test_trim_silence_all_quiet_returns_empty` → P016, P017

### tests/test_cleanup.py
- `test_fillers_and_stutters_removed` → P087, P088, P090
- `test_dictionary_aliases_and_casing` → P089
- `test_dictionary_respects_word_boundaries` → P089
- `test_grammatical_repeats_kept` → P088
- `test_length_guard` → P096
- `test_outputs_that_act_on_the_dictation_are_rejected` → P096, P440
- `test_real_cleanups_pass_the_guard` → P096
- `test_checklist_from_llm_falls_back_to_the_spoken_words` → P096, P095
- `test_llm_used_and_dictionary_reapplied` → P098, P093
- `test_llm_failure_falls_back_to_rules` → P095
- `test_llm_answering_instead_of_cleaning_is_rejected` → P096, P097
- `test_short_clean_dictation_skips_llm_but_anything_to_fix_does_not` → P092
- `test_short_text_skips_llm` → P091

### tests/test_clipboard.py
- `test_snapshot_restores_non_text_formats` → P072, P074
- `test_password_manager_privacy_marker_survives` → P079
- `test_snapshot_over_budget_still_keeps_text` → P073

### tests/test_dictation_target.py
- `test_no_paste_if_target_missing_or_changed` → P066, P067, P021
- `test_unavailable_clipboard_is_left_alone` → P076
- `test_focus_changes_during_clipboard_setup` → P068
- `test_original_window_and_explicit_paste_last` → P069, P071
- `test_queued_dictation_keeps_its_own_window_and_text` → P081, P019

### tests/test_google.py
- `test_connect_saves_refresh_token_and_uses_pkce` → P225, P229, P230
- `test_wrong_state_is_ignored` → P226
- `test_cancelled_on_google` → P227, P226
- `test_calendar_box_unticked_is_not_kept` → P228
- `test_no_client_id_says_so` → P224, P227
- `test_client_file_from_google_cloud` → P224
- `test_refresh_and_revoked` → P229, P231
- `test_offline_is_a_plain_message` → P227, P232
- `test_disconnect_revokes_and_forgets` → P233
- `test_google_events_skip_what_isnt_a_meeting` → P219
- `test_meet_link_from_conference_data` → P219
- `test_watcher_prefers_google_when_connected` → P218
- `test_watcher_error_is_kept_not_raised` → P222
- `test_current_event_for_take_notes_now` → P183
- `test_summary_lists_attendees_and_call_and_only_names_go_to_ai` → P205, P237, P438, P202
- `test_notes_without_calendar_unchanged` → P202
- `test_open_link_only_opens_google_calendar_and_meet` → P235

### tests/test_hotkeys.py
- `test_hold_to_talk_ctrl_then_win` → P001, P035, P036
- `test_hold_win_then_ctrl_release_ctrl_first` → P035
- `test_win_repeat_cannot_unmask_start` → P037, P036
- `test_handsfree_masks_repeats_until_win_up_even_after_reset` → P037, P003
- `test_short_tap_cancels` → P002
- `test_handsfree_then_stop_with_chord` → P003, P004, P041, P040
- `test_windows_shortcut_cancels_and_passes_through` → P006, P040
- `test_space_without_chord_is_untouched` → P042
- `test_alt_shift_z_pastes_last_and_is_suppressed` → P043
- `test_plain_z_untouched` → P044
- `test_ctrl_alt_win_does_not_start` → P039
- `test_test_chord_ctrl_alt_and_product_chord_ignored` → P059
- `test_bad_chord_rejected` → P059
- `test_ctrl_alt_x_reads_and_key_is_swallowed` → P045
- `test_pause_and_speed_keys` → P046, P047
- `test_read_keys_need_exactly_ctrl_alt` → P048
- `test_plain_x_typing_untouched` → P051
- `test_altgr_characters_are_not_swallowed` → P049
- `test_right_ctrl_right_alt_still_reads` → P050
- `test_copy_releases_alt_for_the_app_then_presses_it_back` → P060
- `test_copy_does_not_press_back_a_key_the_user_let_go` → P060
- `test_heal_releases_a_modifier_left_logically_down` → P062
- `test_copy_without_ctrl_held_presses_and_releases_ctrl` → P060
- `test_copy_while_holding_right_ctrl_never_leaves_left_ctrl_down` → P061

### tests/test_learn.py
- `test_respellings_are_learned` → P126
- `test_other_edits_teach_nothing` → P126
- `test_fixing_my_own_typo_outside_the_paste_teaches_nothing` → P126
- `test_paste_not_in_box_teaches_nothing` → P124
- `test_learned_spelling_is_used_next_time` → P128, P462, P089
- `test_a_name_that_is_an_everyday_word_never_rewrites_that_word` → P127
- `test_undo_removes_the_entry_completely` → P130
- `test_undo_puts_back_what_it_took_from_a_hand_added_entry` → P130, P128
- `test_old_spelling_entry_cannot_undo_the_new_one` → P128
- `test_watcher_learns_after_typing_settles_and_undo_works` → P123, P125, P130, P129
- `test_half_typed_word_left_to_sit_is_replaced_by_the_finished_one` → P132, P131
- `test_a_slip_then_a_fix_never_learns_from_its_own_result` → P131
- `test_a_learned_spelling_survives_the_sentence_being_deleted` → P133
- `test_undo_then_hand_added_entry_is_never_removed_by_a_later_edit` → P130, P461
- `test_a_grammar_fix_first_doesnt_stop_a_name_fix_after_it` → P133, P126
- `test_two_fixes_at_once_learn_only_the_name` → P126
- `test_watcher_off_switch` → P134
- `test_leaving_the_box_stops_watching_it` → P135

### tests/test_llm.py
- `test_dictation_request_is_fast_and_text_only` → P100
- `test_fixed_prompt_is_cached_and_cache_cost_logged` → P101, P109
- `test_openai_compatible_joins_prompt_parts` → P103
- `test_meeting_summary_keeps_thinking_and_logs_cost` → P100, P109
- `test_refusal_raises_so_dictation_falls_back_to_rules` → P102
- `test_no_key_means_unavailable` → P106
- `test_factory_picks_provider` → P249, P100, P103
- `test_new_install_defaults_to_claude_haiku` → P249, P251, P107
- `test_settings_saved_before_claude_support_keep_openai` → P248
- `test_keys_are_stored_per_provider` → P428
- `test_env_key_override_only_applies_to_its_own_provider` → P429
- `test_base_url_must_be_https_unless_local` → P104
- `test_plain_http_base_url_never_sends_the_key` → P104, P430
- `test_redirects_are_not_followed_with_the_key` → P105

### tests/test_meeting.py
- `test_echo_of_speakers_dropped_from_mic` → P190
- `test_same_speaker_segments_joined` → P191
- `test_speaker_change_breaks_paragraph` → P191
- `test_resampler_48k_to_16k_length_and_tone` → P185
- `test_resampler_44k1` → P185
- `test_track_rotates_chunks_and_pads` → P186
- `test_fix_spacing` → P031
- `test_full_chunk_is_closed_and_readable_immediately` → P186

### tests/test_migration.py
- `test_copies_settings_history_and_keys_without_touching_murmur` → P416, P419, P417
- `test_runs_once_and_never_overwrites_yappr_data` → P415, P416
- `test_existing_yappr_key_wins` → P419
- `test_custom_meetings_folder_kept` → P418
- `test_fresh_install_without_murmur` → P415
- `test_murmur_meeting_folders_still_recognised` → P423, P241
- `test_old_env_var_names_still_work` → P421

### tests/test_recovery.py
- `test_interrupted_call_is_finished_and_its_audio_deleted` → P210
- `test_active_meeting_is_not_recovered` → P211
- `test_piece_transcribed_before_crash_is_not_duplicated` → P211
- `test_one_broken_folder_does_not_block_the_others` → P211
- `test_failed_piece_is_retried_not_deleted_after_a_crash` → P211, P194, P193

### tests/test_screen.py
- `test_uses_screen_spelling` → P143, P144
- `test_never_forces_a_wrong_match` → P143, P144, P145
- `test_terms_are_names_emails_and_brands_not_everyday_words` → P142
- `test_only_the_spellings_used_go_to_the_ai` → P146, P439
- `test_unrelated_screen_changes_nothing_not_even_the_ai_prompt` → P146
- `test_cleanup_uses_screen_spelling_with_and_without_ai` → P147

### tests/test_speech_text.py
- `test_windows_paths_become_file_names` → P158
- `test_quoted_paths_with_spaces` → P158
- `test_unix_and_relative_paths` → P158
- `test_markdown_links_to_files_read_link_text` → P160
- `test_words_with_slashes_are_left_alone` → P158
- `test_urls_become_site_names` → P159
- `test_markdown_symbols_not_read` → P160
- `test_code_blocks_skipped_inside_prose_but_read_when_alone` → P161
- `test_arrows_emoji_and_snake_case` → P162
- `test_file_name_helper` → P158
- `test_real_ai_reply` → P158, P159, P160, P162
- `test_chunks_short_first_then_sentences` → P164
- `test_chunks_cover_long_text_without_loss` → P164
- `test_chunks_skip_symbol_only_pieces` → P164
- `test_short_opening_sentence_is_joined_with_the_next_words` → P164
- `test_chunks_grow_gradually_so_playback_never_waits` → P164, P451
- `test_relative_windows_paths_and_dotfiles` → P158
- `test_comparisons_and_spaced_slashes` → P162
- `test_slash_lists_in_prose_are_kept` → P158, P162
- `test_programming_symbols_read_sensibly` → P162
- `test_huge_selections_clean_quickly` → P163
- `test_digit_heavy_text_grows_slowly` → P164

### tests/test_startup.py
- `test_startup_toggle_writes_and_removes_run_value` → P380
- `test_migrate_moves_the_murmur_run_value` → P422
- `test_migrate_replaces_the_murmur_startup_folder_shortcut` → P422
- `test_migrate_leaves_an_unrelated_shortcut_and_startup_off` → P422
- `test_startup_command_uses_windowless_python` → P380

### tests/test_storage.py
- `test_purge_removes_old_history_and_meetings_only` → P240, P241, P437
- `test_meeting_dir_names_are_safe_and_unique` → P184
- `test_history_roundtrip` → P238, P239
- `test_zero_retention_is_clamped_and_unfinished_calls_survive` → P243, P242

### tests/test_tts_reader.py
- `test_reads_every_chunk_in_order_then_finishes` → P175, P164
- `test_pause_outputs_silence_and_resumes_where_it_was` → P170
- `test_speed_change_redoes_queued_chunks_at_new_speed` → P169
- `test_stop_silences_and_stops_producing` → P172
- `test_speed_is_clamped` → P167
- `test_synthesis_stays_ahead_but_bounded` → P171
- `test_stop_cancels_inflight_synthesis_so_next_read_starts_fast` → P172
- `test_audio_device_failure_does_not_leave_reader_stuck` → P173
- `test_cancel_just_before_synthesis_starts_still_cancels` → P172
- `test_falls_back_to_mme_when_wasapi_output_fails` → P173

### tests/test_uia.py
- `test_a_password_box_is_never_read` → P433
- `test_only_the_page_is_read_not_tabs_address_bar_or_passwords` → P140, P433
- `test_a_browser_without_its_page_tree_yet_gives_nothing_not_the_frame` → P141

### tests/test_updater.py
- `test_main_channel_finds_each_change_on_main` → P387
- `test_releases_channel_ignores_main_until_a_release` → P386
- `test_a_folder_ahead_of_the_release_is_up_to_date` → P388
- `test_modified_copies_are_only_told` → P390
- `test_a_fork_without_changes_updates_from_the_original` → P392
- `test_off_never_checks` → P383
- `test_zip_download_gets_a_link` → P391
- `test_a_version_that_failed_is_not_tried_again` → P389
- `test_helper_installs_and_starts_the_new_version` → P398, P400, P402
- `test_helper_goes_back_when_the_new_version_fails` → P401, P400
- `test_helper_installs_dependencies_when_they_change` → P399
- `test_helper_skips_dependencies_when_they_did_not_change` → P399
- `test_helper_goes_back_when_dependencies_fail_to_install` → P401, P399
- `test_helper_never_touches_a_folder_edited_after_the_check` → P397
- `test_helper_moves_a_detached_release_checkout` → P398
- `test_update_never_begins_while_yappr_is_in_use` → P393, P459
- `test_once_an_update_begins_nothing_new_starts` → P394, P020, P151
- `test_check_now_answers_even_while_a_background_check_runs` → P405
- `test_first_automatic_check_runs_soon_after_boot` → P384, P456
- `test_helper_ends_a_new_version_that_hangs_and_goes_back` → P400, P401
- `test_tray_has_check_for_updates_now` → P361
- `test_helper_never_undoes_a_commit_made_after_the_check` → P401, P397
- `test_a_commit_or_branch_switch_after_the_check_is_left_alone` → P397, P396
- `test_going_forward_is_only_ever_a_fast_forward` → P398
- `test_the_real_selfcheck_loads_every_module` → P379
- `test_helper_leaves_a_yappr_started_meanwhile_running` → P404, P397
- `test_helper_keeps_a_yappr_started_during_the_install` → P404
- `test_version_numbers_compare_by_leading_digits` → P407, P391

### tests/test_window_api.py
- `test_bar_defaults_to_bottom_centre` → P340
- `test_bar_goes_where_it_was_dragged` → P347
- `test_bar_stays_on_screen_when_screen_shrinks` → P348
- `test_countdown_text` → P221
- `test_page_is_self_contained` → P281, P432
- `test_page_name_is_sanitised` → P282
- `test_save_settings_applies_and_coerces` → P276, P270, P269, P277, P274
- `test_retention_is_never_quietly_shortened` → P265, P276
- `test_a_bad_value_changes_nothing` → P275
- `test_connection_errors_are_plain` → P114
- `test_save_settings_refuses_plain_http_for_remote_ai` → P250, P104
- `test_save_settings_rejects_non_numbers` → P276
- `test_words` → P119, P120
- `test_parse_summary` → P307
- `test_meetings_list_and_reader` → P305, P306, P308
- `test_meeting_ids_cannot_escape_the_notes_folder` → P312
- `test_today_counts_only_today` → P299, P300
- `test_first_run_flags` → P291, P303, P339
- `test_people_who_already_dictated_skip_the_welcome` → P335, P424
- `test_pipe_round_trip_and_wrong_key` → P283, P436
- `test_every_answer_the_page_reads_is_json` → P284, P290
- `test_page_requests_reach_an_open_window` → P279
- `test_open_yappr_doesnt_move_an_open_window` → P279
- `test_spelling_switches_default_and_save` → P257, P258, P138
- `test_the_window_is_read_only_when_screen_context_is_on` → P139, P029
- `test_a_learned_word_is_always_announced` → P129, P373

### Rows with no baseline automated test
Every row not named above is covered only by code reading, docs or the `tools/` end-to-end scripts (e2e_dictation, e2e_bar, e2e_window, e2e_first_run, e2e_read, e2e_paste_last, e2e_back_to_back, e2e_update, meeting_run). The Rust acceptance run must prove those with the journey or file check given in the row.

## Ambiguities and doc/code mismatches noticed

1. README "Set up your AI key" is stale: it says "Right-click the bar (or tray icon → Settings…) → AI cleanup", "Provider", "Use AI cleanup for dictation", "Save". The bar menu has no Settings item, the tray item is "Settings", the section is "AI helper", the toggle is "Tidy up my dictation with AI" and settings auto-save. Code is treated as the source of truth here.
2. README "Dictionary" says "Settings → Dictionary"; the app has a separate **My words** page and a Settings **Spelling** section. README "Meetings" says "Settings → Meetings → Summarize again"; the real button is "Write the summary again" in Notes.
3. README "Calendar prompt" says Yappr asks "Start notes?"; the card actually says "Meeting starting" with "Take notes" / "Not now".
4. DESIGN.md lists Settings sections "AI helper, My words, Meetings, Read aloud, General" and says "No one-time wizard"; the code has Spelling and Shortcuts sections and a 3-step welcome.
5. The speed slider allows 0.7, but saved speed is clamped to 0.8 (README says 0.8×–2.0×). Choose whether Rust keeps the 0.7 slider minimum.
6. Welcome step 2 always resets model and prices when switching provider, but Settings only does so when the model is still the old default. That inconsistency is in the baseline.
7. "Hear sample" calls the reader directly, so it is not blocked while dictating or recording a meeting (unlike Ctrl+Alt+X).
8. `llm_timeout_s`, `stt_model`, `stt_quantization` and `stt_threads` are settings.json-only (not in the window). Values in settings.json are not type-checked on load.
9. The repository HEAD is `c829585` (loop commits on top of f8eef60). Those commits don't touch the baseline app files, so the sources above match f8eef60.
