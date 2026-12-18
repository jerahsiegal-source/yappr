# yappr.exe end-to-end journeys

exe of the last run: sha256 ab2d2fea79cf3424 (Fri Dec 18 02:40:58 2026)
last run: Fri Dec 18 03:04:56 2026

- PASS a_hold_dictate: pasted 139 chars (~1s after release); history pasted=True; log line=yes; test window in front before/release/end=[True, True, True] (CPU load 23%)
- PASS b_handsfree: pasted 139 chars ~2s after stop; new history rows=1; space leaked into target=False (CPU load 9%)
- PASS c_cancel: taps held [0.052, 0.051, 0.052]s (sender side; the 3 under 0.3 s must cancel) + 1 chord+K; cancel events=4 (want 4); history rows=0; target text='' (CPU load 38%)
- PASS c_paste_last: live paste-last matches last dictation=True; after restart=True; literal Z typed=False (CPU load 19%)
- FLAKY d_back_to_back [PASS 23:31; FAIL 23:54 and 00:11 while other instances shared the clipboard]: dictations pasted 1/2; non-text clipboard item restored=False; history rows=2 pasted=[True, True] (CPU load 62%)
- PASS d_back_to_back: dictations pasted 2/2; non-text clipboard item restored=True; history rows=2 pasted=[True, True] (CPU load 14%)
- INVALID(env) e_read_aloud [clean 23:35 run passed every functional check; see e_read_aloud.txt]: {"selected_chars": null, "clipboard_restored_after_capture": true, "sound_while_reading": 0.0, "sound_while_paused": 0.0, "sound_after_resume": 0.0, "read_speed_saved": 1.4, "read_speed_before": 1.3, "sound_after_speed_change": 0.0, "sound_after_stop": 0.0, "read_stats_line": false, "clipboard_after_stop": true, "typed_into_target": false, "sound_during_dictation": 0.0, "playing_before_dictation": 0.0, "sound_after_dictation_start_and_release": 0.0, "read_stats_after_interrupt": false} (CPU load 97%)
- PASS e_read_aloud: {"selected_chars": 1060, "clipboard_restored_after_capture": true, "sound_while_reading": 0.8725388601036269, "sound_while_paused": 0.0, "sound_after_resume": 0.93, "read_speed_saved": 1.5, "read_speed_before": 1.3, "sound_after_speed_change": 0.9, "sound_after_stop": 0.0, "read_stats_line": true, "clipboard_after_stop": true, "typed_into_target": false, "sound_during_dictation": 0.0, "playing_before_dictation": 0.9233333333333333, "sound_after_dictation_start_and_release": 0.0, "read_stats_after_interrupt": true} (CPU load 100%)
- PASS f_window: opened=yes; pages failing=[]; settings saved=True; bad setting rejected=True; dictionary add/remove=True; page JS errors=none (CPU load 25%)
- PASS g_meeting: meeting folder finished=True; files=['.yappr-meeting', 'state.json', 'summary.md', 'transcript.md']; transcript has speech=True; both speakers=True; summary.md from fake LLM=True; meeting_active while recording=True; LLM calls=1 (CPU load 28%)
- PASS h_first_run: welcome opened=yes; .onboarded before=False after=True (CPU load 23%)
- PASS i_bar_tray: bar window=visible; tray icon=True; mean pixel change idle->listening 99.00, listening->processing 99.00, listening->idle-after 99.00, idle->idle-after 0.00 (CPU load 23%)
- PASS j_single_instance: second launch exit code=0; first still alive=True; 'already running' logged=True (CPU load 29%)
- PASS k_recovery: meeting folder=yes; 'recovering meeting' logged=True; finished after relaunch=True; recovered note in transcript=True; summary.md=True (CPU load 24%)
- PASS l_actions: 20/20 window actions work; failing=[] (CPU load 0%)
- PASS m_app: 15/15 app behaviours work; failing=[] (CPU load 17%)
- PASS n_context: 19/19 behaviours work; failing=[] (CPU load 23%)
- FAIL o_states: 27/29 behaviours work; failing=['and leave no folder', "switching AI takes that service's model and prices when they were the defaults"] (CPU load 13%)
