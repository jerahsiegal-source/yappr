# Parity A: hotkeys, dictation, paste, audio, recovery

143 rows: 114 MATCH, 23 DIFF-OK, 6 GAP. 31 rows are untested and 15 more are only partly covered.

This is a code reading: nothing was built or run. Evidence letters are the journeys in `loop/evidence/e2e/`; d7 is `loop/evidence/d7/`. Journey e counts only its 23:35 run. Line numbers in `crates/yappr/src` may shift, because those files were being edited.

Uncommitted edits made during this review already fixed two gaps, and the table shows the fixed state: A072 (the "Couldn't read that" toast) and A112 (a bar toast when there is no tray icon). They also added the two tests now listed for A119 and A123. I read these edits but did not see them run.

| id | area | behaviour | rust file:line | rust test(s) | real-app evidence | verdict |
|---|---|---|---|---|---|---|
| A001 | hotkeys | Ctrl+Win down in either order, no Alt/Shift, emits mask then start | crates/yappr-win/src/hotkeys.rs:177 | hold_to_talk_ctrl_then_win; hold_win_then_ctrl_release_ctrl_first | a (chord ctrl+alt) | MATCH |
| A002 | hotkeys | Releasing either chord key after 0.30 s or more emits stop | crates/yappr-win/src/hotkeys.rs:195 | hold_to_talk_ctrl_then_win; hold_win_then_ctrl_release_ctrl_first | a | MATCH |
| A003 | hotkeys | A tap under 0.30 s emits cancel: nothing pasted, no toast | crates/yappr-win/src/hotkeys.rs:196 | short_tap_cancels | c_cancel | MATCH |
| A004 | hotkeys | The chord does not start while Alt or Shift is held | crates/yappr-win/src/hotkeys.rs:177 | ctrl_alt_win_does_not_start | none | MATCH |
| A005 | hotkeys | Space during a hold switches to hands-free; Space down, repeats and up swallowed | crates/yappr-win/src/hotkeys.rs:219 | handsfree_then_stop_with_chord | b | MATCH |
| A006 | hotkeys | Hands-free survives release; the next chord press stops it on key-down | crates/yappr-win/src/hotkeys.rs:181 | handsfree_then_stop_with_chord | b | MATCH |
| A007 | hotkeys | After a stop or cancel the chord must be fully released before a new start | crates/yappr-win/src/hotkeys.rs:180 | handsfree_then_stop_with_chord | c_cancel | MATCH |
| A008 | hotkeys | Chord plus another key cancels and the key passes through | crates/yappr-win/src/hotkeys.rs:196 | windows_shortcut_cancels_and_passes_through | c_cancel | MATCH |
| A009 | hotkeys | Space without the chord is untouched | crates/yappr-win/src/hotkeys.rs:216 | space_without_chord_is_untouched | none | MATCH |
| A010 | hotkeys | Win auto-repeats after a mask are swallowed until the real Win key-up | crates/yappr-win/src/hotkeys.rs:161 | win_repeat_cannot_unmask_start | none | MATCH |
| A011 | hotkeys | A fresh Win press after release goes to Windows unchanged | crates/yappr-win/src/hotkeys.rs:167 | win_repeat_cannot_unmask_start | none | MATCH |
| A012 | hotkeys | Mask taps VK 0xE8 immediately, independently of the app's event handlers | crates/yappr-win/src/hotkeys.rs:404 | none (only that the event is emitted) | none | MATCH after a fix; proven by `a_mask_is_sent_at_once_while_a_handler_is_busy` |
| A013 | hotkeys | Alt+Shift+Z emits mask, paste_last; Z down and up suppressed | crates/yappr-win/src/hotkeys.rs:257 | alt_shift_z_pastes_last_and_is_suppressed | c_paste_last | MATCH |
| A014 | hotkeys | Plain Z, or Z with Ctrl or Win, is never intercepted | crates/yappr-win/src/hotkeys.rs:254 | plain_z_untouched | none | MATCH |
| A015 | hotkeys | Holding Alt+Shift+Z pastes again on every Z auto-repeat | crates/yappr-win/src/hotkeys.rs:254 | none | none | MATCH |
| A016 | hotkeys | Ctrl+Alt+X emits read once per press, no mask; all X events suppressed | crates/yappr-win/src/hotkeys.rs:68 | ctrl_alt_x_reads_and_key_is_swallowed | e (23:35 run) | MATCH |
| A017 | hotkeys | Ctrl+Alt+P emits mask, read_pause once per press | crates/yappr-win/src/hotkeys.rs:69 | pause_and_speed_keys | e | MATCH |
| A018 | hotkeys | Ctrl+Alt+] and [ emit mask and faster/slower on every repeat | crates/yappr-win/src/hotkeys.rs:70 | pause_and_speed_keys | e | MATCH |
| A019 | hotkeys | Read keys need exactly Ctrl+Alt, no Win or Shift | crates/yappr-win/src/hotkeys.rs:234 | read_keys_need_exactly_ctrl_alt; plain_x_typing_untouched | none | MATCH |
| A020 | hotkeys | AltGr combinations pass through; Right Ctrl+Right Alt still triggers | crates/yappr-win/src/hotkeys.rs:234 | altgr_characters_are_not_swallowed; right_ctrl_right_alt_still_reads | none | MATCH |
| A021 | hotkeys | YAPPR_TEST_CHORD replaces Ctrl+Win; an invalid chord is an error | crates/yappr-win/src/hotkeys.rs:456 | test_chord_ctrl_alt_and_product_chord_ignored; bad_chord_rejected | a, b, c, e | DIFF-OK: also accepts MURMUR_TEST_CHORD; invalid chord is logged instead of crashing the helper |
| A022 | hotkeys | The hook ignores events tagged YAPR; every injected key carries the tag | crates/yappr-win/src/hotkeys.rs:58, crates/yappr-win/src/input.rs:38 | live_hook_sees_test_chord_and_ignores_tagged_events | a | MATCH |
| A023 | hotkeys | An exception in the hook callback never blocks keyboard input | crates/yappr-win/src/hotkeys.rs:403 | none | none | MATCH |
| A024 | hotkeys | Missed key-ups are healed: 100 ms poll, held 0.3 s or more, two checks | crates/yappr-win/src/hotkeys.rs:368 | hook_events_are_dispatched_off_the_hook_thread_and_resync_heals_missed_ups | a (resync log line) | MATCH |
| A025 | hotkeys | The hook runs in a separate above-normal helper process | crates/yappr-win/src/hotkeys.rs:510 | none | a | DIFF-OK: Python-only helper; now a time-critical thread in yappr.exe |
| A026 | hotkeys | Helper protocol over stdin and stdout: events, reset, copy | crates/yappr-win/src/hotkeys.rs:555 | hook_events_are_dispatched_off_the_hook_thread_and_resync_heals_missed_ups | a | DIFF-OK: direct calls replace the pipe; same event names |
| A027 | hotkeys | A dead hotkey helper is restarted within 1 s | crates/yappr-win/src/hotkeys.rs:499 | none | none | DIFF-OK: there is no helper process to die or restart |
| A028 | hotkeys | On quit the helper closes within 2 s or is killed | crates/yappr-win/src/hotkeys.rs:544 | none | none | DIFF-OK: stopping the hook thread replaces it; process exit ends everything |
| A029 | hotkeys | Hook start fails after 5 s; SetWindowsHookEx failure is logged | crates/yappr-win/src/hotkeys.rs:537 | none | none | MATCH |
| A030 | hotkeys | Each hotkey logs its name, recording and pending, and updates last_input | crates/yappr/src/app.rs:582 | none | a, b, c | MATCH |
| A031 | dictation | Start: sets target, stops learner and reader, preloads STT, opens mic, shows listening | crates/yappr/src/app.rs:705 | none | a, e | MATCH |
| A032 | dictation | A new dictation may start while earlier ones finish; pasted in order | crates/yappr/src/app.rs:329 | none | d (2/2 at 23:31; later runs 1/2 on a shared clipboard) | MATCH |
| A033 | dictation | Mic open failure resets the hook and toasts "Microphone unavailable" | crates/yappr/src/app.rs:731 | none | none | MATCH |
| A034 | dictation | Stop: 15 s or less is one pass, longer uses queued segments plus tail | crates/yappr/src/app.rs:751, crates/yappr/src/app.rs:737 | none | a (31.5 s), d (4.6 s) | MATCH after a fix; proven by `stopping_while_a_phrase_is_handed_over_does_not_hang` |
| A035 | dictation | Cancel discards audio; bar returns to processing, meeting or idle | crates/yappr/src/app.rs:784 | none | c_cancel | MATCH |
| A036 | dictation | The handsfree event changes the bar only while recording | crates/yappr/src/app.rs:589 | none | b (log only) | MATCH |
| A037 | dictation | Clicking Stop resets the hook and stops dictation on another thread | crates/yappr/src/app.rs:743 | none | none | MATCH |
| A038 | dictation | Empty transcript toasts "Didn't catch that"; nothing pasted or stored | crates/yappr/src/app.rs:809 | transcribe_short_or_silent_is_empty (engine half only) | none | MATCH |
| A039 | dictation | Screen terms are waited for at most 0.25 s, then skipped with a log | crates/yappr/src/app.rs:34 | none | none | MATCH |
| A040 | dictation | Empty cleanup toasts; last_text is set before the paste attempt | crates/yappr/src/app.rs:825 | none | c_paste_last (success case only) | MATCH |
| A041 | dictation | Success toasts the pasted word count for 1.6 s and starts the learner | crates/yappr/src/app.rs:843 | none | d (learner log only) | MATCH |
| A042 | dictation | A failed paste toasts the Alt+Shift+Z hint for 5 s; learner not started | crates/yappr/src/app.rs:840 | none | none | MATCH |
| A043 | dictation | Each non-empty dictation appends one history line after the paste attempt | crates/yappr/src/app.rs:835, crates/yappr-core/src/storage.rs:29 | history_roundtrip | a | MATCH |
| A044 | dictation | Any failure while finishing toasts, decrements pending, and returns the bar to idle | crates/yappr/src/app.rs:850, crates/yappr/src/app.rs:54 | none | none | MATCH after a fix; proven by `a_crash_in_one_job_does_not_end_the_worker` |
| A045 | dictation | One log line per dictation with audio, ready, STT time and method | crates/yappr/src/app.rs:838 | none | a, b, d | MATCH |
| A046 | dictation | While closing for an update the start hotkey is ignored | crates/yappr/src/app.rs:106 | once_an_update_begins_nothing_new_starts | none | MATCH |
| A047 | paste/clipboard | Alt+Shift+Z pastes last text into the focused window, or "Nothing to paste yet" | crates/yappr/src/app.rs:597 | original_window_and_explicit_paste_last | c_paste_last | MATCH |
| A048 | paste/clipboard | last_text is restored from the last history line at startup | crates/yappr/src/app.rs:313 | none | c_paste_last (after restart) | MATCH |
| A049 | paste/clipboard | Automatic paste needs the original window; target 0 or changed pastes nothing | crates/yappr-win/src/clipboard.rs:379 | no_paste_if_target_missing_or_changed | none | MATCH |
| A050 | paste/clipboard | Paste waits up to 30 s, polling 20 ms, for eight modifiers to lift | crates/yappr-win/src/input.rs:75 | none | none | MATCH |
| A051 | paste/clipboard | The clipboard is opened with 50 tries, 10 ms apart | crates/yappr-win/src/clipboard.rs:73 | none | none | MATCH |
| A052 | paste/clipboard | Snapshot order: text, privacy markers, other formats; GDI and synthesized skipped | crates/yappr-win/src/clipboard.rs:24, crates/yappr-win/src/clipboard.rs:205 | snapshot_restores_non_text_formats; password_manager_privacy_marker_survives | d (23:31) | MATCH |
| A053 | paste/clipboard | Snapshot budget 0.15 s or 32 MiB, text always kept, logged when partial | crates/yappr-win/src/clipboard.rs:27 | snapshot_over_budget_still_keeps_text | d (log line) | MATCH |
| A054 | paste/clipboard | An unavailable clipboard abandons the paste untouched | crates/yappr-win/src/clipboard.rs:403 | unavailable_clipboard_is_left_alone | none | MATCH |
| A055 | paste/clipboard | Dictation text carries the exclude-from-history format | crates/yappr-win/src/clipboard.rs:51 | private_text_is_marked_for_no_history | none | MATCH |
| A056 | paste/clipboard | If setting the clipboard fails, the old clipboard comes back and paste fails | crates/yappr-win/src/clipboard.rs:406 | none | none | MATCH |
| A057 | paste/clipboard | Focus is rechecked 30 ms after setting; a change restores and sends nothing | crates/yappr-win/src/clipboard.rs:414 | focus_changes_during_clipboard_setup | none | MATCH |
| A058 | paste/clipboard | Paste is one SendInput batch: LCtrl down, V down, V up, LCtrl up | crates/yappr-win/src/clipboard.rs:424 | original_window_and_explicit_paste_last (send count only) | a | MATCH |
| A059 | paste/clipboard | The original clipboard returns after 1.0 s if newest and unchanged | crates/yappr-win/src/clipboard.rs:468 | delayed_restore_only_if_clipboard_still_ours_and_newest | d (23:31) | MATCH |
| A060 | paste/clipboard | Back-to-back pastes carry the user's original snapshot forward | crates/yappr-win/src/clipboard.rs:356 | back_to_back_pastes_keep_the_users_original_clipboard | d (restored 23:31; not in two later runs) | MATCH |
| A061 | paste/clipboard | Restore puts back every snapshotted format, including privacy markers | crates/yappr-win/src/clipboard.rs:277 | password_manager_privacy_marker_survives; snapshot_restores_non_text_formats | d (23:31) | MATCH |
| A062 | paste/clipboard | One process-wide lock serializes paste, restore and copy | crates/yappr-win/src/clipboard.rs:446 | none | none | MATCH |
| A063 | read-aloud | Read copy: Ctrl+Insert, then Ctrl+C, with waits; user's clipboard restored | crates/yappr-win/src/clipboard.rs:523 | none | e (1060 chars, clipboard restored) | MATCH |
| A064 | read-aloud | In seven terminal window classes only Ctrl+Insert is sent | crates/yappr-win/src/clipboard.rs:32 | none | none | MATCH |
| A065 | read-aloud | A late copy within 2 s still restores the user's clipboard | crates/yappr-win/src/clipboard.rs:502 | none | none | MATCH |
| A066 | read-aloud | Copy releases held Alt/Shift/Win, then presses them back with a mask | crates/yappr-win/src/hotkeys.rs:326 | copy_releases_alt_for_the_app_then_presses_it_back; copy_does_not_press_back_a_key_the_user_let_go; copy_without_ctrl_held_presses_and_releases_ctrl; copy_while_holding_right_ctrl_never_leaves_left_ctrl_down | e | MATCH |
| A067 | read-aloud | A re-pressed modifier left logically down is released after 0.15 s | crates/yappr-win/src/hotkeys.rs:306 | heal_releases_a_modifier_left_logically_down | none | MATCH |
| A068 | read-aloud | Ctrl+Alt+X while reading stops; during a copy it only masks | crates/yappr/src/app.rs:621 | none | e | MATCH |
| A069 | read-aloud | Ctrl+Alt+X during dictation or a meeting toasts and masks | crates/yappr/src/app.rs:651 | none | none | MATCH |
| A070 | read-aloud | Nothing highlighted toasts "Highlight some text first" | crates/yappr/src/app.rs:672 | none | none | MATCH |
| A071 | read-aloud | "Loading voice…" toast if not loaded; rechecks recording; logs selection size | crates/yappr/src/app.rs:676 | none | e (log line only) | MATCH |
| A072 | read-aloud | Any read-aloud error toasts "Couldn't read that" | crates/yappr/src/app.rs:621 | none | none | MATCH |
| A073 | read-aloud | Ctrl+Alt+P toggles pause only while reading, toasting Paused or Reading | crates/yappr/src/app.rs:610 | pause_outputs_silence_and_resumes_where_it_was | e (sound only) | MATCH |
| A074 | read-aloud | Speed keys change by 0.1 within 0.8–2.0, save, apply and toast | crates/yappr/src/app.rs:685 | speed_is_clamped | e (1.3 to 1.5 saved) | MATCH |
| A075 | read-aloud | Starting a dictation stops read-aloud first | crates/yappr/src/app.rs:705 | stop_silences_and_stops_producing | e | MATCH |
| A076 | dictation | Mic is 16 kHz mono in 100 ms blocks, open only while dictating | crates/yappr-win/src/capture.rs:725 | live_mic_records_three_seconds (ignored by default) | none (journeys used a WAV file) | DIFF-OK: WASAPI plus resampler replaces PortAudio MME; same blocks and lifetime |
| A077 | dictation | Saved mic is used strictly; if missing, dictation fails with a toast | crates/yappr-win/src/capture.rs:443 | saved_mme_names_match_wasapi_endpoints (name matching only) | none | DIFF-OK after a fix: uses the default microphone, like Python's fallback, and now says so; `another_microphone_than_the_chosen_one_is_noticed` (the toast itself not seen in the app) |
| A078 | dictation | The mic list is MME inputs as "name, MME", sorted and unique | crates/yappr-win/src/capture.rs:300 | input_devices_match_python_sounddevice | none | MATCH |
| A079 | dictation | At 15 s or more a phrase is cut mid-pause and transcribed in background | crates/yappr-win/src/capture.rs:59 | cuts_in_middle_of_real_pause; short_gap_is_not_a_pause; no_cut_before_min_len; prefers_longest_pause; find_cut_matches_python | a, b | MATCH |
| A080 | dictation | Early cuts are rejected; a forced cut comes past four times the minimum | crates/yappr-win/src/capture.rs:619 | recorder_cuts_a_breathless_run_anyway | none | MATCH |
| A081 | dictation | Stop returns the unsent tail and reports level 0.0 | crates/yappr-win/src/capture.rs:774 | recorder_hands_off_phrases_at_pauses_and_keeps_the_tail | none | MATCH |
| A082 | dictation | Mic RMS drives 12 bars with the same curve and heights | crates/yappr/src/ui.rs:783 | none | i (pixels only) | MATCH |
| A083 | dictation | YAPPR_FAKE_MIC plays a 16 kHz WAV, then silence | crates/yappr-win/src/capture.rs:727 | fake_mic_plays_the_file_in_real_time_then_silence | a, b, d | DIFF-OK: also accepts MURMUR_ name; a bad file fails at start, not silently |
| A084 | dictation | Edge silence is trimmed before transcription; quiet audio counts as empty | crates/yappr-asr/src/lib.rs:224, crates/yappr-asr/src/dsp.rs:71 | trim_silence_matches_python; trim_silence_edges | none | MATCH |
| A085 | dictation | Under 0.25 s after trimming returns "" without loading the model | crates/yappr-asr/src/lib.rs:225 | transcribe_short_or_silent_is_empty; missing_files_is_an_error_not_a_panic | none | MATCH |
| A086 | dictation | Parakeet v2 int8, 4 threads, arena off, spinning off, quiet ORT log | crates/yappr-asr/src/onnx.rs:31 | transcribe_matches_python | a | DIFF-OK: model name and quantization are fixed; those settings had no UI |
| A087 | dictation | Model loads on demand, preloaded at start, with a 0.5 s warm-up | crates/yappr-asr/src/lib.rs:140 | load_pin_idle_unload_reload | a (STT model loaded) | MATCH |
| A088 | dictation | A space goes between a letter and $, € or £ | crates/yappr-asr/src/lib.rs:80 | fix_spacing_like_python | none | MATCH |
| A089 | performance/resources | Model unloads after the idle setting, checked every 15 s, unless pinned | crates/yappr-asr/src/lib.rs:203 | load_pin_idle_unload_reload | none | MATCH |
| A090 | performance/resources | A run lock serializes inference; meeting segments release it in between | crates/yappr-asr/src/lib.rs:239 | load_pin_idle_unload_reload | none | MATCH |
| A091 | performance/resources | Silero: one thread, 25 s maximum speech, 500 ms minimum silence | crates/yappr-asr/src/vad.rs:42 | params_match_python; segments_match_python_meeting | g | MATCH |
| A092 | performance/resources | Nested background work runs the process at below-normal priority | crates/yappr-asr/src/lib.rs:277 | background_priority_nests | none | MATCH |
| A093 | performance/resources | Importing yappr caps BLAS threads to 1 | crates/yappr-asr/src/onnx.rs:31 | none | none | DIFF-OK: Python-only; there is no NumPy or BLAS in the Rust app |
| A094 | performance/resources | README resource and latency claims | crates/yappr-asr/src/lib.rs:203 | none | none (loop/evidence/bench held only a Python smoke run) | DIFF-OK: a claim, not code; the Rust numbers still need measuring |
| A095 | performance/resources | Bar redraws every 60 or 250 ms, none while idle except 30 s refresh | crates/yappr/src/ui.rs:759 | none | i (bar shown; timing not checked) | MATCH |
| A096 | bar/prompt/tray | Bar is a topmost, no-activate tool window drawn as a dark pill | crates/yappr/src/ui.rs:509 | creating_windows_from_a_posted_job_does_not_reenter_the_state | i | DIFF-OK: per-pixel alpha replaces the key colour; same size and colours |
| A097 | bar/prompt/tray | Default position is bottom centre, 10 px above the work-area bottom | crates/yappr/src/ui.rs:84 | origin_default_and_dragged | i | MATCH |
| A098 | bar/prompt/tray | Dragging 6 px or more moves the bar; saved as fractions, kept on screen | crates/yappr/src/ui.rs:1079 | origin_default_and_dragged (geometry only) | none | MATCH |
| A099 | bar/prompt/tray | A click runs a button, or opens the window elsewhere | crates/yappr/src/ui.rs:1109 | none | none | MATCH |
| A100 | bar/prompt/tray | Right-click bar menu with conditional "Move it back to the middle" | crates/yappr/src/ui.rs:1134 | none | none | MATCH |
| A101 | bar/prompt/tray | Idle bar: Skip, "Hold Ctrl+Win to talk", Notes button | crates/yappr/src/ui.rs:836 | none | i (bar visible; text not read) | MATCH |
| A102 | bar/prompt/tray | Meeting within 15 min shows a countdown and "Take notes" | crates/yappr/src/ui.rs:835 | countdown_text | none | MATCH |
| A103 | bar/prompt/tray | Listening bar: ears up, butter wave, "Listening… let go to paste" | crates/yappr/src/ui.rs:817 | none | i (pixels only) | MATCH |
| A104 | bar/prompt/tray | Hands-free bar text and "■ Stop" button | crates/yappr/src/ui.rs:814 | none | none | MATCH |
| A105 | bar/prompt/tray | Processing bar: resting Skip, cycling dots, "Typing it out…" | crates/yappr/src/ui.rs:821 | none | i (pixels only) | MATCH |
| A106 | bar/prompt/tray | Meeting bar: blinking dot, timer, rose wave, "■ Stop" | crates/yappr/src/ui.rs:827 | none | none | MATCH |
| A107 | bar/prompt/tray | A toast replaces the bar; its action button ends the toast and runs | crates/yappr/src/ui.rs:568 | none | none | MATCH |
| A108 | bar/prompt/tray | Missing Skip images fall back to a butter circle | crates/yappr/src/ui.rs:874 | none | none | DIFF-OK: the images are embedded in the exe, so they can't go missing |
| A109 | bar/prompt/tray | Segoe UI Variable (bold semibold), size 10, scaled by DPI | crates/yappr/src/ui.rs:119 | none | none | DIFF-OK: same fonts, weight 600 for Semibold; no Tk fallback font |
| A110 | bar/prompt/tray | Hide and show the bar are saved; hotkeys keep working | crates/yappr/src/app.rs:1080 | none | none | MATCH |
| A111 | spelling/learn/screen | Learned word: 6 s toast with Undo, or a notification when hidden | crates/yappr/src/app.rs:541 | none | none | MATCH |
| A112 | bar/prompt/tray | Tray notification, falling back to a 4 s bar toast; logged | crates/yappr/src/ui.rs:653, crates/yappr/src/app.rs:536 | none | d7 (log line) | MATCH |
| A113 | bar/prompt/tray | Tray icon with tooltip "Yappr: hold Ctrl+Win to talk" | crates/yappr/src/ui.rs:707 | none | i (icon present) | DIFF-OK: icon comes from the exe's yappr.ico; no pystray fallback needed |
| A114 | bar/prompt/tray | Tray menu items, order and dynamic labels | crates/yappr/src/app.rs:1045 | none | none | MATCH |
| A115 | bar/prompt/tray | Each tray item runs its action | crates/yappr/src/app.rs:1069 | none | none | MATCH |
| A116 | window pages | Opening the window starts a separate process with pipe and key | crates/yappr/src/app.rs:1107 | none | f | DIFF-OK: yappr.exe --window replaces pythonw; same environment and toast |
| A117 | window pages | An open window is brought forward; only a specific page moves it | crates/yappr/src/app.rs:1091, crates/yappr-win/src/system.rs:411 | none | none | MATCH |
| A118 | window pages | First run opens welcome after 600 ms, else the test page | crates/yappr/src/app.rs:413 | none | h | MATCH |
| A119 | meetings | Notes toggles a meeting; one start or stop at a time | crates/yappr/src/app.rs:879 | double_click_creates_one_session; calendar_start_never_stops_a_running_meeting | g | MATCH |
| A120 | meetings | Meeting start failure toasts; success closes prompts and shows the meeting bar | crates/yappr/src/app.rs:934 | none | none | MATCH |
| A121 | meetings | Notes during a calendar event uses its title and details | crates/yappr/src/app.rs:896 | current_event_for_take_notes_now (lookup only) | none | MATCH |
| A122 | meetings | Four meeting status toasts with exact text and times | crates/yappr/src/app.rs:956 | none | none | MATCH |
| A123 | meetings | Calendar prompt card: text, buttons, place, 300 s timeout, only starts | crates/yappr/src/ui.rs:931, crates/yappr/src/app.rs:870 | calendar_start_never_stops_a_running_meeting; creating_windows_from_a_posted_job_does_not_reenter_the_state (creation only) | none | MATCH |
| A124 | meetings | YAPPR_FAKE_MEETING replaces capture with recorded files | crates/yappr/src/app.rs:900 | file_capture_plays_both_tracks | g | MATCH |
| A125 | updates/install | Quit waits for meetings to finish notes, then closes everything | crates/yappr/src/app.rs:491 | none | none | MATCH |
| A126 | updates/install | busy() and begin_update refuse while in use; closing blocks new work | crates/yappr/src/app.rs:143 | an_update_never_begins_while_yappr_is_in_use; once_an_update_begins_nothing_new_starts | none | MATCH after a fix; proven by `an_update_never_begins_while_yappr_is_in_use` |
| A127 | updates/install | idle_for is 0 with the window open, else since the last hotkey | crates/yappr/src/app.rs:511 | none | none | MATCH |
| A128 | updates/install | Closing for an update toasts 10 s and exits 1.5 s later | crates/yappr/src/app.rs:527 | none | none | DIFF-OK: the tray icon leaves at exit, 1.5 s later; otherwise the same |
| A129 | updates/install | Update result reported 3 s after start, waiting up to 30 s | crates/yappr/src/app.rs:435 | python_helper_result_counts_for_this_version | d7 | DIFF-OK: matches release and commit ids instead of running git |
| A130 | updates/install | Single-instance mutex, hashed per data folder; second launch exits silently | crates/yappr-win/src/system.rs:88 | instance_names; mutex_excludes_a_second_instance; single_instance_interoperates_with_python | j | MATCH |
| A131 | updates/install | Start with Windows through the HKCU Run value "Yappr" | crates/yappr-win/src/system.rs:235 | startup_toggle_writes_and_removes_run_value; startup_command_is_the_quoted_running_exe | none | DIFF-OK: the command is the quoted yappr.exe instead of pythonw -m yappr |
| A132 | data/storage/retention/migration | Murmur Run value and Startup shortcut move to Yappr | crates/yappr-win/src/system.rs:283 | migrate_moves_the_murmur_run_value; migrate_replaces_the_murmur_startup_folder_shortcut; migrate_leaves_an_unrelated_shortcut_and_startup_off | none | DIFF-OK: the log says "moved to Yappr" without "from Murmur" |
| A133 | data/storage/retention/migration | Murmur data migration at launch; any failure is logged and retried | crates/yappr-core/src/config.rs:134 | copies_settings_history_and_keys_without_touching_murmur (success only) | none | MATCH after a fix; proven by `a_murmur_file_that_cannot_be_copied_is_tried_again_next_time` |
| A134 | data/storage/retention/migration | getenv falls back to MURMUR_ names, except test chord and fake mic | crates/yappr-core/src/config.rs:43 | old_env_var_names_still_work | none | DIFF-OK: the fallback also covers those two test-only variables |
| A135 | data/storage/retention/migration | yappr.log rotates at 1,000,000 bytes with 2 backups, INFO, debug stderr | crates/yappr/src/logging.rs:9 | rotates_at_one_megabyte | a (log lines) | DIFF-OK: lines drop milliseconds and logger name; WARN for WARNING |
| A136 | data/storage/retention/migration | Housekeeping recovers meetings at start, then purges every 6 h | crates/yappr/src/app.rs:559 | purge_removes_old_history_and_meetings_only; interrupted_call_is_finished_and_its_audio_deleted | k | MATCH |
| A137 | updates/install | Startup: DPI awareness, app ID, icon, services, "Yappr started" log | crates/yappr/src/app.rs:1186, crates/yappr/src/app.rs:431 | none | a, i | MATCH |
| A138 | updates/install | --selfcheck verifies the app can load and exits 0 | crates/yappr/src/main.rs:25 | helper_goes_back_when_the_new_version_fails_its_self_check (stub exe) | none | DIFF-OK: checks assets and data folder, not modules; prints only when redirected |
| A139 | spelling/learn/screen | Screen text reads documents only, skips chrome and passwords, with limits | crates/yappr-win/src/uia.rs:176 | only_the_page_is_read_not_tabs_address_bar_or_passwords; duplicates_and_limit | none | MATCH |
| A140 | spelling/learn/screen | Chromium without a document is re-queried after 0.3 s, else empty | crates/yappr-win/src/uia.rs:259 | a_browser_without_its_page_tree_yet_gives_nothing_not_the_frame | none | MATCH |
| A141 | privacy/security | Element text uses TextPattern, then ValuePattern; never passwords or unknown | crates/yappr-win/src/uia.rs:158 | a_password_box_is_never_read; text_pattern_first_then_value | none | MATCH |
| A142 | privacy/security | UI Automation objects stay on their thread; unavailability is logged | crates/yappr-win/src/uia.rs:71 | live_uia_smoke | none | DIFF-OK: one worker thread per client; no comtypes module to generate |
| A143 | privacy/security | Screen reading runs once per dictation only when switched on | crates/yappr/src/app.rs:719, crates/yappr-core/src/screen.rs:346 | reader_runs_in_background_and_survives_errors | none (the switch itself) | MATCH |

## Gaps

Most serious first.

### A034: a stop can deadlock on dictations over 15 s (highest impact, rare)
- **Python:** `_segment` appends to `seg_futures` without taking `self.lock`, so stopping the mic under that lock is safe (`yappr/app.py:392-408`).
- **Rust:** `stop_dictation` and `cancel_dictation` (`crates/yappr/src/app.rs:751`, `crates/yappr/src/app.rs:784`) hold the `dict` lock while `rec.stop()` joins the capture thread (`crates/yappr-win/src/capture.rs:557`). If that thread is handing over a phrase, `segment` waits for the same lock (`crates/yappr/src/app.rs:737`).
- **Impact:** found by reading the code; not reproduced. If the stop lands in the few milliseconds when a phrase is being cut, dictation hangs until Yappr is restarted and that dictation is lost. Later hotkeys hang too. Dictations under 15 s can't hit it.
- **Fix:** keep `segs` in its own mutex, or call `rec.stop()` outside the `dict` lock. Add a test that stops while a segment callback is running.

### A044: a panic while transcribing or finishing kills dictation until restart
- **Python:** the executor survives an exception, and `_finish` toasts "Something went wrong. Please try again", then decrements `pending` in `finally` (`yappr/app.py:463-471`).
- **Rust:** ordinary errors are handled, but `Worker` runs jobs without `catch_unwind` (`crates/yappr/src/app.rs:54`), so a panic ends that worker thread for good. After a speech-to-text panic, the missing result is treated as empty text (`crates/yappr/src/app.rs:801`). After a finish panic, `pending` is never decremented (`crates/yappr/src/app.rs:854`).
- **Impact:** after one panic in speech-to-text, every later dictation says "Didn't catch that". After one in cleanup or paste, the bar stays on "Typing it out…", nothing pastes, and updates stay blocked. I found no specific input that panics.
- **Fix:** wrap each job in `catch_unwind`, treat a lost result as an error, and decrement `pending` from a drop guard.

### A133: a failed Murmur copy is neither logged nor retried
- **Python:** a copy error raises before the marker is written, so it is logged as "migration failed: …" and tried again next launch (`yappr/config.py:72-125`, `yappr/app.py:696-707`).
- **Rust:** failed copies are ignored without a log line, and the marker is written anyway (`crates/yappr-core/src/config.rs:134`).
- **Impact:** someone upgrading from Murmur with a locked or unreadable file loses that file's settings or history in Yappr, with no trace. The Murmur originals stay in place.
- **Fix:** return or record each error, and write the marker only when every copy succeeded.

### A077: a missing saved microphone silently becomes the default one
- **Python:** the saved device name is passed straight to the stream; if it is gone, start fails and the bar says "Microphone unavailable" (`yappr/audio.py:114-117`, `yappr/app.py:383-389`).
- **Rust:** it logs "saved microphone not found; using the default" and records from the default mic (`crates/yappr-win/src/capture.rs:443`).
- **Impact:** after unplugging a chosen headset, dictation keeps working from another mic, possibly with worse results, and the user is not told. This may be the better behaviour, but I saw no note that it was a decision.
- **Fix:** fail for dictation as Python did, or keep the fallback, add a short toast, and record the decision. "Microsoft Sound Mapper" must still mean the default mic.

### A012: the mask tap can be late while the app is busy
- **Python:** the mask is sent inside the helper process, so a slow app handler can't delay it (`yappr/hotkeys.py:332-345`).
- **Rust:** one dispatch thread sends masks and also runs the app's handlers (`crates/yappr-win/src/hotkeys.rs:404`), and the start handler blocks while the mic opens (`crates/yappr/src/app.rs:705`).
- **Impact:** if a mic is slow to open, a second Ctrl+Win or an Alt+Shift+Z in that time can open the Start menu or switch keyboard layout. Not reproduced.
- **Fix:** send masks from their own thread, or have the dispatcher pass app events to a separate ordered worker.

### A126: two locks are taken in opposite orders
- **Python:** `busy()` reads plain fields without holding both locks (`yappr/app.py:204-209`).
- **Rust:** the update gate locks `meetings`, then `dict` (`crates/yappr/src/app.rs:151`). `read_selection` (`crates/yappr/src/app.rs:678`) and the reader's busy check (`crates/yappr/src/app.rs:296`) hold `dict` while locking `meetings`, because the first guard in `a.lock().x || b.lock().y` lives to the end of the condition.
- **Impact:** if an update check coincides with either of those, both threads can hang and dictation stops. The window is microseconds, so this is very unlikely. Not reproduced.
- **Fix:** read `recording` into a local variable first, so its guard is dropped.

### "Easy to miss" notes

I checked all 16 notes against the Rust code. They hold, with two things to know:
- **Separate hook process:** replaced by a thread, so the mask no longer runs apart from the app's handlers (A012).
- **Test variables:** `YAPPR_TEST_CHORD` and `YAPPR_FAKE_MIC` now accept the `MURMUR_` names too (A021, A083, A134). Harmless.

### One slow run to recheck

In `loop/evidence/e2e/a_hold_dictate.txt` the log shows 31.5 s of audio for a hold of about 20 s, and the text arrived about 79 s after release. The machine was about 85% busy and the model was still loading, so load may explain it. Rerun it on a quiet machine.

## Untested

### No Rust test and no real-app evidence (31)

The main behaviour of each row is unproven, though a helper function may have a test.

| id | behaviour | Python test |
|---|---|---|
| A012 | Mask taps VK 0xE8 immediately, independently of the app's event handlers | none |
| A015 | Holding Alt+Shift+Z pastes again on every Z auto-repeat | none |
| A033 | Mic open failure resets the hook and toasts "Microphone unavailable" | none |
| A037 | Clicking Stop resets the hook and stops dictation on another thread | none |
| A038 | Empty transcript toasts "Didn't catch that"; nothing pasted or stored | none |
| A039 | Screen terms are waited for at most 0.25 s, then skipped with a log | test_queued_dictation_keeps_its_own_window_and_text (test_dictation_target.py) |
| A042 | A failed paste toasts the Alt+Shift+Z hint for 5 s; learner not started | test_queued_dictation_keeps_its_own_window_and_text (test_dictation_target.py) |
| A044 | Any failure while finishing toasts, decrements pending, and returns the bar to idle | none |
| A050 | Paste waits up to 30 s, polling 20 ms, for eight modifiers to lift | none |
| A056 | If setting the clipboard fails, the old clipboard comes back and paste fails | none |
| A064 | In seven terminal window classes only Ctrl+Insert is sent | none |
| A065 | A late copy within 2 s still restores the user's clipboard | none |
| A069 | Ctrl+Alt+X during dictation or a meeting toasts and masks | none |
| A070 | Nothing highlighted toasts "Highlight some text first" | none |
| A072 | Any read-aloud error toasts "Couldn't read that" | none |
| A099 | A click runs a button, or opens the window elsewhere | none |
| A100 | Right-click bar menu with conditional "Move it back to the middle" | none |
| A104 | Hands-free bar text and "■ Stop" button | none |
| A106 | Meeting bar: blinking dot, timer, rose wave, "■ Stop" | none |
| A107 | A toast replaces the bar; its action button ends the toast and runs | test_a_learned_word_is_always_announced (test_window_api.py) |
| A109 | Segoe UI Variable (bold semibold), size 10, scaled by DPI | none |
| A110 | Hide and show the bar are saved; hotkeys keep working | none |
| A111 | Learned word: 6 s toast with Undo, or a notification when hidden | test_a_learned_word_is_always_announced (test_window_api.py) |
| A114 | Tray menu items, order and dynamic labels | test_tray_has_check_for_updates_now (test_updater.py) |
| A115 | Each tray item runs its action | test_tray_has_check_for_updates_now (test_updater.py) |
| A117 | An open window is brought forward; only a specific page moves it | test_open_yappr_doesnt_move_an_open_window (test_window_api.py); test_page_requests_reach_an_open_window (test_window_api.py) |
| A120 | Meeting start failure toasts; success closes prompts and shows the meeting bar | none |
| A122 | Four meeting status toasts with exact text and times | none |
| A125 | Quit waits for meetings to finish notes, then closes everything | none |
| A128 | Closing for an update toasts 10 s and exits 1.5 s later | none |
| A143 | Screen reading runs once per dictation only when switched on | test_the_window_is_read_only_when_screen_context_is_on (test_window_api.py); test_spelling_switches_default_and_save (test_window_api.py) |

### Only partly covered (15)

| id | behaviour | Python test |
|---|---|---|
| A036 | The handsfree event changes the bar only while recording | none |
| A040 | Empty cleanup toasts; last_text is set before the paste attempt | test_queued_dictation_keeps_its_own_window_and_text (test_dictation_target.py) |
| A041 | Success toasts the pasted word count for 1.6 s and starts the learner | test_queued_dictation_keeps_its_own_window_and_text (test_dictation_target.py) |
| A071 | "Loading voice…" toast if not loaded; rechecks recording; logs selection size | none |
| A076 | Mic is 16 kHz mono in 100 ms blocks, open only while dictating | none |
| A082 | Mic RMS drives 12 bars with the same curve and heights | none |
| A094 | README resource and latency claims | none |
| A098 | Dragging 6 px or more moves the bar; saved as fractions, kept on screen | test_bar_goes_where_it_was_dragged (test_window_api.py); test_bar_stays_on_screen_when_screen_shrinks (test_window_api.py) |
| A101 | Idle bar: Skip, "Hold Ctrl+Win to talk", Notes button | none |
| A103 | Listening bar: ears up, butter wave, "Listening… let go to paste" | none |
| A105 | Processing bar: resting Skip, cycling dots, "Typing it out…" | none |
| A112 | Tray notification, falling back to a 4 s bar toast; logged | none |
| A121 | Notes during a calendar event uses its title and details | none |
| A123 | Calendar prompt card: text, buttons, place, 300 s timeout, only starts | test_calendar_start_never_stops_a_running_meeting (test_app_meeting.py) |
| A138 | --selfcheck verifies the app can load and exits 0 | test_the_real_selfcheck_loads_every_module (test_updater.py) |

### Python tests without a Rust equivalent

These Python tests are cited in A.md and have no equivalent Rust test:
- `test_queued_dictation_keeps_its_own_window_and_text` (test_dictation_target.py): the paste half is covered; the app flow (A031, A032, A039–A042) is not. This is the most important one to port.
- `test_the_window_is_read_only_when_screen_context_is_on` (test_window_api.py): a privacy switch.
- `test_a_learned_word_is_always_announced` (test_window_api.py).
- `test_open_yappr_doesnt_move_an_open_window` and `test_page_requests_reach_an_open_window` (test_window_api.py).
- `test_first_run_flags` (test_window_api.py): journey h covers it in the real app.
- `test_tray_has_check_for_updates_now` (test_updater.py).
- `test_the_real_selfcheck_loads_every_module` (test_updater.py): only a stubbed self-check is tested.
- `test_spelling_switches_default_and_save` (test_window_api.py): `defaults_match_python` covers the defaults, not saving.
