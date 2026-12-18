# yappr.exe end-to-end journeys

exe: %USERPROFILE%\AppData\Local\Temp\claude\48bf43ee6d78f00c\19a4cd32-40b4-45ac-9947-94626051dc62\scratchpad\bin\yappr.exe (Fri Dec 18 02:10:56 2026)
last run: Fri Dec 18 02:22:03 2026

- PASS a_hold_dictate: pasted 139 chars (~79s after release); history pasted=True; log line=yes (CPU load 85%)
- PASS b_handsfree: pasted 139 chars ~2s after stop; new history rows=1; space leaked into target=False (CPU load 73%)
- PASS c_cancel: 3 taps held [0.12, 0.253, 0.116]s (sender side) + 1 chord+K; cancel events=4 (want 4); history rows=0; target text='' (CPU load 47%)
- PASS c_paste_last: live paste-last matches last dictation=True; after restart=True; literal Z typed=False (CPU load 100%)
- FLAKY d_back_to_back [PASS 23:31; FAIL 23:54 and 00:11 while other instances shared the clipboard]: dictations pasted 1/2; non-text clipboard item restored=False; history rows=2 pasted=[True, True] (CPU load 62%)
- INVALID(env) e_read_aloud [clean 23:35 run passed every functional check; see e_read_aloud.txt]: {"selected_chars": null, "clipboard_restored_after_capture": true, "sound_while_reading": 0.0, "sound_while_paused": 0.0, "sound_after_resume": 0.0, "read_speed_saved": 1.4, "read_speed_before": 1.3, "sound_after_speed_change": 0.0, "sound_after_stop": 0.0, "read_stats_line": false, "clipboard_after_stop": true, "typed_into_target": false, "sound_during_dictation": 0.0, "playing_before_dictation": 0.0, "sound_after_dictation_start_and_release": 0.0, "read_stats_after_interrupt": false} (CPU load 97%)
- PASS f_window: opened=yes; pages failing=[]; settings saved=True; bad setting rejected=True; dictionary add/remove=True; page JS errors=none (CPU load 97%)
- PASS g_meeting: meeting folder finished=True; files=['.yappr-meeting', 'state.json', 'summary.md', 'transcript.md']; transcript has speech=True; both speakers=True; summary.md from fake LLM=True; meeting_active while recording=True; LLM calls=1 (CPU load 56%)
- PASS h_first_run: welcome opened=yes; .onboarded before=False after=True (CPU load 100%)
- PASS i_bar_tray: bar window=visible; tray icon=True; mean pixel change idle->listening 99.00, listening->processing 3.90, listening->idle-after 99.00, idle->idle-after 0.00 (CPU load 85%)
- PASS j_single_instance: second launch exit code=0; first still alive=True; 'already running' logged=True (CPU load 77%)
- PASS k_recovery: meeting folder=yes; 'recovering meeting' logged=True; finished after relaunch=True; recovered note in transcript=True; summary.md=True (CPU load 67%)
- PASS l_actions: 20/20 window actions work; failing=[] (CPU load 0%)
- FAIL m_app: 5/6 app behaviours work; failing=['harness 2'] (CPU load 76%)
