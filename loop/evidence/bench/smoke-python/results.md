# SMOKE TEST ONLY (contended), Python baseline, NOT final numbers: smoke-python

- Run: 2026-12-17 22:30:35, rounds: 1, order: python1
- Apps: python = python %USERPROFILE%\Documents\Projects\Voice-to-text @ f8eef60
- Machine: {'logical_cpus': 16}
- Settings: cleanup=off, stt_idle_unload_min=0.5, meeting=meet3@8.0x, test chord ctrl+shift, fake LLM on 127.0.0.1, auto_update off

| metric | unit | python median (p95) [n, flagged, warm-up, errors] |
|---|---|---|
| cold_start_s | s | 9.48 (9.48) [1, 1, 0, 0] |
| warm_start_s | s | 7.05 (7.05) [1, 1, 0, 0] |
| voice_load_s | s | 3.00 (3.36) [2, 2, 0, 0] |
| mem_idle_voice_ready_ws_mb | MB | – [0, 0, 0, 1] |
| mem_idle_voice_ready_private_mb | MB | – [0, 0, 0, 1] |
| mem_idle_after_unload_ws_mb | MB | – [0, 0, 0, 1] |
| mem_idle_after_unload_private_mb | MB | – [0, 0, 0, 1] |
| cpu_idle_pct_core | % of one core | – [0, 0, 0, 1] |
| cpu_idle_pct_machine | % of machine | – [0, 0, 0, 1] |
| cpu_s_after_release_fg30 | CPU s (release to paste+0.5s) | – [0, 0, 0, 1] |
| cpu_s_after_release_short | CPU s (release to paste+0.5s) | – [0, 0, 0, 3] |
| cpu_s_dictation_fg30 | CPU s (press to paste+0.5s) | – [0, 0, 0, 1] |
| cpu_s_dictation_short | CPU s (press to paste+0.5s) | – [0, 0, 0, 3] |
| cpu_s_read_long | CPU s | 54.6 (54.6) [1, 1, 0, 0] |
| cpu_s_read_short | CPU s | 0.188 (0.188) [1, 1, 0, 0] |
| dictation_fg30_external_s | s | – [0, 0, 0, 1] |
| dictation_fg30_internal_ready_s | s | – [0, 0, 0, 1] |
| dictation_short_external_s | s | – [0, 0, 0, 3] |
| dictation_short_internal_ready_s | s | – [0, 0, 0, 3] |
| foreground_bench_unit_idle_s | s | 0.050 (0.050) [1, 1, 0, 0] |
| foreground_slowdown_dictation_pct | % | – [0, 0, 0, 1] |
| meeting_stop_to_notes_s | s | – [0, 0, 0, 1] |
| mem_peak_dictation_fg30_private_mb | MB | – [0, 0, 0, 1] |
| mem_peak_dictation_fg30_ws_mb | MB | – [0, 0, 0, 1] |
| mem_peak_dictation_short_private_mb | MB | – [0, 0, 0, 3] |
| mem_peak_dictation_short_ws_mb | MB | – [0, 0, 0, 3] |
| mem_peak_read_long_private_mb | MB | 789 (789) [1, 1, 0, 0] |
| mem_peak_read_long_ws_mb | MB | 450 (450) [1, 1, 0, 0] |
| mem_peak_read_short_private_mb | MB | 320 (320) [1, 1, 0, 0] |
| mem_peak_read_short_ws_mb | MB | 226 (226) [1, 1, 0, 0] |
| read_long_first_audio_log_s | s | 5.76 (5.76) [1, 1, 0, 0] |
| read_long_first_sound_loopback_s | s | 6.01 (6.01) [1, 1, 0, 0] |
| read_pause_latency_s | s | 0.247 (0.247) [1, 1, 0, 0] |
| read_resume_latency_s | s | 0.221 (0.221) [1, 1, 0, 0] |
| read_short_first_audio_log_s | s | – [0, 0, 0, 1] |
| read_short_first_sound_loopback_s | s | – [0, 0, 0, 1] |
| read_stop_latency_s | s | – [0, 0, 0, 1] |

## Machine load around each measurement

| app | round | phase | when | total CPU % | top other processes (% of machine) |
|---|---|---|---|---|---|
| python | 1 | cold-start | before | 98.4 | python.exe 19.6, Aura.Service.exe 8.0, rustc.exe 6.7, rustc.exe 6.4, dwm.exe 6.2 |
| python | 1 | cold-start | after | 97.9 | python.exe 17.7, Aura.Service.exe 13.1, rustc.exe 7.2, System 4.8, dwm.exe 4.7 |
| python | 1 | idle | before | 100.0 | System 13.0, python.exe 12.2, svchost.exe 7.7, rustc.exe 7.4, rustc.exe 7.1 |
| python | 1 | idle | after | 100.0 | System 38.2, python.exe 24.3, yappr.exe 22.6, Aura.Service.exe 20.5, svchost.exe 19.8 |
| python | 1 | warm-start | before | 94.6 | System 22.1, python.exe 13.4, svchost.exe 10.6, node.exe 8.4, Aura.Service.exe 6.6 |
| python | 1 | warm-start | after | 100.0 | python.exe 33.4, node.exe 17.8, Aura.Service.exe 12.8, System 12.6, rustc.exe 12.3 |
| python | 1 | dictation-short | before | 100.0 | python.exe 28.5, rustc.exe 25.7, System 16.8, WmiPrvSE.exe 15.2, svchost.exe 14.2 |
| python | 1 | dictation-short | after | 99.4 | asr_bench.exe 19.0, session.exe 15.2, System 14.1, rustc.exe 13.7, Aura.Service.exe 8.9 |
| python | 1 | dictation-short | before | 100.0 | rustc.exe 25.4, asr_bench.exe 17.2, System 7.6, node.exe 7.5, rustc.exe 6.5 |
| python | 1 | dictation-short | after | 99.9 | rustc.exe 51.2, asr_bench.exe 8.2, System 7.7, dwm.exe 4.7, codex.exe 3.9 |
| python | 1 | dictation-short | before | 79.6 | rustc.exe 31.5, System 13.9, asr_bench.exe 9.6, Aura.Service.exe 4.8, dwm.exe 4.4 |
| python | 1 | dictation-short | after | 79.4 | rustc.exe 31.9, System 8.4, rustc.exe 5.5, python.exe 4.4, pythonw.exe 2.9 |
| python | 1 | foreground | before | 64.6 | WmiPrvSE.exe 13.6, System 11.0, python.exe 5.0, pythonw.exe 4.8, rustc.exe 3.1 |
| python | 1 | foreground | after | 62.9 | python.exe 20.5, Aura.Service.exe 9.0, python.exe 6.4, rustc.exe 5.5, System 4.6 |
| python | 1 | unload | before | 66.3 | python.exe 18.6, Aura.Service.exe 11.7, python.exe 6.5, rustc.exe 6.1, rustc.exe 5.2 |
| python | 1 | unload | after | 99.8 | rustc.exe 37.9, rustc.exe 33.6, System 7.9, Aura.Service.exe 5.4, python.exe 4.2 |
| python | 1 | read | before | 99.3 | rustc.exe 31.0, rustc.exe 15.4, System 14.8, Aura.Service.exe 5.4, python.exe 4.9 |
| python | 1 | read | after | 100.0 | rustc.exe 93.3, svchost.exe 9.7, System 7.1, Aura.Service.exe 5.6, compact.exe 3.5 |
| python | 1 | meeting | before | 98.5 | rustc.exe 71.5, svchost.exe 6.7, System 5.3, Aura.Service.exe 4.1, powershell.exe 3.4 |
| python | 1 | meeting | after | 51.7 | Aura.Service.exe 16.7, rustc.exe 6.4, powershell.exe 5.1, powershell.exe 4.0, backgroundTaskHost.exe 3.3 |

## Errors and notes

- python r1 dictation_short_external_s: nothing pasted (focus moved away from the target)
- python r1 dictation_short_external_s: nothing pasted (focus moved away from the target)
- python r1 dictation_short_external_s: nothing pasted (focus moved away from the target)
- python r1 dictation_short_internal_ready_s: no 'dictation ... ready in' line
- python r1 dictation_fg30_external_s: nothing pasted (focus moved away from the target)
- python r1 foreground_slowdown_dictation_pct: no verified dictation or no idle baseline
- python r1 read_short_first_audio_log_s: no 'read ... first audio' line
- python r1 meeting_stop_to_notes_s: could not start a meeting: no meeting started
- app=python, round=1, session=cold, killed=['pythonw.exe:839496', 'pythonw.exe:842688', 'pythonw.exe:840724', 'pythonw.exe:821268']
- app=python, round=1, session=warm, unexpected_dictations=1, unexpected_hotkey_starts=1, dictations_driven=4
- app=python, round=1, session=warm, killed=['pythonw.exe:824516', 'pythonw.exe:847448', 'pythonw.exe:823696', 'pythonw.exe:827424'], errors_in_log=0
