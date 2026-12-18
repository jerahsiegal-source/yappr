# SMOKE TEST ONLY (contended), Python baseline, NOT final numbers: attempt2

- Run: 2026-12-17 22:21:18, rounds: 1, order: python1
- Apps: python = python %USERPROFILE%\Documents\Projects\Voice-to-text @ f8eef60
- Machine: {'logical_cpus': 16}
- Settings: cleanup=off, stt_idle_unload_min=0.5, meeting=meet3@8.0x, test chord ctrl+shift, fake LLM on 127.0.0.1, auto_update off

| metric | unit | python median (p95) [n, flagged, warm-up, errors] |
|---|---|---|
| cold_start_s | s | 3.24 (3.24) [1, 1, 0, 0] |
| warm_start_s | s | 23.1 (23.1) [1, 1, 0, 0] |
| voice_load_s | s | 7.35 (10.5) [2, 2, 0, 0] |
| mem_idle_voice_ready_ws_mb | MB | 278 (278) [1, 1, 0, 0] |
| mem_idle_voice_ready_private_mb | MB | 251 (251) [1, 1, 0, 0] |
| mem_idle_after_unload_ws_mb | MB | 147 (147) [1, 1, 0, 0] |
| mem_idle_after_unload_private_mb | MB | 310 (310) [1, 1, 0, 0] |
| cpu_idle_pct_core | % of one core | 0.625 (0.625) [1, 1, 0, 0] |
| cpu_idle_pct_machine | % of machine | 0.039 (0.039) [1, 1, 0, 0] |
| cpu_s_after_release_fg30 | CPU s (release to paste+0.5s) | – [0, 0, 0, 1] |
| cpu_s_after_release_short | CPU s (release to paste+0.5s) | – [0, 0, 0, 2] |
| cpu_s_dictation_fg30 | CPU s (press to paste+0.5s) | – [0, 0, 0, 1] |
| cpu_s_dictation_short | CPU s (press to paste+0.5s) | – [0, 0, 0, 2] |
| cpu_s_read_short | CPU s | 31.5 (31.5) [1, 1, 0, 0] |
| dictation_fg30_external_s | s | – [0, 0, 0, 1] |
| dictation_fg30_internal_ready_s | s | – [0, 0, 0, 1] |
| dictation_short_external_s | s | – [0, 0, 0, 2] |
| dictation_short_internal_ready_s | s | – [0, 0, 0, 2] |
| foreground_bench_unit_idle_s | s | 0.066 (0.066) [1, 1, 0, 0] |
| foreground_slowdown_dictation_pct | % | – [0, 0, 0, 1] |
| mem_peak_dictation_fg30_private_mb | MB | – [0, 0, 0, 1] |
| mem_peak_dictation_fg30_ws_mb | MB | – [0, 0, 0, 1] |
| mem_peak_dictation_short_private_mb | MB | – [0, 0, 0, 2] |
| mem_peak_dictation_short_ws_mb | MB | – [0, 0, 0, 2] |
| mem_peak_read_short_private_mb | MB | 384 (384) [1, 1, 0, 0] |
| mem_peak_read_short_ws_mb | MB | 300 (300) [1, 1, 0, 0] |
| read_short_first_audio_log_s | s | 9.72 (9.72) [1, 1, 0, 0] |
| read_short_first_sound_loopback_s | s | 10.0 (10.0) [1, 1, 0, 0] |

## Machine load around each measurement

| app | round | phase | when | total CPU % | top other processes (% of machine) |
|---|---|---|---|---|---|
| python | 1 | cold-start | before | 96.4 | Aura.Service.exe 12.0, pythonw.exe 7.0, rustc.exe 6.5, rustc.exe 6.2, powershell.exe 4.7 |
| python | 1 | cold-start | after | 95.2 | Aura.Service.exe 8.4, rustc.exe 5.5, pythonw.exe 5.5, System 5.5, rustc.exe 5.3 |
| python | 1 | idle | before | 100.0 | Aura.Service.exe 8.1, rustc.exe 6.5, rustc.exe 6.4, rustc.exe 6.2, rustc.exe 6.2 |
| python | 1 | idle | after | 99.3 | Aura.Service.exe 14.5, System 9.0, svchost.exe 8.5, dwm.exe 4.4, SearchIndexer.exe 3.1 |
| python | 1 | warm-start | before | 66.8 | pythonw.exe 14.8, Aura.Service.exe 6.4, System 6.1, svchost.exe 5.1, svchost.exe 3.4 |
| python | 1 | warm-start | after | 83.0 | WmiPrvSE.exe 9.5, System 7.3, Aura.Service.exe 6.7, cl.exe 5.0, cl.exe 5.0 |
| python | 1 | dictation-short | before | 100.0 | Aura.Service.exe 18.2, WmiPrvSE.exe 13.9, System 11.8, dwm.exe 6.5, SearchIndexer.exe 5.4 |
| python | 1 | dictation-short | after | 100.0 | System 8.6, dwm.exe 1.8, claude.exe 1.4, codex.exe 0.8, Aura.App.exe 0.8 |
| python | 1 | dictation-short | before | 100.0 | rustc.exe 75.1, rustc.exe 14.2, esrv_svc.exe 10.5, System 7.0, rustc.exe 5.2 |
| python | 1 | dictation-short | after | 74.3 | asr_bench.exe 17.0, pythonw.exe 10.6, System 7.7, rustc.exe 4.4, rustc.exe 3.5 |
| python | 1 | foreground | before | 81.0 | asr_bench.exe 19.2, pythonw.exe 11.2, System 7.2, rustc.exe 6.2, codex.exe 5.0 |
| python | 1 | foreground | after | 60.6 | pythonw.exe 13.0, rustc.exe 6.4, System 5.1, rustc.exe 4.5, codex.exe 2.4 |
| python | 1 | unload | before | 52.7 | pythonw.exe 17.1, System 11.4, python.exe 5.2, rustc.exe 3.7, rustc.exe 1.4 |
| python | 1 | unload | after | 87.7 | python.exe 17.4, pythonw.exe 14.6, System 5.5, cl.exe 4.8, cl.exe 4.3 |
| python | 1 | read | before | 100.0 | System 6.3, SearchIndexer.exe 3.7, Aura.Service.exe 2.0, dwm.exe 1.0, Aura.App.exe 0.7 |

## Errors and notes

- python r1 dictation_short_external_s: nothing pasted
- python r1 dictation_short_external_s: nothing pasted
- python r1 foreground_slowdown_dictation_pct: no verified dictation or no idle baseline
- app=python, round=1, session=cold, killed=['pythonw.exe:799584', 'pythonw.exe:798972', 'pythonw.exe:798936', 'pythonw.exe:798944']
- app=python, round=1, session=warm, error=warm session: error('unpack_from requires a buffer of at least 17212520 bytes for unpacking 4 bytes at offset 17212516 (actual buffer size is 4194304)'), tb=ong", sc.LONG_TEXT)
  File "%USERPROFILE%\Documents\Projects\Yappr-claude-work-loop\tools\bench\scenarios.py", line 309, in read_aloud
    hwnd = winsys.find_window(READ_TITLE, tp.pid)
           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "%USERPROFILE%\Documents\Projects\Yappr-claude-work-loop\tools\bench\winsys.py", line 204, in find_window
    pids = descendants(snapshot(), pid) if pid is not None else None
                       ^^^^^^^^^^
  File "%USERPROFILE%\Documents\Projects\Yappr-claude-work-loop\tools\bench\winsys.py", line 60, in snapshot
    nxt = struct.unpack_from("<I", raw, off)[0]
          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
struct.error: unpack_from requires a buffer of at least 17212520 bytes for unpacking 4 bytes at offset 17212516 (actual buffer size is 4194304)

- app=python, round=1, session=warm, unexpected_dictations=0, unexpected_hotkey_starts=0, dictations_driven=3
- app=python, round=1, session=warm, killed=['pythonw.exe:801428', 'pythonw.exe:804104', 'pythonw.exe:805796', 'pythonw.exe:783828'], errors_in_log=0
