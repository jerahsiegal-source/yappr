# SMOKE TEST ONLY (contended), Python baseline, NOT final numbers: attempt1

- Run: 2026-12-17 22:12:33, rounds: 1, order: python1
- Apps: python = python %USERPROFILE%\Documents\Projects\Voice-to-text @ f8eef60
- Machine: {'logical_cpus': 16}
- Settings: cleanup=off, stt_idle_unload_min=0.5, meeting=meet3@8.0x, test chord ctrl+shift, fake LLM on 127.0.0.1, auto_update off

| metric | unit | python median (p95) [n, flagged, warm-up, errors] |
|---|---|---|
| cold_start_s | s | 2.76 (2.76) [1, 1, 0, 0] |
| warm_start_s | s | 20.3 (20.3) [1, 1, 0, 0] |
| voice_load_s | s | 4.80 (5.97) [2, 2, 0, 0] |
| mem_idle_voice_ready_ws_mb | MB | 277 (277) [1, 1, 0, 0] |
| mem_idle_voice_ready_private_mb | MB | 250 (250) [1, 1, 0, 0] |
| mem_idle_after_dictation_ws_mb | MB | 954 (954) [1, 1, 0, 0] |
| mem_idle_after_dictation_private_mb | MB | 960 (960) [1, 1, 0, 0] |
| mem_idle_after_unload_ws_mb | MB | 305 (305) [1, 1, 0, 0] |
| mem_idle_after_unload_private_mb | MB | 308 (308) [1, 1, 0, 0] |
| cpu_idle_pct_core | % of one core | 0.781 (0.781) [1, 1, 0, 0] |
| cpu_idle_pct_machine | % of machine | 0.049 (0.049) [1, 1, 0, 0] |
| cpu_s_meeting_stop_to_notes | CPU s (stop to notes) | 86.2 (86.2) [1, 1, 0, 0] |
| cpu_s_meeting_total | CPU s (start to notes) | 88.7 (88.7) [1, 1, 0, 0] |
| dictation_fg30_external_s | s | – [0, 0, 0, 1] |
| dictation_short_external_s | s | – [0, 0, 0, 2] |
| foreground_bench_unit_idle_s | s | 0.065 (0.065) [1, 1, 0, 0] |
| foreground_slowdown_dictation_pct | % | – [0, 0, 0, 1] |
| foreground_slowdown_meeting_notes_pct | % | 6.26 (6.26) [1, 1, 0, 0] |
| meeting_stop_to_notes_s | s | 160 (160) [1, 1, 0, 0] |
| mem_peak_meeting_private_mb | MB | 1081 (1081) [1, 1, 0, 0] |
| mem_peak_meeting_recording_ws_mb | MB | 309 (309) [1, 1, 0, 0] |
| mem_peak_meeting_ws_mb | MB | 1049 (1049) [1, 1, 0, 0] |
| read_long_first_audio_log_s | s | – [0, 0, 0, 1] |
| read_short_first_audio_log_s | s | – [0, 0, 0, 1] |

## Machine load around each measurement

| app | round | phase | when | total CPU % | top other processes (% of machine) |
|---|---|---|---|---|---|
| python | 1 | cold-start | before | 100.0 | python.exe 18.2, Aura.Service.exe 10.4, System 9.2, dwm.exe 8.6, rustc.exe 8.2 |
| python | 1 | cold-start | after | 100.0 | rustc.exe 21.1, python.exe 18.1, svchost.exe 7.9, rustc.exe 6.2, dwm.exe 6.1 |
| python | 1 | idle | before | 94.7 | python.exe 20.2, pythonw.exe 10.3, Aura.Service.exe 9.4, rustc.exe 6.5, cargo.exe 4.4 |
| python | 1 | idle | after | 100.0 | Aura.Service.exe 9.0, rustc.exe 8.1, System 8.0, rustc.exe 6.4, rustc.exe 5.6 |
| python | 1 | warm-start | before | 93.2 | rustc.exe 30.2, System 8.9, pythonw.exe 8.8, rustc.exe 6.9, asr_bench.exe 6.6 |
| python | 1 | warm-start | after | 98.5 | asr_bench.exe 16.2, Aura.Service.exe 7.4, rustc.exe 6.1, pythonw.exe 6.1, rustc.exe 5.7 |
| python | 1 | dictation-short | before | 42.3 | asr_bench.exe 18.8, pythonw.exe 17.9, System 2.3, dwm.exe 1.0, Aura.App.exe 0.5 |
| python | 1 | dictation-short | after | 99.9 | rustc.exe 45.3, asr_bench.exe 17.4, rustc.exe 10.2, rustc.exe 7.7, System 6.8 |
| python | 1 | dictation-short | before | 98.4 | asr_bench.exe 17.5, rustc.exe 13.3, Aura.Service.exe 9.9, pythonw.exe 8.3, rustc.exe 6.6 |
| python | 1 | dictation-short | after | 95.5 | asr_bench.exe 18.3, rustc.exe 11.3, pythonw.exe 10.1, rustc.exe 6.3, System 6.2 |
| python | 1 | foreground | before | 99.7 | asr_bench.exe 16.2, rustc.exe 10.6, Aura.Service.exe 8.5, rustc.exe 6.4, pythonw.exe 5.8 |
| python | 1 | foreground | after | 99.5 | python.exe 17.2, Aura.Service.exe 12.1, rustc.exe 9.4, pythonw.exe 6.2, compact.exe 5.8 |
| python | 1 | unload | before | 99.1 | python.exe 18.8, rustc.exe 15.1, Aura.Service.exe 9.8, rustc.exe 8.1, pythonw.exe 6.6 |
| python | 1 | unload | after | 100.0 | python.exe 19.7, Aura.Service.exe 16.9, rustc.exe 15.1, pythonw.exe 7.9, SearchIndexer.exe 7.3 |
| python | 1 | read | before | 98.7 | python.exe 16.8, rustc.exe 12.3, Aura.Service.exe 10.5, pythonw.exe 6.7, python.exe 5.5 |
| python | 1 | read | after | 100.0 | asr_bench.exe 42.5, pythonw.exe 11.5, Aura.Service.exe 7.6, dwm.exe 7.4, python.exe 7.1 |
| python | 1 | meeting | before | 97.1 | asr_bench.exe 39.1, pythonw.exe 17.0, python.exe 10.5, System 7.0, PlayerLocationCheckService.exe 5.8 |
| python | 1 | meeting | after | 99.9 | python.exe 18.7, yappr-b47885951c541d5c.exe 15.4, Aura.Service.exe 9.6, codex.exe 7.8, yappr.exe 6.9 |

## Errors and notes

- python r1 dictation_short_external_s: paste target never got focus
- python r1 dictation_short_external_s: paste target never got focus
- python r1 dictation_fg30_external_s: paste target never got focus
- python r1 foreground_slowdown_dictation_pct: no dictation or no idle baseline
- python r1 read_short_first_audio_log_s: read target never got focus
- python r1 read_long_first_audio_log_s: read target never got focus
- app=python, round=1, session=cold, killed=['pythonw.exe:762568', 'pythonw.exe:767772', 'pythonw.exe:761256', 'pythonw.exe:763692']
- app=python, round=1, session=warm, meeting_start_click=real
- app=python, round=1, session=warm, unexpected_dictations=3, unexpected_hotkey_starts=5, dictations_driven=0
- app=python, round=1, session=warm, killed=['pythonw.exe:750708', 'pythonw.exe:767936', 'pythonw.exe:768596', 'pythonw.exe:769816'], errors_in_log=0
