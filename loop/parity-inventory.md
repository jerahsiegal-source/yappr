# Parity inventory

Every behaviour found in the Python app at f8eef60 (596 rows), and what shows the Rust app does the same. Built by `loop/parity/build.py`
from the four code reviews in `loop/parity/` and the records in `loop/evidence/e2e/` (a real PC) and
`loop/evidence/clean-pc/` (a GitHub PC without Python); run it again after the journeys.

| Kind of proof | Rows | Meaning |
|---|---|---|
| app | 259 | seen in the running yappr.exe, driven by real keys and its real window (`tools/e2e_rust/run.py`) |
| test | 268 | an automated test of the same code, with stand-ins for Windows or the network where needed |
| CI | 5 | shown by a GitHub workflow |
| not applicable or deliberate difference | 24 | the Python-only part is gone, or the new behaviour is described in the last column |
| read only | 40 | code compared by reading; it can't be made to happen from outside |

Journeys use a recorded voice instead of a microphone and a local stand-in for the AI service.
Rows that say “test” were not separately watched in the app.

| Id | Behaviour | Proof | Where | Compared with Python |
|---|---|---|---|---|
| A001 | Ctrl+Win down in either order, no Alt/Shift, emits mask then start | app | a_hold_dictate; `hold_to_talk_ctrl_then_win`; `hold_win_then_ctrl_release_ctrl_first` | same |
| A002 | Releasing either chord key after 0.30 s or more emits stop | app | a_hold_dictate; `hold_to_talk_ctrl_then_win`; `hold_win_then_ctrl_release_ctrl_first` | same |
| A003 | A tap under 0.30 s emits cancel: nothing pasted, no toast | app | c_cancel; `short_tap_cancels` | same |
| A004 | The chord does not start while Alt or Shift is held | test | `ctrl_alt_win_does_not_start` | same |
| A005 | Space during a hold switches to hands-free; Space down, repeats and up swallowed | app | b_handsfree; `handsfree_then_stop_with_chord` | same |
| A006 | Hands-free survives release; the next chord press stops it on key-down | app | b_handsfree; `handsfree_then_stop_with_chord` | same |
| A007 | After a stop or cancel the chord must be fully released before a new start | app | c_cancel; `handsfree_then_stop_with_chord` | same |
| A008 | Chord plus another key cancels and the key passes through | app | c_cancel; `windows_shortcut_cancels_and_passes_through` | same |
| A009 | Space without the chord is untouched | test | `space_without_chord_is_untouched` | same |
| A010 | Win auto-repeats after a mask are swallowed until the real Win key-up | test | `win_repeat_cannot_unmask_start` | same |
| A011 | A fresh Win press after release goes to Windows unchanged | test | `win_repeat_cannot_unmask_start` | same |
| A012 | Mask taps VK 0xE8 immediately, independently of the app's event handlers | test | `a_mask_is_sent_at_once_while_a_handler_is_busy` | same (after a fix) |
| A013 | Alt+Shift+Z emits mask, paste_last; Z down and up suppressed | app | c_paste_last; `alt_shift_z_pastes_last_and_is_suppressed` | same |
| A014 | Plain Z, or Z with Ctrl or Win, is never intercepted | test | `plain_z_untouched` | same |
| A015 | Holding Alt+Shift+Z pastes again on every Z auto-repeat | read only | r_edges: “holding Alt+Shift+Z pastes once for each repeat” | same |
| A016 | Ctrl+Alt+X emits read once per press, no mask; all X events suppressed | app | e_read_aloud; `ctrl_alt_x_reads_and_key_is_swallowed` | same |
| A017 | Ctrl+Alt+P emits mask, read_pause once per press | app | e_read_aloud; `pause_and_speed_keys` | same |
| A018 | Ctrl+Alt+] and [ emit mask and faster/slower on every repeat | app | e_read_aloud; `pause_and_speed_keys` | same |
| A019 | Read keys need exactly Ctrl+Alt, no Win or Shift | test | `read_keys_need_exactly_ctrl_alt`; `plain_x_typing_untouched` | same |
| A020 | AltGr combinations pass through; Right Ctrl+Right Alt still triggers | test | `altgr_characters_are_not_swallowed`; `right_ctrl_right_alt_still_reads` | same |
| A021 | YAPPR_TEST_CHORD replaces Ctrl+Win; an invalid chord is an error | app | a_hold_dictate; b_handsfree; c_paste_last; e_read_aloud; `test_chord_ctrl_alt_and_product_chord_ignored`; `bad_chord_rejected` | different on purpose: also accepts MURMUR_TEST_CHORD; invalid chord is logged instead of crashing the helper |
| A022 | The hook ignores events tagged YAPR; every injected key carries the tag | app | a_hold_dictate; `live_hook_sees_test_chord_and_ignores_tagged_events` | same |
| A023 | An exception in the hook callback never blocks keyboard input | read only | the hook callback catches panics (hotkeys.rs, hook_proc) and passes the key on | same |
| A024 | Missed key-ups are healed: 100 ms poll, held 0.3 s or more, two checks | app | a_hold_dictate; `hook_events_are_dispatched_off_the_hook_thread_and_resync_heals_missed_ups` | same |
| A025 | The hook runs in a separate above-normal helper process | app | a_hold_dictate | different on purpose: Python-only helper; now a time-critical thread in yappr.exe |
| A026 | Helper protocol over stdin and stdout: events, reset, copy | app | a_hold_dictate; `hook_events_are_dispatched_off_the_hook_thread_and_resync_heals_missed_ups` | different on purpose: direct calls replace the pipe; same event names |
| A027 | A dead hotkey helper is restarted within 1 s | not applicable or deliberate difference | - | different on purpose: there is no helper process to die or restart |
| A028 | On quit the helper closes within 2 s or is killed | not applicable or deliberate difference | - | different on purpose: stopping the hook thread replaces it; process exit ends everything |
| A029 | Hook start fails after 5 s; SetWindowsHookEx failure is logged | read only | Windows refuses a hook only when it is out of resources; the error is logged and returned | same |
| A030 | Each hotkey logs its name, recording and pending, and updates last_input | app | a_hold_dictate; b_handsfree; c_paste_last | same |
| A031 | Start: sets target, stops learner and reader, preloads STT, opens mic, shows listening | app | a_hold_dictate; e_read_aloud | same |
| A032 | A new dictation may start while earlier ones finish; pasted in order | app | d_back_to_back | same |
| A033 | Mic open failure resets the hook and toasts "Microphone unavailable" | app | o_states: “a microphone that won't open says so” | same |
| A034 | Stop: 15 s or less is one pass, longer uses queued segments plus tail | app | a_hold_dictate; `stopping_while_a_phrase_is_handed_over_does_not_hang` | same (after a fix) |
| A035 | Cancel discards audio; bar returns to processing, meeting or idle | app | c_cancel | same |
| A036 | The handsfree event changes the bar only while recording | app | b_handsfree | same |
| A037 | Clicking Stop resets the hook and stops dictation on another thread | app | o_states: “the bar's Stop ends a hands-free dictation” | same |
| A038 | Empty transcript toasts "Didn't catch that"; nothing pasted or stored | test | `transcribe_short_or_silent_is_empty` | same |
| A039 | Screen terms are waited for at most 0.25 s, then skipped with a log | test | `a_slow_screen_is_given_up_on_in_time` | same |
| A040 | Empty cleanup toasts; last_text is set before the paste attempt | app | c_paste_last | same |
| A041 | Success toasts the pasted word count for 1.6 s and starts the learner | app | d_back_to_back | same |
| A042 | A failed paste toasts the Alt+Shift+Z hint for 5 s; learner not started | app | m_app: “it says how to paste it” | same |
| A043 | Each non-empty dictation appends one history line after the paste attempt | app | a_hold_dictate; `history_roundtrip` | same |
| A044 | Any failure while finishing toasts, decrements pending, and returns the bar to idle | test | `a_crash_in_one_job_does_not_end_the_worker` | same (after a fix) |
| A045 | One log line per dictation with audio, ready, STT time and method | app | a_hold_dictate; b_handsfree; d_back_to_back | same |
| A046 | While closing for an update the start hotkey is ignored | test | `once_an_update_begins_nothing_new_starts` | same |
| A047 | Alt+Shift+Z pastes last text into the focused window, or "Nothing to paste yet" | app | c_paste_last; `original_window_and_explicit_paste_last` | same |
| A048 | last_text is restored from the last history line at startup | app | c_paste_last | same |
| A049 | Automatic paste needs the original window; target 0 or changed pastes nothing | test | `no_paste_if_target_missing_or_changed` | same |
| A050 | Paste waits up to 30 s, polling 20 ms, for eight modifiers to lift | read only | r_edges: “nothing is pasted while Alt or Shift is still held” | same |
| A051 | The clipboard is opened with 50 tries, 10 ms apart | read only | r_edges: “also when the clipboard was busy” | same |
| A052 | Snapshot order: text, privacy markers, other formats; GDI and synthesized skipped | app | d_back_to_back; `snapshot_restores_non_text_formats`; `password_manager_privacy_marker_survives` | same |
| A053 | Snapshot budget 0.15 s or 32 MiB, text always kept, logged when partial | app | d_back_to_back; `snapshot_over_budget_still_keeps_text` | same |
| A054 | An unavailable clipboard abandons the paste untouched | test | `unavailable_clipboard_is_left_alone` | same |
| A055 | Dictation text carries the exclude-from-history format | test | `private_text_is_marked_for_no_history` | same |
| A056 | If setting the clipboard fails, the old clipboard comes back and paste fails | test | `text_that_cannot_be_put_on_the_clipboard_gives_the_old_clipboard_back` | same |
| A057 | Focus is rechecked 30 ms after setting; a change restores and sends nothing | test | `focus_changes_during_clipboard_setup` | same |
| A058 | Paste is one SendInput batch: LCtrl down, V down, V up, LCtrl up | app | a_hold_dictate; `original_window_and_explicit_paste_last` | same |
| A059 | The original clipboard returns after 1.0 s if newest and unchanged | app | d_back_to_back; `delayed_restore_only_if_clipboard_still_ours_and_newest` | same |
| A060 | Back-to-back pastes carry the user's original snapshot forward | app | d_back_to_back; `back_to_back_pastes_keep_the_users_original_clipboard` | same |
| A061 | Restore puts back every snapshotted format, including privacy markers | app | d_back_to_back; `password_manager_privacy_marker_survives`; `snapshot_restores_non_text_formats` | same |
| A062 | One process-wide lock serializes paste, restore and copy | read only | r_edges: “and the clipboard comes back after all of them” | same |
| A063 | Read copy: Ctrl+Insert, then Ctrl+C, with waits; user's clipboard restored | app | e_read_aloud | same |
| A064 | In seven terminal window classes only Ctrl+Insert is sent | read only | r_edges: “reading in a terminal never interrupts the program” | same |
| A065 | A late copy within 2 s still restores the user's clipboard | read only | r_edges: “a copy that arrives late is undone” | same |
| A066 | Copy releases held Alt/Shift/Win, then presses them back with a mask | app | e_read_aloud; `copy_releases_alt_for_the_app_then_presses_it_back`; `copy_does_not_press_back_a_key_the_user_let_go`; `copy_without_ctrl_held_presses_and_releases_ctrl` | same |
| A067 | A re-pressed modifier left logically down is released after 0.15 s | test | `heal_releases_a_modifier_left_logically_down` | same |
| A068 | Ctrl+Alt+X while reading stops; during a copy it only masks | app | e_read_aloud | same |
| A069 | Ctrl+Alt+X during dictation or a meeting toasts and masks | app | m_app: “reading is refused during notes” | same |
| A070 | Nothing highlighted toasts "Highlight some text first" | app | m_app: “nothing highlighted says so” | same |
| A071 | "Loading voice…" toast if not loaded; rechecks recording; logs selection size | app | e_read_aloud | same |
| A072 | Any read-aloud error toasts "Couldn't read that" | read only | r_edges: “a voice that can't load says so, and Yappr keeps running” | same |
| A073 | Ctrl+Alt+P toggles pause only while reading, toasting Paused or Reading | app | e_read_aloud; `pause_outputs_silence_and_resumes_where_it_was` | same |
| A074 | Speed keys change by 0.1 within 0.8–2.0, save, apply and toast | app | e_read_aloud; `speed_is_clamped` | same |
| A075 | Starting a dictation stops read-aloud first | app | e_read_aloud; `stop_silences_and_stops_producing` | same |
| A076 | Mic is 16 kHz mono in 100 ms blocks, open only while dictating | test | `live_mic_records_three_seconds` | different on purpose: WASAPI plus resampler replaces PortAudio MME; same blocks and lifetime |
| A077 | Saved mic is used strictly; if missing, dictation fails with a toast | test | `saved_mme_names_match_wasapi_endpoints`; `another_microphone_than_the_chosen_one_is_noticed` | different on purpose after a fix: uses the default microphone, like Python's fallback, and now says so; `another_microphone_than_the_chosen_one_is_noticed` (the toast itself not seen in the app) |
| A078 | The mic list is MME inputs as "name, MME", sorted and unique | test | `input_devices_match_python_sounddevice` | same |
| A079 | At 15 s or more a phrase is cut mid-pause and transcribed in background | app | a_hold_dictate; b_handsfree; `cuts_in_middle_of_real_pause`; `short_gap_is_not_a_pause`; `no_cut_before_min_len` | same |
| A080 | Early cuts are rejected; a forced cut comes past four times the minimum | test | `recorder_cuts_a_breathless_run_anyway` | same |
| A081 | Stop returns the unsent tail and reports level 0.0 | test | `recorder_hands_off_phrases_at_pauses_and_keeps_the_tail` | same |
| A082 | Mic RMS drives 12 bars with the same curve and heights | app | i_bar_tray | same |
| A083 | YAPPR_FAKE_MIC plays a 16 kHz WAV, then silence | app | a_hold_dictate; b_handsfree; d_back_to_back; `fake_mic_plays_the_file_in_real_time_then_silence` | different on purpose: also accepts MURMUR_ name; a bad file fails at start, not silently |
| A084 | Edge silence is trimmed before transcription; quiet audio counts as empty | test | `trim_silence_matches_python`; `trim_silence_edges` | same |
| A085 | Under 0.25 s after trimming returns "" without loading the model | test | `transcribe_short_or_silent_is_empty`; `missing_files_is_an_error_not_a_panic` | same |
| A086 | Parakeet v2 int8, 4 threads, arena off, spinning off, quiet ORT log | app | a_hold_dictate; `transcribe_matches_python` | different on purpose: model name and quantization are fixed; those settings had no UI |
| A087 | Model loads on demand, preloaded at start, with a 0.5 s warm-up | app | a_hold_dictate; `load_pin_idle_unload_reload` | same |
| A088 | A space goes between a letter and $, € or £ | test | `fix_spacing_like_python` | same |
| A089 | Model unloads after the idle setting, checked every 15 s, unless pinned | test | `load_pin_idle_unload_reload` | same |
| A090 | A run lock serializes inference; meeting segments release it in between | test | `load_pin_idle_unload_reload` | same |
| A091 | Silero: one thread, 25 s maximum speech, 500 ms minimum silence | app | g_meeting; `params_match_python`; `segments_match_python_meeting` | same |
| A092 | Nested background work runs the process at below-normal priority | test | `background_priority_nests` | same |
| A093 | Importing yappr caps BLAS threads to 1 | not applicable or deliberate difference | - | different on purpose: Python-only; there is no NumPy or BLAS in the Rust app |
| A094 | README resource and latency claims | not applicable or deliberate difference | - | different on purpose: a claim, not code; the Rust numbers still need measuring |
| A095 | Bar redraws every 60 or 250 ms, none while idle except 30 s refresh | app | i_bar_tray | same |
| A096 | Bar is a topmost, no-activate tool window drawn as a dark pill | app | i_bar_tray; `creating_windows_from_a_posted_job_does_not_reenter_the_state` | different on purpose: per-pixel alpha replaces the key colour; same size and colours |
| A097 | Default position is bottom centre, 10 px above the work-area bottom | app | i_bar_tray; `origin_default_and_dragged` | same |
| A098 | Dragging 6 px or more moves the bar; saved as fractions, kept on screen | test | `origin_default_and_dragged` | same |
| A099 | A click runs a button, or opens the window elsewhere | app | o_states: “the bar's Stop ends a hands-free dictation” | same |
| A100 | Right-click bar menu with conditional "Move it back to the middle" | app | o_states: “the bar's own menu” | same |
| A101 | Idle bar: Skip, "Hold Ctrl+Win to talk", Notes button | app | i_bar_tray | same |
| A102 | Meeting within 15 min shows a countdown and "Take notes" | test | `countdown_text` | same |
| A103 | Listening bar: ears up, butter wave, "Listening… let go to paste" | app | i_bar_tray | same |
| A104 | Hands-free bar text and "■ Stop" button | app | o_states: “the bar's Stop ends a hands-free dictation” | same |
| A105 | Processing bar: resting Skip, cycling dots, "Typing it out…" | app | i_bar_tray | same |
| A106 | Meeting bar: blinking dot, timer, rose wave, "■ Stop" | read only | r_edges: “the bar's timer and wave move while notes are taken” | same |
| A107 | A toast replaces the bar; its action button ends the toast and runs | app | n_context: “Undo takes the word back” | same |
| A108 | Missing Skip images fall back to a butter circle | not applicable or deliberate difference | - | different on purpose: the images are embedded in the exe, so they can't go missing |
| A109 | Segoe UI Variable (bold semibold), size 10, scaled by DPI | not applicable or deliberate difference | - | different on purpose: same fonts, weight 600 for Semibold; no Tk fallback font |
| A110 | Hide and show the bar are saved; hotkeys keep working | app | m_app: “tray hides and shows the bar, and it is saved” | same |
| A111 | Learned word: 6 s toast with Undo, or a notification when hidden | app | n_context: “Undo takes the word back” | same |
| A112 | Tray notification, falling back to a 4 s bar toast; logged | app | evidence/d7/upgrade-from-python.txt | same |
| A113 | Tray icon with tooltip "Yappr: hold Ctrl+Win to talk" | app | i_bar_tray | different on purpose: icon comes from the exe's yappr.ico; no pystray fallback needed |
| A114 | Tray menu items, order and dynamic labels | app | m_app: “tray menu items” | same |
| A115 | Each tray item runs its action | app | n_context: “the tray's Settings and Meeting notes move an open window; Open Yappr doesn't” | same |
| A116 | Opening the window starts a separate process with pipe and key | app | f_window | different on purpose: yappr.exe --window replaces pythonw; same environment and toast |
| A117 | An open window is brought forward; only a specific page moves it | app | n_context: “the tray's Settings and Meeting notes move an open window; Open Yappr doesn't” | same |
| A118 | First run opens welcome after 600 ms, else the test page | app | h_first_run | same |
| A119 | Notes toggles a meeting; one start or stop at a time | app | g_meeting; `double_click_creates_one_session`; `calendar_start_never_stops_a_running_meeting` | same |
| A120 | Meeting start failure toasts; success closes prompts and shows the meeting bar | app | o_states: “notes that can't start say so” | same |
| A121 | Notes during a calendar event uses its title and details | test | `current_event_for_take_notes_now` | same |
| A122 | Four meeting status toasts with exact text and times | app | o_states: “a summary that fails says so” | same |
| A123 | Calendar prompt card: text, buttons, place, 300 s timeout, only starts | test | `calendar_start_never_stops_a_running_meeting`; `creating_windows_from_a_posted_job_does_not_reenter_the_state` | same |
| A124 | YAPPR_FAKE_MEETING replaces capture with recorded files | app | g_meeting; `file_capture_plays_both_tracks` | same |
| A125 | Quit waits for meetings to finish notes, then closes everything | app | m_app: “quitting finishes the notes first” | same |
| A126 | busy() and begin_update refuse while in use; closing blocks new work | test | `an_update_never_begins_while_yappr_is_in_use`; `once_an_update_begins_nothing_new_starts` | same (after a fix) |
| A127 | idle_for is 0 with the window open, else since the last hotkey | app | p_update: “installs itself once idle” | same |
| A128 | Closing for an update toasts 10 s and exits 1.5 s later | app | p_update: “installs itself once idle” | different on purpose: the tray icon leaves at exit, 1.5 s later; otherwise the same |
| A129 | Update result reported 3 s after start, waiting up to 30 s | app | evidence/d7/upgrade-from-python.txt; `python_helper_result_counts_for_this_version` | different on purpose: matches release and commit ids instead of running git |
| A130 | Single-instance mutex, hashed per data folder; second launch exits silently | app | j_single_instance; `instance_names`; `mutex_excludes_a_second_instance`; `single_instance_interoperates_with_python` | same |
| A131 | Start with Windows through the HKCU Run value "Yappr" | test | `startup_toggle_writes_and_removes_run_value`; `startup_command_is_the_quoted_running_exe` | different on purpose: the command is the quoted yappr.exe instead of pythonw -m yappr |
| A132 | Murmur Run value and Startup shortcut move to Yappr | test | `migrate_moves_the_murmur_run_value`; `migrate_replaces_the_murmur_startup_folder_shortcut`; `migrate_leaves_an_unrelated_shortcut_and_startup_off` | different on purpose: the log says "moved to Yappr" without "from Murmur" |
| A133 | Murmur data migration at launch; any failure is logged and retried | test | `copies_settings_history_and_keys_without_touching_murmur`; `a_murmur_file_that_cannot_be_copied_is_tried_again_next_time` | same (after a fix) |
| A134 | getenv falls back to MURMUR_ names, except test chord and fake mic | test | `old_env_var_names_still_work` | different on purpose: the fallback also covers those two test-only variables |
| A135 | yappr.log rotates at 1,000,000 bytes with 2 backups, INFO, debug stderr | app | a_hold_dictate; `rotates_at_one_megabyte` | different on purpose: lines drop milliseconds and logger name; WARN for WARNING |
| A136 | Housekeeping recovers meetings at start, then purges every 6 h | app | k_recovery; `purge_removes_old_history_and_meetings_only`; `interrupted_call_is_finished_and_its_audio_deleted` | same |
| A137 | Startup: DPI awareness, app ID, icon, services, "Yappr started" log | app | a_hold_dictate; i_bar_tray | same |
| A138 | --selfcheck verifies the app can load and exits 0 | test | `helper_goes_back_when_the_new_version_fails_its_self_check` | different on purpose: checks assets and data folder, not modules; prints only when redirected |
| A139 | Screen text reads documents only, skips chrome and passwords, with limits | test | `only_the_page_is_read_not_tabs_address_bar_or_passwords`; `duplicates_and_limit` | same |
| A140 | Chromium without a document is re-queried after 0.3 s, else empty | test | `a_browser_without_its_page_tree_yet_gives_nothing_not_the_frame` | same |
| A141 | Element text uses TextPattern, then ValuePattern; never passwords or unknown | test | `a_password_box_is_never_read`; `text_pattern_first_then_value` | same |
| A142 | UI Automation objects stay on their thread; unavailability is logged | test | `live_uia_smoke` | different on purpose: one worker thread per client; no comtypes module to generate |
| A143 | Screen reading runs once per dictation only when switched on | test | `reader_runs_in_background_and_survives_errors` | same |
| B001 | Rule pass always first: fillers, repeats, dictionary, tidy; plain "er" kept | test | `fillers_and_stutters_removed`; `text_rules_match_python` | same |
| B002 | Repeated words collapse, except eleven kept doubled | test | `grammatical_repeats_kept`; `text_rules_match_python` | same |
| B003 | tidy(): spacing, punctuation runs, leading marks, capitals after sentence ends | test | `short_text_skips_llm`; `text_rules_match_python` | same |
| B004 | Dictionary aliases, longest first, whole words, any case; then stored casing | test | `dictionary_aliases_and_casing`; `dictionary_respects_word_boundaries`; `text_rules_match_python` | different on purpose: replacement is literal; Python would read backslashes in a word as escapes |
| B005 | AI skipped when switched off, no client, or no key/URL/model | test | `no_key_means_unavailable`; `cleanup_uses_screen_spelling_with_and_without_ai` | same |
| B006 | AI skipped under 4 rule-cleaned words | test | `short_text_skips_llm` | same |
| B007 | AI skipped for clean, finished dictation of 16 words or fewer without triggers | test | `short_clean_dictation_skips_llm_but_anything_to_fix_does_not`; `text_rules_match_python` | same |
| B008 | Dictation without end punctuation always goes to the AI | test | `short_clean_dictation_skips_llm_but_anything_to_fix_does_not`; `text_rules_match_python` | same |
| B009 | Triggers judged on raw text; word gate and guard on cleaned text | test | `short_clean_dictation_skips_llm_but_anything_to_fix_does_not` | same |
| B010 | Filler-only dictation gives "Didn't catch that", pastes nothing | app | m_app: “silence says Didn't catch that and leaves no history” | same |
| B011 | AI request: prompt parts, transcript tags, kind, timeout, max(256, words x 2.5) tokens | app | a_hold_dictate; `llm_used_and_dictionary_reapplied` | same |
| B012 | Fixed system prompt with 6 rules and 9 examples | test | `system_prompt_is_verbatim` | same |
| B013 | On-screen hint text, only when a screen term was used | test | `system_prompt_is_verbatim`; `unrelated_screen_changes_nothing_not_even_the_ai_prompt`; `only_the_spellings_used_go_to_the_ai` | same |
| B014 | Any AI failure logs a warning and pastes rules text; no cleanup retry | test | `llm_failure_falls_back_to_rules`; `refusal_raises_so_dictation_falls_back_to_rules` | same |
| B015 | Strip fences, dictation/transcript tags and one outer quote pair | test | `system_prompt_is_verbatim`; `text_rules_match_python` | same |
| B016 | Guard rejects when source or output has no words | test | `text_rules_match_python` | same |
| B017 | Guard novelty limits: 8 content words over 35%, 4 over 50% | test | `outputs_that_act_on_the_dictation_are_rejected`; `text_rules_match_python` | same |
| B018 | Guard length bounds and 0.45/0.3/0.15 floors; short sources +6 words | test | `length_guard`; `real_cleanups_pass_the_guard`; `text_rules_match_python` | same |
| B019 | Guard rejects assistant openers unless the speaker said them | test | `llm_answering_instead_of_cleaning_is_rejected`; `real_cleanups_pass_the_guard`; `text_rules_match_python` | same |
| B020 | Guard rejects lists unless two different ordinals were spoken | test | `checklist_from_llm_falls_back_to_the_spoken_words`; `outputs_that_act_on_the_dictation_are_rejected`; `text_rules_match_python` | same |
| B021 | Guard rejects headings, bold, fences, checkboxes not in the source | test | `outputs_that_act_on_the_dictation_are_rejected`; `real_cleanups_pass_the_guard`; `text_rules_match_python` | same |
| B022 | Guard rejects dropped spoken requests unless corrected in that or a later sentence | test | `outputs_that_act_on_the_dictation_are_rejected`; `real_cleanups_pass_the_guard`; `text_rules_match_python` | same |
| B023 | Dictionary then screen spellings re-applied after the AI | app | a_hold_dictate; `llm_used_and_dictionary_reapplied`; `cleanup_uses_screen_spelling_with_and_without_ai` | same |
| B024 | Dictionary words in a separate part after the fixed prompt | test | `llm_used_and_dictionary_reapplied` | same |
| B025 | Providers, addresses and transport; unknown provider uses the OpenAI-compatible client | app | a_hold_dictate; `factory_picks_provider` | same (after a fix) |
| B026 | OpenAI-compatible request body and headers | app | a_hold_dictate; `openai_compatible_joins_prompt_parts` | same |
| B027 | OpenAI-compatible reply parsing, usage numbers, error texts cut to 300/200 | app | a_hold_dictate; `openai_compatible_joins_prompt_parts`; `connection_errors_are_plain` | same |
| B028 | Claude body: thinking off and low effort for dictation/test, no temperature | test | `dictation_request_is_fast_and_text_only`; `meeting_summary_keeps_thinking_and_logs_cost` | same |
| B029 | Claude 1-hour prompt cache on the first part only | test | `fixed_prompt_is_cached_and_cache_cost_logged` | same |
| B030 | Claude retried once on 429/5xx/connection; OpenAI-compatible never | test | `claude_errors_are_worded_like_python_and_retried_once` | same |
| B031 | Claude error wording for key, rate limit, status, connection, refusal | test | `claude_errors_are_worded_like_python_and_retried_once`; `refusal_raises_so_dictation_falls_back_to_rules` | same |
| B032 | Claude text blocks joined, thinking ignored, stripped | test | `dictation_request_is_fast_and_text_only` | same |
| B033 | No key raises "no API key configured" before any network | test | `no_key_means_unavailable` | same |
| B034 | Default model and prices per provider | test | `new_install_defaults_to_claude_haiku` | same |
| B035 | Switching service swaps model and prices only from the old defaults | app | o_states: “switching AI takes that service's model and prices when they were the defaults” | same |
| B036 | Timeouts: dictation 4 s, test 15 s, summary 120 s | not applicable or deliberate difference | - | different on purpose: limits the whole call, not each socket read; never waits longer |
| B037 | Summaries use the summary model, 120 s, thinking kept, 16000 tokens | app | g_meeting; `meeting_summary_keeps_thinking_and_logs_cost` | same |
| B038 | Test connection: address check, box or saved key, sample sentence, "Connected" text | app | l_actions: “Test connection” | same |
| B039 | Test-connection failures shown as plain sentences | test | `connection_errors_are_plain` | same (after a fix) |
| B040 | Base URL https only, http just for this PC | app | f_window; `base_url_must_be_https_unless_local`; `plain_http_base_url_never_sends_the_key` | same |
| B041 | Redirects never followed with the key | test | `redirects_are_not_followed_with_the_key` | different on purpose: Claude redirects refused as well; Python's SDK would follow them |
| B042 | usage.jsonl line per successful AI call, cache fields only when non-zero | test | `fixed_prompt_is_cached_and_cache_cost_logged`; `meeting_summary_keeps_thinking_and_logs_cost` | same |
| B043 | Cost formula with 0.1x cache read and 2x cache write | test | `fixed_prompt_is_cached_and_cache_cost_logged` | same |
| B044 | "What it's cost": 30-day totals and projected month | app | f_window; `usage_summary_counts_recent_days_only` | same |
| B045 | Keys in Credential Manager under Yappr, per provider | test | `keys_are_stored_per_provider`; `python_keyring_interop`; `roundtrip_and_collision_rule` | same |
| B046 | Empty key deletes; window strips spaces; unknown service refused; client rebuilt | test | `keys_are_stored_per_provider` | same |
| B047 | Env key per provider, MURMUR fallback, beats stored key | app | a_hold_dictate; `env_key_override_only_applies_to_its_own_provider`; `old_env_var_names_still_work` | same |
| B048 | Credential store failure means no key, rules cleanup used | test | `a_key_store_that_fails_means_no_key` | same |
| B049 | Only text, dictionary and at most 12 matched screen terms go out | test | `only_the_spellings_used_go_to_the_ai` | same |
| B050 | Settings window browser flags and reputation checks off | read only | r_edges: “the window's browser runs with its background traffic off” | same |
| B051 | Random named pipe with random key; private methods refused | app | f_window; `round_trip_and_key_check` | different on purpose: window sends the key itself, not an HMAC challenge; same protection |
| B052 | Google read-only scopes, token in Credential Manager, attendee names only to AI | test | `connect_saves_refresh_token_and_uses_pkce`; `summary_lists_attendees_and_call_and_only_names_go_to_ai` | same |
| B053 | Repo secret scan in pre-commit and CI | CI | .github/workflows/secret-scan.yml | same |
| B054 | Learning watches only after a successful paste, if on and not blank | test | `watcher_off_switch` | same |
| B055 | A new dictation stops watching the last paste first | test | `a_new_dictation_stops_watching_the_last_paste` | same |
| B056 | Wait 0.35 s, read box by UI Automation, never passwords; log if unseen | app | d_back_to_back; `paste_not_in_box_teaches_nothing`; `a_password_box_is_never_read`; `text_pattern_first_then_value` | same |
| B057 | Poll 0.6 s for 20 s, then 1.5 s, to 120 s; settle 3 s | test | `watcher_learns_after_typing_settles_and_undo_works`; `half_typed_word_left_to_sit_is_replaced_by_the_finished_one` | same |
| B058 | Leaving the box stops watching; settled text still judged | test | `leaving_the_box_stops_watching_it` | same |
| B059 | Paste located by token match covering at least 60% | test | `paste_not_in_box_teaches_nothing`; `matches_python_on_random_cases` | same |
| B060 | Only 1-2 small pure replacements inside the paste count | test | `other_edits_teach_nothing`; `fixing_my_own_typo_outside_the_paste_teaches_nothing`; `text_rules_match_python` | same |
| B061 | New spelling must look like a name | test | `respellings_are_learned`; `other_edits_teach_nothing`; `text_rules_match_python` | same |
| B062 | Case-only changes need inner or double capitals, not everyday words | test | `respellings_are_learned`; `other_edits_teach_nothing`; `text_rules_match_python` | same |
| B063 | Apostrophes, everyday swaps and inflections teach nothing | test | `other_edits_teach_nothing`; `text_rules_match_python` | same |
| B064 | Similarity thresholds 0.65, 0.6, or 0.5 with same first letter | test | `respellings_are_learned`; `other_edits_teach_nothing`; `text_rules_match_python` | same |
| B065 | Sentence-start rule for the first token and after . ! ? | test | `respellings_are_learned`; `text_rules_match_python` | same |
| B066 | Learning adds an entry; everyday words and common names never become aliases | test | `learned_spelling_is_used_next_time`; `a_name_that_is_an_everyday_word_never_rewrites_that_word` | same |
| B067 | New spelling removed from the old spelling's aliases; Undo restores | test | `undo_puts_back_what_it_took_from_a_hand_added_entry`; `old_spelling_entry_cannot_undo_the_new_one` | same |
| B068 | "Added X to dictionary" 6 s with Undo; notification if bar hidden | app | n_context: “Undo takes the word back” | same |
| B069 | Undo removes only what learning added, at most once | test | `undo_removes_the_entry_completely`; `undo_then_hand_added_entry_is_never_removed_by_a_later_edit` | same |
| B070 | Re-fixing a just-learned word replaces the earlier learn | test | `half_typed_word_left_to_sit_is_replaced_by_the_finished_one`; `a_slip_then_a_fix_never_learns_from_its_own_result` | same |
| B071 | Half-typed words re-judged later; other edits re-base the watch | test | `a_grammar_fix_first_doesnt_stop_a_name_fix_after_it`; `a_learned_spelling_survives_the_sentence_being_deleted` | same |
| B072 | Two fixes in one edit judged separately | test | `two_fixes_at_once_learn_only_the_name` | same |
| B073 | Learning stores only the entry; box text never logged | app | n_context: “what's in the box stays out of the log” | same |
| B074 | Screen spellings off by default; window read before the mic opens | app | m_app: “the screen isn't read by default” | same |
| B075 | Window reading: documents only, no tabs or passwords, 1.5 s, 300,000 characters | test | `only_the_page_is_read_not_tabs_address_bar_or_passwords`; `a_browser_without_its_page_tree_yet_gives_nothing_not_the_frame`; `duplicates_and_limit` | same |
| B076 | Keeps 50 emails and 400 capitalised uncommon words, in memory | test | `terms_are_names_emails_and_brands_not_everyday_words`; `text_rules_match_python` | same |
| B077 | Waits at most 0.25 s for the screen, then goes without | test | `reader_runs_in_background_and_survives_errors`; `a_slow_screen_is_given_up_on_in_time` | same |
| B078 | Capitalised name replaced by the single screen term sounding alike | test | `uses_screen_spelling`; `never_forces_a_wrong_match`; `text_rules_match_python` | same |
| B079 | spelling_key rules | test | `spelling_keys`; `text_rules_match_python` | same |
| B080 | Written emails fixed to the one matching on-screen address | test | `uses_screen_spelling`; `never_forces_a_wrong_match`; `text_rules_match_python` | same |
| B081 | Spoken emails become the on-screen address | test | `uses_screen_spelling`; `never_forces_a_wrong_match`; `text_rules_match_python` | same |
| B082 | Emails, web addresses and lowercase words never respelled | test | `never_forces_a_wrong_match`; `text_rules_match_python` | same |
| B083 | Works with and without AI; only used terms, at most 12, sent | test | `cleanup_uses_screen_spelling_with_and_without_ai`; `unrelated_screen_changes_nothing_not_even_the_ai_prompt`; `only_the_spellings_used_go_to_the_ai` | same |
| B084 | Settings > Spelling texts | app | o_states: “spelling switches are saved” | same |
| B085 | Settings defaults: AI and spelling | test | `new_install_defaults_to_claude_haiku`; `defaults_match_python` | same |
| B086 | Settings defaults: speech engine and microphone | test | `defaults_match_python` | same |
| B087 | Settings defaults: meetings, calendar, voice, bar, update | test | `defaults_match_python`; `fresh_install_without_murmur` | same |
| B088 | settings.json holds every field, indented, replaced atomically | app | f_window; evidence/d7/upgrade-from-python.txt; `loads_python_file_and_ignores_unknown_and_bad_types` | different on purpose: accents written literally instead of \u escapes; both versions read either |
| B089 | Missing or corrupt settings give defaults; unknown keys ignored | app | evidence/d7/upgrade-from-python.txt; `loads_python_file_and_ignores_unknown_and_bad_types` | different on purpose: a wrong-typed value falls back to its default instead of crashing later |
| B090 | Settings from before Claude support keep OpenAI | test | `settings_saved_before_claude_support_keep_openai` | same |
| B091 | Window may only change the listed keys; others dropped | test | `settings_coerce_like_python` | same |
| B092 | Validation order; one bad value saves nothing | app | f_window; `settings_reject_bad_values_and_change_nothing` | same |
| B093 | Coercion of booleans, numbers, strings, with three error texts | app | f_window; `settings_coerce_like_python`; `settings_reject_bad_values_and_change_nothing` | same |
| B094 | Retention under 1 day refused; confirm before shortening | test | `settings_reject_bad_values_and_change_nothing` | same |
| B095 | Read speed clamped 0.8-2.0; unknown voice becomes af_heart | test | `settings_coerce_like_python` | same |
| B096 | Empty or bad number boxes never save, with message | app | f_window | same |
| B097 | After saving: file written, speed, bar, AI client, mic, calendar updated | app | f_window; `settings_that_cannot_be_written_are_not_used` | different on purpose: a failed write shows an error text and restores old values |
| B098 | Data folder from env, else local app data | test | `old_env_var_names_still_work` | same |
| B099 | Data folder file names and log rotation | app | evidence/d7/upgrade-from-python.txt; `rotates_at_one_megabyte` | different on purpose: same names, plus espeak-ng and tts_voices.npz |
| B100 | dictionary.json shape, accents literal, atomic, trimmed on load | app | evidence/d7/upgrade-from-python.txt; `dictionary_round_trip_and_cleanup` | different on purpose: one bad entry is skipped; Python emptied the whole list |
| B101 | All dictionary changes share one locked read-change-write | test | `undo_then_hand_added_entry_is_never_removed_by_a_later_edit` | same |
| B102 | My words add and remove: trimmed, comma split, case-insensitive | app | f_window | same |
| B103 | history.jsonl line after each paste attempt, even failed | app | a_hold_dictate; `history_roundtrip` | same |
| B104 | Empty dictation writes no history; learning starts after a good paste | app | m_app: “silence says Didn't catch that and leaves no history” | same |
| B105 | read_history: last N, newest first, bad lines skipped | test | `history_roundtrip` | same |
| B106 | Welcome skipped if .onboarded or history exists; finishing writes marker | app | h_first_run | same |
| B107 | Purge at startup after recovery, then every 6 hours | app | m_app: “startup deletes dictations past their keep time” | same |
| B108 | Purge history older than retention, minimum 1 day, bad lines kept | test | `purge_removes_old_history_and_meetings_only`; `zero_retention_is_clamped_and_unfinished_calls_survive` | same |
| B109 | Purge only marked meeting folders, by marker time | test | `purge_removes_old_history_and_meetings_only`; `murmur_meeting_folders_still_recognised` | same |
| B110 | Unfinished meetings get 30 extra days | test | `zero_retention_is_clamped_and_unfinished_calls_survive` | same |
| B111 | Usage and log files never purged by retention | app | m_app: “usage history is kept” | same |
| B112 | Meeting folder naming, clash numbers, marker time | app | g_meeting; `meeting_dir_names_are_safe_and_unique`; `safe_name_rules`; `text_rules_match_python` | same |
| B113 | Migration before store and single-instance check; once; off with data-folder env | test | `runs_once_and_never_overwrites_yappr_data` | same |
| B114 | Murmur files copied, never moved, only if no Yappr settings | test | `copies_settings_history_and_keys_without_touching_murmur`; `runs_once_and_never_overwrites_yappr_data`; `a_murmur_file_that_cannot_be_copied_is_tried_again_next_time` | same (after a fix) |
| B115 | Old Murmur notes folder pinned unless customised | test | `murmur_migration_copies_once_and_pins_meetings`; `custom_meetings_folder_kept` | same |
| B116 | Murmur API keys copied only when Yappr has none | test | `existing_yappr_key_wins`; `copies_settings_history_and_keys_without_touching_murmur` | different on purpose: log shows the error text per key instead of its class |
| B117 | Migration marker always written; actions and failures logged | test | `fresh_install_without_murmur`; `a_murmur_file_that_cannot_be_copied_is_tried_again_next_time` | same (after a fix) |
| B118 | Start-with-Windows entry moved from Murmur to Yappr | test | `migrate_moves_the_murmur_run_value`; `migrate_replaces_the_murmur_startup_folder_shortcut`; `migrate_leaves_an_unrelated_shortcut_and_startup_off` | different on purpose: entry starts yappr.exe instead of pythonw -m yappr |
| B119 | MURMUR_ names used when YAPPR_ is empty or unset | test | `old_env_var_names_still_work` | same |
| B120 | Test data folder gives its own mutex and no migration | app | j_single_instance; `instance_names`; `single_instance_interoperates_with_python` | same |
| B121 | API key env overrides | app | a_hold_dictate; `env_key_override_only_applies_to_its_own_provider` | same |
| B122 | YAPPR_DEBUG also logs to stderr | not applicable or deliberate difference | - | different on purpose: windowed exe has no console; shown only when stderr is redirected |
| B123 | YAPPR_TEST_OPEN_WINDOW opens that page after 600 ms | app | f_window | same |
| B124 | YAPPR_FAKE_MEETING and its speed replace call devices | app | g_meeting; `file_capture_plays_both_tracks` | same |
| B125 | YAPPR_FAKE_MIC feeds a WAV | app | a_hold_dictate; `fake_mic_plays_the_file_in_real_time_then_silence` | different on purpose: also accepts the MURMUR_ name; test-only switch |
| B126 | YAPPR_TEST_CHORD changes the dictation keys | app | a_hold_dictate; `test_chord_ctrl_alt_and_product_chord_ignored`; `bad_chord_rejected` | different on purpose: also accepts the MURMUR_ name; test-only switch |
| B127 | Google client ID from env, then file, then bundled | test | `client_file_from_google_cloud`; `no_client_id_says_so` | same |
| B128 | Update source and timing overrides, "not GitHub" log line | app | evidence/d7/upgrade-from-python.txt; `the_first_automatic_check_runs_soon_after_boot` | different on purpose: git source variable superseded by YAPPR_UPDATE_EDGE_URL; timings unchanged |
| B129 | Update nonce removed after reading; helper waits 120 s for health | app | evidence/d7/upgrade-from-python.txt; `started_by_a_helper_leaves_a_marker_the_python_bridge_can_still_see`; `helper_installs_and_starts_the_new_version` | same |
| B130 | Window pipe, key, test-folder and browser-argument variables | app | f_window | different on purpose: browser arguments passed to WebView2 directly, not by environment variable |
| B131 | BLAS thread limits set on import | not applicable or deliberate difference | - | different on purpose: Python/NumPy-only memory setting; the Rust app has no BLAS |
| B132 | LOCALAPPDATA and APPDATA used for base folders | CI | .github/workflows/clean-install.yml | same |
| B133 | Key never logged or sent to the page; has_key only | app | o_states: “a key is saved, never shown to the page, the log or a file” | same |
| B134 | Screen and box text kept in memory only | app | n_context: “nothing read from the screen is saved” | same |
| B135 | AI helper row text | app | f_window | same |
| C001 | Ctrl+Alt+X reads; press, repeat and release swallowed, no mask key | app | e_read_aloud; `ctrl_alt_x_reads_and_key_is_swallowed` | same |
| C002 | Ctrl+Alt+P pauses once; ] and [ repeat; all three add a mask tap | app | e_read_aloud; `pause_and_speed_keys` | same |
| C003 | Read keys need exactly Ctrl+Alt; AltGr characters pass through | test | `read_keys_need_exactly_ctrl_alt`; `altgr_characters_are_not_swallowed`; `right_ctrl_right_alt_still_reads` | same |
| C004 | Ctrl+Alt+X while reading stops it and taps the mask key | app | e_read_aloud; `stop_silences_and_stops_producing` | same |
| C005 | Second Ctrl+Alt+X during the copy is ignored, mask tap only | read only | r_edges: “a second press while copying is ignored” | same |
| C006 | Copy by Ctrl+Insert, then Ctrl+C outside terminals; clipboard restored | app | e_read_aloud | same |
| C007 | Copy arriving up to 2 s late still gets the clipboard restored | read only | r_edges: “a copy that arrives late is undone” | same |
| C008 | Copy releases held Alt first and presses it back only if still held | app | e_read_aloud; `copy_releases_alt_for_the_app_then_presses_it_back`; `copy_does_not_press_back_a_key_the_user_let_go`; `copy_without_ctrl_held_presses_and_releases_ctrl` | same |
| C009 | Refused while dictating or in notes, with a 2 s toast | app | o_states: “reading is refused while dictating” | same |
| C010 | Read dropped silently if recording starts during the copy | read only | r_edges: “dictation started during the copy wins: nothing is read” | same |
| C011 | Nothing readable selected: toast "Highlight some text first" | app | m_app: “nothing highlighted says so” | same |
| C012 | Model not loaded: toast "Loading voice…", then reads anyway | app | o_states: “reading before the voice is loaded says so, then reads” | same |
| C013 | Unexpected failure shows "Couldn't read that" and taps the mask key | read only | the read runs inside catch_unwind; no input makes it fail unexpectedly | fixed by reading only: no test makes the read fail unexpectedly |
| C014 | While closing for an update, Ctrl+Alt+X only taps the mask key | app | p_update: “reading asked for while it closes for the update does nothing” | same |
| C015 | Starting dictation stops the reading | app | e_read_aloud | same |
| C016 | Pause toggles only while reading, toast "Paused"/"Reading" 1.2 s | app | e_read_aloud; `pause_outputs_silence_and_resumes_where_it_was` | same |
| C017 | Pause plays silence; resume continues at the exact sample | app | e_read_aloud; `pause_outputs_silence_and_resumes_where_it_was` | same |
| C018 | Speed keys step 0.1, save to settings, toast "Speed 1.4×" | app | e_read_aloud; `speed_is_clamped` | same |
| C019 | Speed clamped 0.8–2.0 and rounded to 2 decimals everywhere | test | `speed_is_clamped`; `settings_coerce_like_python` | same |
| C020 | Speed change: current chunk finishes, queued audio is redone at new speed | app | e_read_aloud; `speed_change_redoes_queued_chunks_at_new_speed` | same |
| C021 | Defaults: voice af_heart, speed 1.3 | test | `defaults_match_python` | same |
| C022 | Eight voices with the same labels and order | test | `all_eight_voices_are_listed`; `every_voice_speaks_and_unknown_voice_falls_back` | same |
| C023 | Unknown voice falls back to af_heart | test | `settings_coerce_like_python`; `every_voice_speaks_and_unknown_voice_falls_back` | same |
| C024 | "Hear sample" saves voice and speed, then speaks the same sentence | app | l_actions: “Hear sample plays, and keeps the voice and speed” | same |
| C025 | Speed slider starts at 0.7; saved value is at least 0.8 | test | `speed_is_clamped` | same |
| C026 | Quantized Kokoro model, local cache first, downloaded if missing | app | e_read_aloud; `paths_follow_the_hub_cache_layout`; `download_rejects_a_wrong_checksum` | different on purpose: same model, now pinned and checksummed; 2 threads instead of 6 (check speed) |
| C027 | Voice styles packed into tts_voices.npz on first load | test | `every_voice_speaks_and_unknown_voice_falls_back` | different on purpose: internal cache file; Rust reads the same style files directly |
| C028 | Voice preloads 3 s after start, warms with "Ready.", stays loaded | read only | r_edges: “the voice loads by itself about 3 s after the start” | same |
| C029 | Silent "Hi." after 600 s unused, checked each 60 s when idle | test | `keepalive_runs_only_when_idle_and_not_busy` | same |
| C030 | 24 kHz sound to current default speakers, with a fallback output | app | e_read_aloud; `falls_back_to_second_output_when_first_fails` | different on purpose: fallback is the device's own format, not MME; sound still plays |
| C031 | Sound streams live on one COM thread; 10 s open limit | test | `audio_device_failure_does_not_leave_reader_stuck` | different on purpose: one thread per stream, close waits without a 5 s cap; internal |
| C032 | No sound output: reading stops with a "check your speakers" toast | test | `audio_device_failure_does_not_leave_reader_stuck` | same |
| C033 | Voice cannot load: toast; one failed chunk is skipped silently | test | `voice_load_failure_reports_error_and_stops` | same |
| C034 | Chunks in order, at most 20 s ahead, ends after the last | app | e_read_aloud; `reads_every_chunk_in_order_then_finishes`; `synthesis_stays_ahead_but_bounded`; `finished_stream_ends_the_read_and_calls_on_done` | same |
| C035 | Silence after each chunk is pause divided by max(speed, 0.5) | test | `silence_after_a_chunk_follows_the_speed` | same |
| C036 | Stop or new read cancels synthesis in flight; next starts fast | app | e_read_aloud; `stop_cancels_inflight_synthesis_so_next_read_starts_fast`; `cancel_just_before_synthesis_starts_still_cancels`; `cancel_stops_a_running_synthesis_quickly` | same |
| C037 | New read replaces the old; text without chunks leaves it playing | test | `a_new_read_replaces_the_old_one_and_empty_text_leaves_it_playing` | same |
| C038 | Tray shows "Stop reading aloud" only while reading | app | o_states: “the tray offers Stop reading aloud only while reading” | same |
| C039 | Reading blocks an update; quitting stops the reader | test | `an_update_never_begins_while_yappr_is_in_use` | same |
| C040 | One statistics log line per read, including device underflows | app | e_read_aloud | same (after a fix) |
| C041 | Only the first 100,000 characters are used | test | `huge_selections_clean_quickly` | same |
| C042 | Lines over 2,000 chars wrapped at sentence, space, or hard | test | `huge_selections_clean_quickly`; `matches_python_on_corpus` | same |
| C043 | CRLF and CR become LF, tabs become spaces | test | `matches_python_on_corpus` | same |
| C044 | Angle-bracket links are read as the site name | test | `urls_become_site_names`; `matches_python_on_corpus` | same |
| C045 | Quoted or backticked URLs and paths read as site or file name | test | `quoted_paths_with_spaces`; `matches_python_on_corpus` | same |
| C046 | URLs read as the bare host only | test | `urls_become_site_names`; `matches_python_on_corpus` | same |
| C047 | Sentence punctuation swallowed by a URL or path is put back | test | `urls_become_site_names`; `windows_paths_become_file_names`; `matches_python_on_corpus` | same |
| C048 | Windows drive and network paths read as their last part | test | `windows_paths_become_file_names`; `matches_python_on_corpus` | same |
| C049 | Bare drive is "C drive"; trailing separator reads last folder | test | `file_name_helper` | same |
| C050 | Relative Windows paths read as the file name | test | `relative_windows_paths_and_dotfiles`; `matches_python_on_corpus` | same |
| C051 | Unix, home and dot paths read as the file name | test | `unix_and_relative_paths`; `matches_python_on_corpus` | same |
| C052 | Relative slash paths shortened only with an extension or trailing slash | test | `unix_and_relative_paths`; `slash_lists_in_prose_are_kept`; `matches_python_on_corpus` | same |
| C053 | Slash word lists such as and/or are kept as written | test | `slash_lists_in_prose_are_kept`; `words_with_slashes_are_left_alone` | same |
| C054 | Fractions and dates with slashes are left alone | test | `words_with_slashes_are_left_alone` | same |
| C055 | Dotfiles and command flags are not treated as paths | test | `relative_windows_paths_and_dotfiles` | same |
| C056 | Paths and URLs are handled before markdown | test | `quoted_paths_with_spaces`; `matches_python_on_corpus` | same |
| C057 | Code blocks become "Code block." unless the selection is only code | test | `code_blocks_skipped_inside_prose_but_read_when_alone`; `matches_python_on_corpus` | same |
| C058 | Markdown images read as their alt text | test | `matches_python_on_corpus` | same |
| C059 | Markdown links read as their text, without :line suffix | test | `markdown_links_to_files_read_link_text`; `real_ai_reply` | same |
| C060 | HTML tags become a space | test | `matches_python_on_corpus` | same |
| C061 | Table separator lines are dropped | test | `matches_python_on_corpus` | same |
| C062 | Horizontal rules are dropped | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C063 | Heading markers are removed | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C064 | Quote markers are removed | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C065 | Bullet markers removed, numbered list markers kept | test | `markdown_symbols_not_read` | same |
| C066 | Task boxes at line start are removed | test | `matches_python_on_corpus` | same |
| C067 | Table rows read as cells joined by commas | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C068 | Bold markers are removed | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C069 | Italic markers removed only when not inside a word | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C070 | Inline code backticks removed, content kept | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C071 | Blank lines dropped; unpunctuated lines get a full stop | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C072 | Emoji are removed | test | `arrows_emoji_and_snake_case`; `matches_python_on_corpus` | same |
| C073 | Arrows read as "to" or "from" | test | `arrows_emoji_and_snake_case`; `matches_python_on_corpus` | same |
| C074 | Standalone ampersand read as "and" | test | `matches_python_on_corpus` | same |
| C075 | C# and F# read as "C sharp" and "F sharp" | test | `programming_symbols_read_sensibly`; `matches_python_on_corpus` | same |
| C076 | Star or × between digits read as "times" | test | `programming_symbols_read_sensibly`; `matches_python_on_corpus` | same |
| C077 | Tilde before a number and ≈ read as "about" | test | `arrows_emoji_and_snake_case`; `matches_python_on_corpus` | same |
| C078 | ≥ and ≤ read as "at least" and "at most" | test | `matches_python_on_corpus` | same |
| C079 | Word<digit and word>digit read as "below" and "above" | test | `comparisons_and_spaced_slashes`; `matches_python_on_corpus` | same |
| C080 | Spaced slash read as "per" before numbers, otherwise "or" | test | `comparisons_and_spaced_slashes`; `matches_python_on_corpus` | same |
| C081 | Leftover symbols become one space, never spoken | test | `programming_symbols_read_sensibly`; `matches_python_on_corpus` | same |
| C082 | Underscores in snake_case become spaces | test | `arrows_emoji_and_snake_case`; `matches_python_on_corpus` | same |
| C083 | Empty parentheses are removed | test | `matches_python_on_corpus` | same |
| C084 | Spaces, repeated dots and newlines tidied; result trimmed | test | `markdown_symbols_not_read`; `matches_python_on_corpus` | same |
| C085 | Numbers, money, versions and abbreviations are not rewritten by cleanup | test | `matches_python_on_corpus`; `misaki_matches_python_on_natural_sentences`; `misaki_keeps_leading_zeros` | different on purpose: text unchanged as before; the better pronunciation engine speaks it |
| C086 | Sentences split after . ! ? before a capital or digit | test | `chunks_short_first_then_sentences`; `matches_python_on_corpus` | same |
| C087 | No split after abbreviations such as e.g. or Dr. | test | `matches_python_on_corpus` | same |
| C088 | Pauses 0.22 s in a line, 0.32 s line end, 0.06 s mid-sentence | test | `matches_python_on_corpus` | same |
| C089 | Pieces without a letter or digit are skipped | test | `chunks_skip_symbol_only_pieces` | same |
| C090 | First chunk short (30 spoken chars), topped up to at least 20 | app | e_read_aloud; `natural_opener_keeps_a_short_first_sentence_whole`; `natural_opener_cuts_a_long_sentence_at_its_clause`; `short_opening_sentence_is_joined_with_the_next_words` | different on purpose: opener may reach 48 chars to end at a natural break |
| C091 | Later chunks grow from 60 to 150 spoken chars | test | `chunks_grow_gradually_so_playback_never_waits`; `matches_python_on_corpus` | same |
| C092 | Each digit counts as four characters when sizing chunks | test | `digit_heavy_text_grows_slowly`; `matches_python_on_corpus` | same |
| C093 | Long sentences cut at punctuation, then space; no text lost | test | `chunks_cover_long_text_without_loss`; `matches_python_on_corpus` | same |
| C094 | Notes buttons start or stop; double-click makes one session | app | g_meeting | same |
| C095 | Calendar prompt only starts notes, never stops a running meeting | app | n_context: “Take notes starts notes named after the event” | same |
| C096 | Untitled notes during a calendar event take its details, else "Meeting" | app | g_meeting; `current_event_for_take_notes_now` | same |
| C097 | Bar shows "Taking notes H:MM:SS", wave and Stop; prompts close | read only | r_edges: “the bar's timer and wave move while notes are taken” | same |
| C098 | Failed start removes the folder and shows a microphone toast | app | o_states: “notes that can't start say so” | same |
| C099 | Stop pads tracks, idles the bar, says "Finishing your notes…" | app | g_meeting; `track_splits_into_chunks_and_pads` | same |
| C100 | Toasts for writing notes, notes ready, and couldn't finish | read only | r_edges: “Stop notes says it's writing them, then that they're ready” | same |
| C101 | Records mic and speaker sound as two tracks on chosen devices | test | `saved_mme_names_match_wasapi_endpoints` | same |
| C102 | Channels averaged, low-passed and resampled to 16 kHz | test | `resampler_matches_python`; `resampler_48k_to_16k_length_and_tone`; `resampler_44k1` | same |
| C103 | Call audio in numbered 300 s pieces, 16 kHz mono FLAC | app | k_recovery; `wav_round_trip_and_unfinished_header`; `track_splits_into_chunks_and_pads` | different on purpose: WAV instead of FLAC: crash-safe, larger while temporary; both recovered |
| C104 | Every 0.5 s both tracks padded; finished pieces queued | app | g_meeting; `track_splits_into_chunks_and_pads` | same |
| C105 | Every 3 s follows a changed speaker or mic and notes it | test | `default_devices_signature_is_stable` | same |
| C106 | Failed reopen adds one note, a toast, and 30 s retry wait | test | `a_device_that_cannot_be_reopened_is_noted_once_and_said_each_time` | same |
| C107 | Test recordings via YAPPR_FAKE_MEETING turn device following off | app | g_meeting; `file_capture_plays_both_tracks` | same |
| C108 | Background transcription; silence skipped; boundary speech carried to next piece | app | g_meeting; `segments_match_python_meeting`; `speech_held_over_a_boundary_survives_a_piece_that_fails` | same (after a fix) |
| C109 | Mic speech echoing the speakers is dropped | app | g_meeting; `echo_of_speakers_dropped_from_mic` | same |
| C110 | Same speaker joined into paragraphs; speaker change starts a new one | app | g_meeting; `same_speaker_segments_joined`; `speaker_change_breaks_paragraph` | same |
| C111 | transcript.md header, [h:mm:ss] rows, My words on speech only | app | g_meeting | same |
| C112 | state.json fields; progress saved before audio is deleted | app | g_meeting; k_recovery; `piece_transcribed_before_crash_is_not_duplicated` | same |
| C113 | Piece audio deleted once transcribed; empty audio folder removed | app | g_meeting | same |
| C114 | A failed piece is kept for retry, with a note | test | `failed_piece_is_retried_not_deleted_after_a_crash` | same |
| C115 | Speech model stays loaded through notes and recovery | test | `load_pin_idle_unload_reload` | same |
| C116 | Summary prompt, 120 s limit and summary model are unchanged | app | g_meeting; `summary_prompt_is_verbatim`; `meeting_summary_keeps_thinking_and_logs_cost` | same |
| C117 | My words and attendee names, never emails, sent as spellings | test | `summary_lists_attendees_and_call_and_only_names_go_to_ai` | same |
| C118 | summary.md layout ending with a transcript link | app | g_meeting; `notes_without_calendar_unchanged` | same |
| C119 | No speech or no AI key gives the same explanatory text | test | `summary_without_speech_or_key` | same |
| C120 | Failed summary recorded, error toast shown, transcript kept | app | o_states: “and keeps the transcript” | same |
| C121 | "Write the summary again" rewrites a meeting's summary | app | f_window | same |
| C122 | Notes list shows title, date, steps, minutes, ready state | app | f_window | same |
| C123 | summary.md parsed into title, people, links, sections and tasks | app | f_window; `parse_summary_reads_sections_and_tasks`; `summary_lists_attendees_and_call_and_only_names_go_to_ai` | same |
| C124 | Meeting ids must be folders directly inside the notes folder | read only | r_edges: “a meeting id can't reach outside the notes folder” | same |
| C125 | Only Google Calendar and Meet https links are opened | test | `links_are_limited_to_google_calendar_and_meet` | same |
| C126 | Dated, safe, unique meeting folder names with a marker file | app | g_meeting; `meeting_dir_names_are_safe_and_unique`; `safe_name_rules` | same |
| C127 | Quitting in a meeting waits up to 600 s for the notes | app | m_app: “quitting finishes the notes first” | same |
| C128 | No update during a meeting or its notes; none start afterwards | test | `an_update_never_begins_while_yappr_is_in_use`; `once_an_update_begins_nothing_new_starts` | same |
| C129 | Unfinished meetings recovered at startup; live one skipped | app | k_recovery; `interrupted_call_is_finished_and_its_audio_deleted`; `active_meeting_is_not_recovered` | same |
| C130 | Recovery skips pieces already done and transcribes the rest | app | k_recovery; `piece_transcribed_before_crash_is_not_duplicated` | same |
| C131 | Recovery adds a note before recovered text | app | k_recovery; `interrupted_call_is_finished_and_its_audio_deleted` | same |
| C132 | Recovery writes the summary; a broken folder doesn't block others | app | k_recovery; `one_broken_folder_does_not_block_the_others` | same |
| C133 | Old items deleted at start and every 6 h; unfinished calls spared | test | `purge_removes_old_history_and_meetings_only`; `zero_retention_is_clamped_and_unfinished_calls_survive` | same |
| C134 | Calendar checked every 300 s, or at once after settings or sign-in | test | `tick_prompts_once_within_the_window_and_fetches_when_due`; `watcher_thread_stops` | same |
| C135 | Google when connected, else calendar link, else nothing | test | `watcher_prefers_google_when_connected`; `no_source_clears_events` | same |
| C136 | Looks 10 min back to 12 h ahead; errors kept, not raised | test | `watcher_error_is_kept_not_raised` | different on purpose: same behaviour; log line just omits the error type |
| C137 | Calendar links: recurring events expanded, all-day, free and cancelled skipped | test | `ics_matches_python_reference`; `rrule_engine_matches_dateutil`; `fetch_ics_reads_files_and_http` | same |
| C138 | Google events request and parameters | test | `google_events_query` | same |
| C139 | Skips all-day, free, declined, cancelled and non-meeting events and rooms | test | `google_events_skip_what_isnt_a_meeting` | same |
| C140 | Call link from hangoutLink, else video entry point; same event fields | test | `meet_link_from_conference_data`; `google_events_sorted_and_offsets_converted` | same |
| C141 | One prompt per event, from lead time to 5 min after start | test | `tick_prompts_once_within_the_window_and_fetches_when_due` | same |
| C142 | Meeting prompt card: text, buttons, position, 300 s, not during notes | test | `creating_windows_from_a_posted_job_does_not_reenter_the_state` | same |
| C143 | Idle bar counts down to a meeting within 15 min | test | `countdown_text`; `next_event_skips_meetings_started_over_5_minutes_ago` | same |
| C144 | state.json keeps only other attendees and the two links | test | `summary_lists_attendees_and_call_and_only_names_go_to_ai`; `summary_from_a_parsed_google_event` | same |
| C145 | summary.md lists With, Call and Calendar lines | test | `summary_lists_attendees_and_call_and_only_names_go_to_ai` | same |
| C146 | Google client from environment, data folder, then bundled file | test | `client_file_from_google_cloud`; `no_client_id_says_so` | same |
| C147 | Google row shown only when a client is configured | read only | r_edges: “without a Google sign-in set up, only the calendar link is offered” | same |
| C148 | Connecting without a client shows the README message | test | `no_client_id_says_so` | same |
| C149 | Browser sign-in with read-only scope, PKCE, random state and port | test | `connect_saves_refresh_token_and_uses_pkce`; `pkce_and_id_token` | same |
| C150 | Sign-in listener pages and 404s; wrong state keeps waiting | test | `wrong_state_is_ignored`; `catcher_404s_other_paths_and_keeps_waiting` | same |
| C151 | Each sign-in failure has its same message; 300 s limit | test | `cancelled_on_google`; `connect_times_out_and_cancels` | same |
| C152 | Calendar box unticked: token revoked and message shown | test | `calendar_box_unticked_is_not_kept` | same |
| C153 | Refresh token only in Credential Manager; access token in memory | test | `connect_saves_refresh_token_and_uses_pkce`; `python_keyring_interop` | same |
| C154 | Connected means a stored token; shows email and Disconnect | read only | r_edges: “signing in: waiting with Cancel” | same |
| C155 | Pending sign-in text, Cancel link, 1 s polling, success toast | read only | r_edges: “signing in: waiting with Cancel” | same |
| C156 | Expired sign-in asks to reconnect; other errors say check internet | test | `refresh_and_revoked`; `offline_is_a_plain_message` | same |
| C157 | Calendar requests retry once on 401; plain messages otherwise | test | `get_json_refreshes_once_on_401`; `get_json_403_and_other_errors_and_redirects` | same |
| C158 | Redirects refused; only Google's own hosts contacted | test | `get_json_403_and_other_errors_and_redirects` | same |
| C159 | Disconnect asks, revokes, forgets locally and refreshes the calendar | test | `disconnect_revokes_and_forgets` | same |
| C160 | "Ask me" minutes setting; calendar link field is hidden text | app | n_context: “the prompt comes at the chosen time” | same |
| C161 | Today shows next meeting and counts only today's | app | f_window | same |
| C162 | Meeting transcription and recovery run at low priority | test | `background_priority_nests` | same |
| D001 | Window runs as separate process, only while open, with pipe and key in environment | app | f_window | different on purpose: child is yappr.exe --window, not pythonw; same lifetime |
| D002 | Closing the window ends its process; app keeps running; quit/update ends it | app | l_actions: “closing the window ends its processes, Yappr stays” | same |
| D003 | Single window: plain Open Yappr only focuses; a page request is stored and focused | app | n_context: “still one window” | same |
| D004 | Open page polls take_page every 800 ms; returned once then cleared | app | n_context: “the tray's Settings and Meeting notes move an open window; Open Yappr doesn't” | same |
| D005 | Stale page request dropped on new window; empty page means today | read only | opening a window clears the stored page first; that an empty request shows Today is seen in l_actions | same |
| D006 | Title Yappr, 1040x700, min 760x540, cream background, private mode | app | f_window | same |
| D007 | Welcome window on top, drops always-on-top after 1.5 s | app | h_first_run | same |
| D008 | Yappr icon in title bar and taskbar, app id Yappr.Dictation | not applicable or deliberate difference | - | different on purpose: icon comes from the 64 px PNG instead of the .ico |
| D009 | Toast when the window can't start, 4 s | read only | r_edges: “a window that can't open says so” | same |
| D010 | Page is one self-contained document with inlined CSS, JS and SVG | app | f_window | same |
| D011 | Start page name must be alphabetic, else today | not applicable or deliberate difference | - | different on purpose: ASCII letters only; all page names are ASCII |
| D012 | WebView2 background traffic flags and reputation checking off | not applicable or deliberate difference | - | different on purpose: adds wry's own msWebOOUI, msPdfOOUI disables |
| D013 | No CSP meta; only charset and color-scheme | app | f_window | same |
| D014 | Random named pipe, 32-byte key, wrong key refused, private methods refused | app | f_window; `round_trip_and_key_check` | different on purpose: key sent directly, not HMAC challenge; local pipe, same refusal |
| D015 | Serialised bridge calls; errors reject the page promise; JSON answers | app | f_window; `round_trip_and_key_check` | same |
| D016 | Page JS errors logged as "window page:" warning, 500 chars | read only | r_edges: “an error in the page goes to the log, cut at 500 characters” | same |
| D017 | Page render failure shows message and Try again | read only | r_edges: “a page that fails says so, and Try again works” | same |
| D018 | Start routing: welcome or not onboarded gives overlay; else requested page | app | f_window; h_first_run | same |
| D019 | First run opens welcome after 600 ms; test env opens other page | app | h_first_run | same |
| D020 | Onboarded means .onboarded or history.jsonl exists; finishing writes marker | app | h_first_run | same |
| D021 | Icon rail with four pages, active one marked, focus moves | read only | r_edges: “the rail's four pages mark themselves and take the focus” | same |
| D022 | Toast shown 2200 ms, restarted by a new one | app | f_window | same |
| D023 | Colours follow Windows light/dark | read only | r_edges: “the colours follow Windows' light or dark setting” | same |
| D024 | Visible focus, reduced motion, layout under 900 px | read only | r_edges: “a narrow window stacks the page in one column” | same |
| D025 | Day labels TODAY, YESTERDAY, else short date | app | f_window | same |
| D026 | Today heading with long local date | app | f_window | same |
| D027 | Card "Taking notes now" with Stop notes while recording | read only | r_edges: “Today shows notes being taken, with Stop” | same |
| D028 | Upcoming event card with start time and minutes, floor and min 0 | test | `next_event_skips_meetings_started_over_5_minutes_ago` | same |
| D029 | No-event card text depends on calendar being connected | app | f_window | same |
| D030 | Today button toggles the meeting, toasts, refreshes after 1.2 s | app | g_meeting | same |
| D031 | Today's word, dictation and meeting counts; today only, 500/50 limits | app | f_window | same |
| D032 | Timeline: 30 dictations plus meetings, newest time first | app | f_window | same |
| D033 | Today empty state text | read only | r_edges: “an empty day says how to start” | same |
| D034 | Set-up checklist with 3 steps and done marks | app | l_actions: “set-up list shown” | same |
| D035 | Hide this list writes .checklist-hidden for good | app | l_actions: “set-up list hidden for good” | same |
| D036 | Notes: Meetings/Dictations switch, remembered; first item selected | app | f_window | same |
| D037 | Meetings list from folders: title, date, time, steps, minutes, ready | app | l_actions: “meetings list and reader” | same |
| D038 | Meeting rows with minutes, steps, "writing notes…", grouped by day | app | l_actions: “today lists the meeting” | same |
| D039 | Empty notes texts and Take notes now button | app | f_window | same |
| D040 | Meeting reader: sections, checkboxes, "None." | app | f_window | same |
| D041 | parse_summary: title, when, with/call/calendar, tasks, bullets | app | f_window; `parse_summary_reads_sections_and_tasks`; `summary_lists_attendees_and_call_and_only_names_go_to_ai` | same |
| D042 | No summary yet: title from folder, "Notes are still being written…" | app | o_states: “notes being taken show as being written” | same |
| D043 | Full transcript loads on first open | app | l_actions: “full transcript opens” | same |
| D044 | Write the summary again, with result toast | app | l_actions: “write the summary again” | same |
| D045 | Open folder opens that meeting's folder in Explorer | app | l_actions: “Open folder opens the meeting's folder”; `meeting_ids_cannot_escape_the_notes_folder` | same (after a fix) |
| D046 | Open in Google Calendar only for three https Google hosts | test | `links_are_limited_to_google_calendar_and_meet` | same |
| D047 | Meeting ids can't leave the notes folder; "No such meeting" | read only | r_edges: “a meeting id can't reach outside the notes folder” | same |
| D048 | Dictations list: last 200, newest first, with ai/pasted flags | app | f_window; `history_roundtrip` | same |
| D049 | Dictation reader meta line, raw text disclosure, empty state | app | f_window | same |
| D050 | Copy text copies and toasts "Copied" | app | l_actions: “dictation reader, and Copy text copies” | same |
| D051 | No delete, edit or export in Notes and Today | read only | r_edges: “Today and Notes have nothing to delete, edit or export” | same |
| D052 | My words page texts and placeholders | app | f_window | same |
| D053 | Add word replaces same word ignoring case, appends at end | app | f_window | same |
| D054 | Remove word ignoring case; empty list text | app | f_window | same |
| D055 | Dictionary updated in one locked step; readable JSON via tmp file | app | f_window; `dictionary_round_trip_and_cleanup` | same |
| D056 | Settings sections in order; scroll to a section | app | f_window | same |
| D057 | Settings save on change with Saved / Not saved | app | f_window | same |
| D058 | Empty or invalid number refused in the page | app | f_window | same |
| D059 | Lowering retention asks first; Cancel restores | app | l_actions: “lowering retention asks first; Cancel restores” | same |
| D060 | Only editable keys accepted; returns settings | app | f_window; `settings_coerce_like_python` | same |
| D061 | Validation messages; all or nothing | app | f_window; `settings_reject_bad_values_and_change_nothing` | same |
| D062 | Base URL must be https unless localhost | app | f_window; `base_url_must_be_https_unless_local`; `plain_http_base_url_never_sends_the_key` | same |
| D063 | Value coercion, speed clamp, unknown voice to af_heart | test | `settings_coerce_like_python`; `speed_is_clamped` | same |
| D064 | After a save: settings.json written, then speed, bar and AI applied | app | f_window; `settings_that_cannot_be_written_are_not_used` | same (after a fix) |
| D065 | Tidy with AI switch, default on, text | app | f_window; `defaults_match_python` | same |
| D066 | Switching AI resets model and prices only if default | app | l_actions: “switching AI keeps a model the user chose” | same |
| D067 | Your key row, hints, saved state, Save | app | o_states: “a key is saved, never shown to the page, the log or a file” | same |
| D068 | Key stored per provider in Credential Manager; never returned | test | `keys_are_stored_per_provider`; `roundtrip_and_collision_rule` | same |
| D069 | Test connection: Testing…, time taken and tidied sample | app | l_actions: “Test connection” | same |
| D070 | Test uses typed or saved key, fixed sentence, 15 s, logged | app | l_actions: “Test connection” | same |
| D071 | Connection errors in plain words, checked in order | test | `connection_errors_are_plain` | same |
| D072 | More AI options rows | read only | r_edges: “More AI options: address, models, prices and cost” | same |
| D073 | 30-day cost and monthly estimate | app | f_window; `usage_summary_counts_recent_days_only` | same |
| D074 | Learn switch on, screen spellings off by default | test | `defaults_match_python` | same |
| D075 | Notes folder box and native Browse picker | read only | r_edges: “Browse: the folder you pick is saved” | same |
| D076 | Google Calendar row and its states | test | `client_file_from_google_cloud` | same |
| D077 | Connect runs in background; page polls; error texts | test | `connect_saves_refresh_token_and_uses_pkce`; `cancelled_on_google` | same |
| D078 | Disconnect asks, revokes, clears email; Cancel during sign-in | test | `disconnect_revokes_and_forgets`; `connect_times_out_and_cancels` | same |
| D079 | google_status fields and error priority | read only | r_edges: “disconnected again, with the reason” | same |
| D080 | iCal link row, in a disclosure when Google is available | read only | r_edges: “with a Google client ID: Connect” | same |
| D081 | Ask me N min before; default 1 | test | `tick_prompts_once_within_the_window_and_fetches_when_due` | same |
| D082 | Retention days: min 1, default 90 | app | f_window; `settings_reject_bad_values_and_change_nothing` | same |
| D083 | Read aloud: eight voices and speed slider | test | `all_eight_voices_are_listed` | same |
| D084 | Hear sample saves voice and speed, then speaks the sentence | app | l_actions: “Hear sample plays, and keeps the voice and speed” | same |
| D085 | Start with Windows writes or removes Run value Yappr | test | `startup_toggle_writes_and_removes_run_value`; `startup_command_is_the_quoted_running_exe` | different on purpose: command is the quoted yappr.exe path, not pythonw |
| D086 | Murmur Run value or Startup shortcut becomes Yappr | test | `migrate_moves_the_murmur_run_value`; `migrate_replaces_the_murmur_startup_folder_shortcut`; `migrate_leaves_an_unrelated_shortcut_and_startup_off` | same |
| D087 | Show the bar switch acts at once | app | l_actions: “Show the bar acts at once” | same |
| D088 | Auto-update switch and version text | test | `built_from_source_only_notifies` | different on purpose: shows "0.2.0 (commit)" or "(built from source)" instead of git describe |
| D089 | Check now in Settings; answer is a notification | app | l_actions: “Check now answers” | same |
| D090 | Bar position row and Move it back | read only | r_edges: “Move it back puts the bar at the bottom centre” | same |
| D091 | Microphone list: default plus MME names, sorted | test | `input_devices_match_python_sounddevice` | same |
| D092 | Free memory after N min idle; 0 keeps loaded | test | `load_pin_idle_unload_reload` | same |
| D093 | Shortcuts reference and Show the welcome again | app | l_actions: “Show the welcome again” | same |
| D094 | No page keyboard shortcuts of its own; only normal Tab, Enter, Space | read only | r_edges: “Tab moves through the page with a visible focus ring” | same (after a fix) |
| D095 | Welcome progress dots and "Step N of 3" | app | h_first_run | same |
| D096 | Welcome step 1 notices the first new dictation | app | h_first_run | same |
| D097 | Welcome step 2: choose AI, address, key, skip | app | h_first_run | same |
| D098 | Check and save tests the key before storing it | read only | r_edges: “the welcome tests a key before keeping it” | same |
| D099 | Welcome step 3 and Start using Yappr | app | h_first_run | same |
| D100 | Closing the welcome early shows it again next start | app | o_states: “the welcome opens (start” | same |
| D101 | state() keys | app | f_window | same |
| D102 | Channel file: releases, main, off; else notify only | test | `channel_file`; `off_never_checks` | same |
| D103 | Timings 120 s, 4 h, 120 s idle, 20 s poll; env overrides | app | evidence/d7/upgrade-from-python.txt | same |
| D104 | First check after the initial wait, whatever the uptime | app | evidence/d7/upgrade-from-python.txt; `the_first_automatic_check_runs_soon_after_boot` | same |
| D105 | Warning logged when update addresses are overridden | app | f_window; evidence/d7/upgrade-from-python.txt | different on purpose: YAPPR_UPDATE_EDGE_URL replaces the git URL variable |
| D106 | Releases channel: latest release, v tag, notes | app | evidence/d7/upgrade-from-python.txt; `releases_channel_ignores_edge_until_a_release` | different on purpose: downloads a checksummed zip instead of fetching a git tag |
| D107 | Main channel: label main sha7, notes from last 3 non-merge commits | test | `main_channel_takes_edge` | fixed in release.yml by reading only: runs on GitHub when main changes |
| D108 | short_notes joins bullets, skips headings, 160 characters | app | evidence/d7/upgrade-from-python.txt; `notes_are_short` | different on purpose: also skips the edge release's "commit:" line |
| D109 | A copy is never moved backwards | test | `a_build_newer_than_the_latest_release_is_up_to_date` | fixed in release.yml by reading only: runs on GitHub when main changes |
| D110 | A version that failed here is skipped; newer offered | test | `a_version_that_failed_is_not_tried_again` | same |
| D111 | Only an exact official copy installs itself; else told why | test | `built_from_source_only_notifies` | different on purpose: git reasons become "built from source"; official exe updates over edited docs |
| D112 | Unchanged fork updates from the original repository | not applicable or deliberate difference | - | different on purpose: no git remotes involved; exe always asks the original repo |
| D113 | Channel off: no network at all | test | `off_never_checks` | same |
| D114 | Non-git copy compares version numbers, gets a link | test | `version_numbers_compare_by_leading_digits`; `versions_compare_like_python` | different on purpose: downloaded copies can now update themselves instead of only a link |
| D115 | Update state per install folder, sha1 of path | app | evidence/d7/upgrade-from-python.txt; `state_dir_matches_python` | different on purpose: helper.exe, staged and backup replace helper.py |
| D116 | Background check skipped if busy; manual waits up to 300 s | test | `check_now_answers_even_while_a_background_check_runs` | same |
| D117 | Check now works with auto-update off; "Updates are off" text | test | `off_never_checks` | same |
| D118 | Failed check: manual notification, background log only | not applicable or deliberate difference | - | different on purpose: adds "Couldn't download the update" for a failed download |
| D119 | Found by hand: "is ready"; by background: silent | test | `check_now_answers_even_while_a_background_check_runs` | same |
| D120 | "is out" with reason and link; background once per version | test | `built_from_source_only_notifies` | same |
| D121 | "Yappr is up to date" with the version | app | l_actions: “Check now answers” | same |
| D122 | No install while busy; automatic needs 120 s idle, closed window | test | `an_update_never_begins_while_yappr_is_busy`; `an_update_never_begins_while_yappr_is_in_use` | same |
| D123 | begin_update blocks new work or says try later; cancel releases | test | `an_update_never_begins_while_yappr_is_in_use`; `once_an_update_begins_nothing_new_starts` | same |
| D124 | Helper copied outside the folder, plan written, started detached; failure cancels | test | `a_failed_hand_over_lets_yappr_carry_on` | different on purpose: helper is a copy of yappr.exe; the hash flaw is D127 |
| D125 | "Updating Yappr…" toast, window closes, exit after 1.5 s | app | p_update: “installs itself once idle” | same |
| D126 | Helper waits 180 s for the app to close, else stops | test | `helper_waits_for_yappr_to_close_but_not_for_ever` | same |
| D127 | Folder changed since the check, or Yappr restarted: left alone | test | `helper_never_touches_an_install_whose_exe_changed_after_the_check`; `helper_leaves_a_yappr_started_meanwhile_running`; `the_plan_names_the_exe_the_check_saw_not_the_one_there_hours_later` | same (after a fix) |
| D128 | If moving forward fails with nothing changed, folder is left alone | test | `helper_installs_and_starts_the_new_version`; `helper_puts_moved_files_back_when_a_later_one_cannot_be_moved` | same (after a fix) |
| D129 | Dependencies installed only when they changed | not applicable or deliberate difference | - | different on purpose: yappr.exe has no separate Python packages to install |
| D130 | Self-check before switching over, 300 s limit | test | `helper_goes_back_when_the_new_version_fails_its_self_check` | different on purpose: checks assets and data folder; compiled exe has no imports |
| D131 | New version must report healthy in 120 s; hung one ended | test | `helper_ends_a_new_version_that_hangs_and_goes_back`; `helper_goes_back_when_the_new_version_closes_right_after_starting` | different on purpose: ends only yappr.exe, since no launcher-child pair exists now |
| D132 | healthy marker about 3 s after start; nonce removed | app | evidence/d7/upgrade-from-python.txt; `started_by_a_helper_leaves_a_marker_the_python_bridge_can_still_see` | different on purpose: also writes running-nonce for the upgrade bridge |
| D133 | Rollback restores old version, remembers bad one, reports truthfully | test | `helper_goes_back_when_the_new_version_fails_its_self_check`; `helper_goes_back_when_the_new_version_closes_right_after_starting`; `helper_keeps_every_file_when_the_first_one_cannot_be_moved` | same (after a fix) |
| D134 | Yappr started during install: no second copy, still success | test | `helper_keeps_a_yappr_started_during_the_install` | same |
| D135 | last-update.json and helper.log format | test | `helper_installs_and_starts_the_new_version` | different on purpose: versions or edge ids instead of SHAs; time ends in Z |
| D136 | Result read once; updated, failed or repair notification | app | evidence/d7/upgrade-from-python.txt; `python_helper_result_counts_for_this_version`; `helper_keeps_every_file_when_the_first_one_cannot_be_moved` | same (after a fix) |
| D137 | Notifications from the tray, or a 4 s bar toast without one | app | evidence/d7/upgrade-from-python.txt | fixed by reading only: no test runs without a tray |
| D138 | Tray menu: updates, meeting notes, settings, default Open Yappr | app | m_app: “tray menu items” | same |
| D139 | Update integrity checks | app | evidence/d7/upgrade-from-python.txt; `download_rejects_a_wrong_checksum` | different on purpose: stronger: SHA-256 checked before install; still unsigned |
| D140 | Single-instance lock name, suffix for custom data folder | app | j_single_instance; `instance_names`; `mutex_excludes_a_second_instance`; `single_instance_interoperates_with_python` | same |
| D141 | Installer options, intro text, numbered steps | not applicable or deliberate difference | - | different on purpose: 3 steps instead of 4, new -FromZip, reworded intro |
| D142 | Finds Python 3.10-3.13 or says what to install | not applicable or deliberate difference | - | different on purpose: Python is no longer needed |
| D143 | Creates .venv, removes old murmur package | not applicable or deliberate difference | - | different on purpose: no .venv; installer says the old one can go |
| D144 | Channel file decision, dev folders off, kept when omitted | app | p_update: “channel off: Check now says updates are off” | same |
| D145 | New clone starts from the latest release | not applicable or deliberate difference | - | different on purpose: downloads the latest release's exe; git checkout not moved |
| D146 | Installs Yappr, says so, prints Updates channel | not applicable or deliberate difference | - | different on purpose: unpacks the release zip; "Downloaded Yappr" text; repair issue is D136 |
| D147 | Downloads speech model and voice | test | `paths_follow_the_hub_cache_layout` | different on purpose: one step with progress; no warm-up; shared failure text |
| D148 | Start Menu shortcut; old Murmur one removed | app | evidence/d7/upgrade-from-python.txt | different on purpose: shortcut targets yappr.exe with its own icon |
| D149 | "All set.", hints, starts Yappr unless -NoStart | CI | .github/workflows/clean-install.yml | same |
| D150 | Installer never sets start-with-Windows, no uninstall, no registry | CI | .github/workflows/clean-install.yml | same |
| D151 | CI tests on pull requests and main | not applicable or deliberate difference | - | different on purpose: cargo tests, clippy and bridge pytest instead of old pytest |
| D152 | Release only after tag on main and tests pass | not applicable or deliberate difference | - | different on purpose: attaches the Windows zip and checksum; edge pre-release added |
| D153 | Release check: tag, versions, changelog notes | not applicable or deliberate difference | - | different on purpose: also checks Cargo.toml; "Bump them all" |
| D154 | Secret scan of full git history | CI | .github/workflows/secret-scan.yml | same |
| D155 | Changelog bullets become the update notification | app | evidence/d7/upgrade-from-python.txt; `releases_channel_ignores_edge_until_a_release` | same |
| D156 | README update promises | not applicable or deliberate difference | - | different on purpose: text now describes the zip; broken cases are D128, D133 |
