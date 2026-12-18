# Yappr benchmark

- Run: 2026-12-18 03:19:31, rounds: 4, order: python1 rust1 rust2 python2 python3 rust3 rust4 python4
- Apps: python = python %USERPROFILE%\Documents\Projects\Yappr-claude-baseline @ f8eef60; rust = rust %USERPROFILE%\AppData\Local\Temp\claude\48bf43ee6d78f00c\19a4cd32-40b4-45ac-9947-94626051dc62\scratchpad\bin\yappr.exe
- Machine: {'logical_cpus': 16}
- Settings: cleanup=off, stt_idle_unload_min=0.5, meeting=call@8.0x, test chord alt+shift, fake LLM on 127.0.0.1, auto_update off

| metric | unit | python median (p95) [n, flagged, warm-up, errors] | rust median (p95) [n, flagged, warm-up, errors] | rust / python (median) |
|---|---|---|---|---|
| cold_start_s | s | 0.914 (0.998) [4, 1, 0, 0] | 1.21 (1.23) [4, 4, 0, 0] | 1.32x |
| warm_start_s | s | 0.750 (0.953) [4, 4, 0, 0] | 1.12 (1.18) [4, 0, 0, 0] | 1.50x |
| voice_load_s | s | 1.60 (2.09) [8, 5, 0, 0] | 1.75 (2.55) [8, 4, 0, 0] | 1.09x |
| mem_idle_voice_ready_ws_mb | MB | 279 (280) [3, 0, 0, 1] | 196 (197) [4, 1, 0, 0] | 0.70x |
| mem_idle_voice_ready_private_mb | MB | 252 (252) [3, 0, 0, 1] | 192 (193) [4, 1, 0, 0] | 0.76x |
| mem_idle_after_dictation_ws_mb | MB | 933 (952) [4, 0, 0, 0] | 849 (856) [4, 2, 0, 0] | 0.91x |
| mem_idle_after_dictation_private_mb | MB | 965 (965) [4, 0, 0, 0] | 855 (856) [4, 2, 0, 0] | 0.89x |
| mem_idle_after_unload_ws_mb | MB | 284 (298) [3, 1, 0, 1] | 193 (195) [2, 0, 0, 2] | 0.68x |
| mem_idle_after_unload_private_mb | MB | 311 (312) [3, 1, 0, 1] | 201 (202) [2, 0, 0, 2] | 0.65x |
| cpu_idle_pct_core | % of one core | 0.781 (0.969) [3, 0, 0, 1] | 0.052 (0.096) [4, 1, 0, 0] | 0.07x |
| cpu_idle_pct_machine | % of machine | 0.049 (0.060) [3, 0, 0, 1] | 0.003 (0.006) [4, 1, 0, 0] | 0.07x |
| cpu_s_after_release_dictation30 | CPU s (release to paste+0.5s) | 0.039 (0.293) [16, 0, 0, 0] | 0.008 (0.021) [14, 0, 0, 2] | 0.20x |
| cpu_s_after_release_fg30 | CPU s (release to paste+0.5s) | 0.016 (2.17) [4, 0, 0, 0] | 0.016 (0.016) [3, 0, 1, 0] | 1.00x |
| cpu_s_after_release_short | CPU s (release to paste+0.5s) | 0.531 (0.672) [11, 0, 5, 0] | 0.516 (0.550) [9, 0, 7, 0] | 0.97x |
| cpu_s_dictation_dictation30 | CPU s (press to paste+0.5s) | 4.33 (4.96) [16, 0, 0, 0] | 3.15 (3.75) [14, 0, 0, 2] | 0.73x |
| cpu_s_dictation_fg30 | CPU s (press to paste+0.5s) | 3.66 (4.22) [4, 0, 0, 0] | 2.92 (2.96) [3, 0, 1, 0] | 0.80x |
| cpu_s_dictation_short | CPU s (press to paste+0.5s) | 0.984 (1.21) [11, 0, 5, 0] | 0.578 (0.803) [9, 0, 7, 0] | 0.59x |
| cpu_s_meeting_stop_to_notes | CPU s (stop to notes) | 11.7 (13.5) [4, 1, 0, 0] | 14.3 (14.7) [4, 0, 0, 0] | 1.22x |
| cpu_s_meeting_total | CPU s (start to notes) | 13.0 (15.2) [4, 1, 0, 0] | 14.8 (15.1) [4, 0, 0, 0] | 1.14x |
| cpu_s_read_long | CPU s | 46.1 (54.5) [4, 1, 0, 0] | 14.3 (14.5) [4, 0, 0, 0] | 0.31x |
| cpu_s_read_short | CPU s | 11.3 (16.7) [4, 1, 0, 0] | 3.44 (3.85) [4, 0, 0, 0] | 0.31x |
| dictation_dictation30_external_s | s | 0.111 (0.978) [16, 0, 0, 0] | 0.056 (0.974) [14, 0, 0, 2] | 0.50x |
| dictation_dictation30_internal_ready_s | s | 0.000 (0.128) [16, 0, 0, 0] | 0.000 (0.003) [14, 0, 0, 2] | – |
| dictation_fg30_external_s | s | 0.133 (1.30) [4, 0, 0, 0] | 0.059 (0.072) [3, 0, 1, 0] | 0.44x |
| dictation_fg30_internal_ready_s | s | 0.000 (1.13) [4, 0, 0, 0] | 0.000 (0.000) [3, 0, 1, 0] | – |
| dictation_short_external_s | s | 0.234 (0.284) [11, 0, 5, 0] | 0.211 (0.683) [9, 0, 7, 0] | 0.90x |
| dictation_short_internal_ready_s | s | 0.190 (0.220) [11, 0, 5, 0] | 0.170 (0.202) [9, 0, 7, 0] | 0.89x |
| foreground_bench_unit_idle_s | s | 0.031 (0.032) [4, 0, 0, 0] | 0.031 (0.037) [4, 1, 0, 0] | 0.99x |
| foreground_slowdown_dictation_pct | % | 6.01 (6.47) [4, 0, 0, 0] | 1.35 (16.8) [4, 1, 0, 0] | 0.22x |
| foreground_slowdown_meeting_notes_pct | % | 25.1 (35.3) [4, 1, 0, 0] | 22.6 (52.4) [4, 0, 0, 0] | 0.90x |
| meeting_stop_to_notes_s | s | 5.66 (6.54) [4, 1, 0, 0] | 7.68 (7.97) [4, 0, 0, 0] | 1.36x |
| mem_peak_dictation_dictation30_private_mb | MB | 1073 (1077) [16, 0, 0, 0] | 964 (967) [14, 0, 0, 2] | 0.90x |
| mem_peak_dictation_dictation30_ws_mb | MB | 1017 (1062) [16, 0, 0, 0] | 895 (958) [14, 0, 0, 2] | 0.88x |
| mem_peak_dictation_fg30_private_mb | MB | 1074 (1078) [4, 0, 0, 0] | 965 (965) [3, 0, 1, 0] | 0.90x |
| mem_peak_dictation_fg30_ws_mb | MB | 999 (1060) [4, 0, 0, 0] | 951 (958) [3, 0, 1, 0] | 0.95x |
| mem_peak_dictation_short_private_mb | MB | 982 (988) [11, 0, 5, 0] | 873 (876) [9, 0, 7, 0] | 0.89x |
| mem_peak_dictation_short_ws_mb | MB | 963 (971) [11, 0, 5, 0] | 863 (868) [9, 0, 7, 0] | 0.90x |
| mem_peak_meeting_private_mb | MB | 1499 (1501) [4, 1, 0, 0] | 1105 (1111) [4, 0, 0, 0] | 0.74x |
| mem_peak_meeting_recording_ws_mb | MB | 459 (490) [4, 1, 0, 0] | 336 (652) [4, 0, 0, 0] | 0.73x |
| mem_peak_meeting_ws_mb | MB | 1152 (1192) [4, 1, 0, 0] | 982 (1014) [4, 0, 0, 0] | 0.85x |
| mem_peak_read_long_private_mb | MB | 781 (784) [4, 1, 0, 0] | 415 (794) [4, 0, 0, 0] | 0.53x |
| mem_peak_read_long_ws_mb | MB | 458 (490) [4, 1, 0, 0] | 337 (642) [4, 0, 0, 0] | 0.73x |
| mem_peak_read_short_private_mb | MB | 382 (386) [4, 1, 0, 0] | 276 (784) [4, 0, 0, 0] | 0.72x |
| mem_peak_read_short_ws_mb | MB | 320 (350) [4, 1, 0, 0] | 240 (628) [4, 0, 0, 0] | 0.75x |
| read_long_first_audio_log_s | s | 0.664 (1.74) [4, 1, 0, 0] | 0.606 (0.641) [3, 0, 0, 1] | 0.91x |
| read_long_first_sound_loopback_s | s | 0.985 (2.02) [4, 1, 0, 0] | 0.876 (0.917) [3, 0, 0, 1] | 0.89x |
| read_pause_latency_s | s | 0.246 (1.29) [4, 1, 0, 0] | 0.253 (0.257) [3, 0, 0, 0] | 1.03x |
| read_resume_latency_s | s | 0.223 (1.26) [4, 1, 0, 0] | 0.240 (0.240) [3, 0, 0, 0] | 1.07x |
| read_short_first_audio_log_s | s | 0.789 (2.42) [4, 1, 0, 0] | 0.569 (0.836) [3, 0, 0, 1] | 0.72x |
| read_short_first_sound_loopback_s | s | 0.933 (1.84) [4, 1, 0, 0] | 0.480 (0.537) [3, 0, 0, 1] | 0.51x |
| read_stop_latency_s | s | – [0, 0, 0, 4] | – [0, 0, 0, 4] | – |

## Machine load around each measurement

| app | round | phase | when | total CPU % | top other processes (% of machine) |
|---|---|---|---|---|---|
| python | 1 | cold-start | before | 18.5 | Aura.Service.exe 11.3, System 2.9, WmiPrvSE.exe 1.2, svchost.exe 0.9, svchost.exe 0.7 |
| python | 1 | cold-start | after | 26.0 | Aura.Service.exe 12.1, System 5.3, SearchIndexer.exe 2.0, SpotifyLauncher.exe 1.6, NahimicSvc64.exe 1.3 |
| python | 1 | idle | before | 20.3 | Aura.Service.exe 8.3, System 7.8, svchost.exe 1.1, dwm.exe 0.5, Memory Compression 0.2 |
| python | 1 | idle | after | 30.9 | Aura.Service.exe 14.2, System 6.6, codex.exe 2.0, SpotifyLauncher.exe 1.9, svchost.exe 1.2 |
| python | 1 | warm-start | before | 24.6 | Aura.Service.exe 12.9, System 3.0, SearchIndexer.exe 3.0, svchost.exe 1.7, ipf_helper.exe 1.6 |
| python | 1 | warm-start | after | 26.5 | Aura.Service.exe 12.2, SearchIndexer.exe 4.9, System 3.2, svchost.exe 1.0, dwm.exe 1.0 |
| python | 1 | dictation-short | before | 23.1 | Aura.Service.exe 13.6, System 3.8, dwm.exe 1.6, python.exe 0.5, memurai.exe 0.3 |
| python | 1 | dictation-short | after | 20.5 | Aura.Service.exe 11.6, System 4.0, PlayerLocationCheckService.exe 1.7, lsass.exe 0.9, SpotifyLauncher.exe 0.6 |
| python | 1 | dictation-short | before | 22.1 | Aura.Service.exe 11.5, System 6.5, UnifiedSDK.Service.exe 0.5, NVDisplay.Container.exe 0.5, svchost.exe 0.3 |
| python | 1 | dictation-short | after | 31.9 | Aura.Service.exe 12.6, System 9.1, SearchIndexer.exe 4.6, svchost.exe 1.6, Memory Compression 1.6 |
| python | 1 | dictation-short | before | 20.3 | Aura.Service.exe 10.7, System 8.3, NVDisplay.Container.exe 0.3, svchost.exe 0.2, dwm.exe 0.2 |
| python | 1 | dictation-short | after | 33.0 | Aura.Service.exe 10.3, System 8.8, WmiPrvSE.exe 6.4, esrv_svc.exe 0.5, svchost.exe 0.4 |
| python | 1 | dictation-short | before | 20.0 | Aura.Service.exe 12.2, System 3.0, WmiPrvSE.exe 1.4, esrv_svc.exe 1.0, svchost.exe 0.6 |
| python | 1 | dictation-short | after | 24.4 | Aura.Service.exe 12.5, System 3.4, codex.exe 2.1, svchost.exe 2.1, WmiPrvSE.exe 1.0 |
| python | 1 | dictation-dictation30 | before | 24.6 | Aura.Service.exe 12.8, svchost.exe 6.3, System 2.7, SpotifyLauncher.exe 1.6, esrv_svc.exe 1.1 |
| python | 1 | dictation-dictation30 | after | 32.6 | Aura.Service.exe 11.0, svchost.exe 6.6, System 3.7, esrv_svc.exe 1.1, T3 Code (Beta).exe 0.5 |
| python | 1 | dictation-dictation30 | before | 18.5 | Aura.Service.exe 11.0, System 6.1, dwm.exe 0.2, WmiPrvSE.exe 0.2, ipfsvc.exe 0.1 |
| python | 1 | dictation-dictation30 | after | 18.8 | Aura.Service.exe 11.6, System 3.6, SpotifyLauncher.exe 0.8, dwm.exe 0.3, svchost.exe 0.2 |
| python | 1 | dictation-dictation30 | before | 17.5 | Aura.Service.exe 11.1, System 3.5, WmiPrvSE.exe 1.1, T3 Code (Beta).exe 0.3, NVDisplay.Container.exe 0.2 |
| python | 1 | dictation-dictation30 | after | 26.9 | Aura.Service.exe 12.5, System 3.6, SpotifyLauncher.exe 2.3, SearchIndexer.exe 1.8, svchost.exe 1.7 |
| python | 1 | dictation-dictation30 | before | 22.2 | Aura.Service.exe 12.4, System 3.9, esrv_svc.exe 1.6, svchost.exe 0.5, memurai.exe 0.5 |
| python | 1 | dictation-dictation30 | after | 39.7 | Aura.Service.exe 12.4, System 11.9, esrv_svc.exe 2.5, cargo.exe 0.4, T3 Code (Beta).exe 0.4 |
| python | 1 | foreground | before | 24.3 | Aura.Service.exe 12.4, System 3.2, SpotifyLauncher.exe 1.7, WmiPrvSE.exe 1.1, Memory Compression 0.9 |
| python | 1 | foreground | after | 20.4 | Aura.Service.exe 12.3, System 3.5, python.exe 0.6, dwm.exe 0.5, pythonw.exe 0.2 |
| python | 1 | unload | before | 24.1 | Aura.Service.exe 11.2, System 3.3, NahimicSvc64.exe 2.2, SpotifyLauncher.exe 2.1, dwm.exe 2.1 |
| python | 1 | unload | after | 24.7 | Aura.Service.exe 12.5, System 6.3, SpotifyLauncher.exe 2.4, esrv_svc.exe 1.4, WmiPrvSE.exe 0.5 |
| python | 1 | read | before | 19.0 | Aura.Service.exe 11.8, System 2.5, SearchIndexer.exe 1.6, esrv_svc.exe 1.5, SearchProtocolHost.exe 1.2 |
| python | 1 | read | after | 36.8 | Aura.Service.exe 15.2, System 8.9, WmiPrvSE.exe 2.0, esrv_svc.exe 1.7, SpotifyLauncher.exe 1.1 |
| python | 1 | meeting | before | 23.5 | Aura.Service.exe 13.8, System 3.0, esrv_svc.exe 1.7, OneDrive.Sync.Service.exe 0.7, svchost.exe 0.4 |
| python | 1 | meeting | after | 56.4 | Aura.Service.exe 12.4, System 11.2, esrv_svc.exe 7.6, rustc.exe 7.3, rustc.exe 6.6 |
| rust | 1 | cold-start | before | 23.1 | Aura.Service.exe 13.2, System 3.7, svchost.exe 1.3, svchost.exe 0.3, esrv_svc.exe 0.3 |
| rust | 1 | cold-start | after | 28.5 | Aura.Service.exe 11.7, System 2.7, SpotifyLauncher.exe 2.4, esrv_svc.exe 2.0, ipf_helper.exe 1.6 |
| rust | 1 | idle | before | 42.9 | Aura.Service.exe 14.3, clippy-driver.exe 6.7, esrv_svc.exe 6.2, System 6.2, svchost.exe 1.0 |
| rust | 1 | idle | after | 17.6 | Aura.Service.exe 11.8, System 3.6, svchost.exe 0.4, NVDisplay.Container.exe 0.2, svchost.exe 0.1 |
| rust | 1 | warm-start | before | 22.1 | Aura.Service.exe 12.1, System 3.0, SearchIndexer.exe 1.7, svchost.exe 1.2, WmiPrvSE.exe 1.1 |
| rust | 1 | warm-start | after | 23.3 | Aura.Service.exe 12.7, System 2.9, SearchIndexer.exe 2.8, svchost.exe 1.4, SearchProtocolHost.exe 1.1 |
| rust | 1 | dictation-short | before | 20.5 | Aura.Service.exe 12.3, System 2.9, SearchIndexer.exe 2.1, SearchProtocolHost.exe 1.3, dwm.exe 0.6 |
| rust | 1 | dictation-short | after | 21.7 | Aura.Service.exe 11.7, System 3.0, ipf_helper.exe 2.0, python.exe 0.7, pythonw.exe 0.4 |
| rust | 1 | dictation-short | before | 50.8 | Aura.Service.exe 18.0, esrv_svc.exe 8.7, System 5.2, SpotifyLauncher.exe 3.3, SearchIndexer.exe 2.2 |
| rust | 1 | dictation-short | after | 54.2 | Aura.Service.exe 17.4, esrv_svc.exe 6.2, powershell.exe 6.2, System 6.0, Memory Compression 3.6 |
| rust | 1 | dictation-short | before | 35.2 | Aura.Service.exe 16.2, System 7.2, svchost.exe 6.4, SearchIndexer.exe 1.9, svchost.exe 1.4 |
| rust | 1 | dictation-short | after | 41.3 | Aura.Service.exe 12.8, System 11.9, svchost.exe 2.6, ipf_helper.exe 1.4, svchost.exe 0.3 |
| rust | 1 | dictation-short | before | 21.5 | Aura.Service.exe 12.4, System 3.3, taskhostw.exe 2.1, svchost.exe 0.5, dwm.exe 0.3 |
| rust | 1 | dictation-short | after | 29.4 | Aura.Service.exe 12.7, SearchIndexer.exe 5.2, System 3.4, msedgewebview2.exe 0.5, dwm.exe 0.3 |
| rust | 1 | dictation-dictation30 | before | 22.6 | Aura.Service.exe 12.2, SearchIndexer.exe 4.7, System 2.8, SpotifyLauncher.exe 1.2, WmiPrvSE.exe 0.5 |
| rust | 1 | dictation-dictation30 | after | 17.9 | Aura.Service.exe 9.7, System 2.8, codex.exe 0.4, WmiPrvSE.exe 0.4, explorer.exe 0.2 |
| rust | 1 | dictation-dictation30 | before | 23.6 | Aura.Service.exe 12.4, System 3.1, SpotifyLauncher.exe 2.5, memurai.exe 0.6, python.exe 0.4 |
| rust | 1 | dictation-dictation30 | after | 25.0 | Aura.Service.exe 16.2, System 3.8, WmiPrvSE.exe 1.1, claude.exe 0.3, svchost.exe 0.2 |
| rust | 1 | dictation-dictation30 | before | 24.7 | Aura.Service.exe 15.4, System 3.3, svchost.exe 0.3, T3 Code (Beta).exe 0.3, SearchIndexer.exe 0.3 |
| rust | 1 | dictation-dictation30 | after | 49.5 | rustc.exe 14.3, System 13.0, rustc.exe 11.1, Aura.Service.exe 9.1, ipf_helper.exe 0.9 |
| rust | 1 | dictation-dictation30 | before | 19.9 | Aura.Service.exe 9.6, System 3.6, SpotifyLauncher.exe 1.8, svchost.exe 0.5, svchost.exe 0.2 |
| rust | 1 | dictation-dictation30 | after | 41.0 | Aura.Service.exe 12.3, rustc.exe 6.6, rustc.exe 6.3, SearchIndexer.exe 4.5, System 4.0 |
| rust | 1 | foreground | before | 31.1 | Aura.Service.exe 13.0, powershell.exe 6.7, SearchIndexer.exe 3.9, System 3.0, SpotifyLauncher.exe 1.5 |
| rust | 1 | foreground | after | 43.8 | Aura.Service.exe 12.1, System 11.4, python.exe 5.5, svchost.exe 5.1, dwm.exe 2.3 |
| rust | 1 | unload | before | 24.3 | Aura.Service.exe 11.3, System 5.5, svchost.exe 2.4, SearchIndexer.exe 1.1, Memory Compression 0.7 |
| rust | 1 | unload | after | 29.9 | Aura.Service.exe 10.4, svchost.exe 8.9, System 3.8, svchost.exe 2.4, svchost.exe 0.4 |
| rust | 1 | read | before | 23.6 | Aura.Service.exe 12.4, svchost.exe 6.2, System 3.3, WmiPrvSE.exe 0.2, T3 Code (Beta).exe 0.2 |
| rust | 1 | read | after | 25.3 | Aura.Service.exe 12.7, System 7.2, codex.exe 1.6, dwm.exe 0.4, svchost.exe 0.3 |
| rust | 1 | meeting | before | 21.3 | Aura.Service.exe 13.2, System 5.6, codex.exe 0.2, svchost.exe 0.1, svchost.exe 0.1 |
| rust | 1 | meeting | after | 31.4 | Aura.Service.exe 13.0, svchost.exe 5.1, System 4.2, SearchIndexer.exe 1.8, python.exe 1.5 |
| rust | 2 | cold-start | before | 17.4 | Aura.Service.exe 11.1, System 3.1, SpotifyLauncher.exe 1.6, svchost.exe 0.2, WUDFHost.exe 0.2 |
| rust | 2 | cold-start | after | 29.6 | Aura.Service.exe 12.7, svchost.exe 5.2, System 4.0, WmiPrvSE.exe 1.6, dwm.exe 0.2 |
| rust | 2 | idle | before | 24.5 | Aura.Service.exe 11.8, System 4.1, SearchIndexer.exe 2.8, ipf_helper.exe 2.1, SearchProtocolHost.exe 1.1 |
| rust | 2 | idle | after | 25.8 | Aura.Service.exe 12.3, System 2.9, SearchIndexer.exe 2.4, SpotifyLauncher.exe 1.8, SearchProtocolHost.exe 1.4 |
| rust | 2 | warm-start | before | 18.8 | Aura.Service.exe 10.8, System 4.0, svchost.exe 0.3, pythonw.exe 0.3, codex.exe 0.3 |
| rust | 2 | warm-start | after | 23.6 | Aura.Service.exe 13.6, System 3.5, WmiPrvSE.exe 1.1, memurai.exe 0.4, dwm.exe 0.4 |
| rust | 2 | dictation-short | before | 21.7 | Aura.Service.exe 12.1, System 3.4, dwm.exe 1.7, SearchIndexer.exe 1.3, SearchProtocolHost.exe 0.8 |
| rust | 2 | dictation-short | after | 28.1 | Aura.Service.exe 12.5, System 3.9, SearchIndexer.exe 2.3, SpotifyLauncher.exe 1.9, SearchProtocolHost.exe 1.5 |
| rust | 2 | dictation-short | before | 19.3 | Aura.Service.exe 10.4, System 4.1, codex.exe 2.0, SpotifyLauncher.exe 1.4, OneDrive.Sync.Service.exe 0.4 |
| rust | 2 | dictation-short | after | 29.2 | Aura.Service.exe 16.3, powershell.exe 3.1, System 2.4, SearchIndexer.exe 1.7, WmiPrvSE.exe 1.4 |
| rust | 2 | dictation-short | before | 22.6 | Aura.Service.exe 11.4, rustc.exe 6.5, System 2.8, WmiPrvSE.exe 0.7, dwm.exe 0.2 |
| rust | 2 | dictation-short | after | 54.8 | rustc.exe 26.7, Aura.Service.exe 12.7, System 9.9, Memory Compression 1.7, GoogleDriveFS.exe 1.2 |
| rust | 2 | dictation-short | before | 34.7 | Aura.Service.exe 13.3, System 7.3, python.exe 4.2, SearchIndexer.exe 4.0, SearchProtocolHost.exe 1.6 |
| rust | 2 | dictation-short | after | 41.3 | System 14.0, Aura.Service.exe 10.7, SpotifyLauncher.exe 2.7, WmiPrvSE.exe 1.5, codex.exe 0.9 |
| rust | 2 | dictation-dictation30 | before | 19.8 | System 18.9, Memory Compression 4.5, yappr.exe 2.4, Aura.Service.exe 1.9, WmiPrvSE.exe 1.5 |
| rust | 2 | dictation-dictation30 | after | 24.5 | Aura.Service.exe 12.8, System 8.5, Memory Compression 0.9, memurai.exe 0.3, ipfsvc.exe 0.3 |
| rust | 2 | dictation-dictation30 | before | 20.7 | Aura.Service.exe 10.9, System 5.8, Memory Compression 0.3, dwm.exe 0.2, svchost.exe 0.1 |
| rust | 2 | dictation-dictation30 | after | 30.5 | Aura.Service.exe 14.3, System 3.5, python.exe 2.7, GoogleDriveFS.exe 1.7, svchost.exe 1.4 |
| rust | 2 | dictation-dictation30 | before | 24.7 | Aura.Service.exe 9.4, System 7.9, svchost.exe 1.9, SpotifyLauncher.exe 1.6, SearchIndexer.exe 0.8 |
| rust | 2 | dictation-dictation30 | after | 25.8 | Aura.Service.exe 12.2, System 6.4, SpotifyLauncher.exe 2.3, svchost.exe 1.2, Memory Compression 0.9 |
| rust | 2 | dictation-dictation30 | before | 18.8 | System 11.9, Aura.Service.exe 4.9, yappr.exe 2.1, svchost.exe 1.1, svchost.exe 0.4 |
| rust | 2 | dictation-dictation30 | after | 35.9 | Aura.Service.exe 14.1, System 7.3, python.exe 7.2, svchost.exe 4.9, SearchIndexer.exe 2.5 |
| rust | 2 | foreground | before | 21.4 | Aura.Service.exe 8.7, System 5.5, python.exe 3.0, SpotifyLauncher.exe 2.0, svchost.exe 1.2 |
| rust | 2 | foreground | after | 33.3 | System 10.6, Aura.Service.exe 10.0, dwm.exe 2.9, python.exe 2.5, svchost.exe 1.3 |
| rust | 2 | unload | before | 22.5 | Aura.Service.exe 11.3, SearchIndexer.exe 3.2, System 2.5, WmiPrvSE.exe 1.0, dwm.exe 0.5 |
| rust | 2 | unload | after | 24.4 | Aura.Service.exe 10.8, System 3.4, codex.exe 1.7, SpotifyLauncher.exe 0.9, WmiPrvSE.exe 0.8 |
| rust | 2 | read | before | 20.4 | Aura.Service.exe 11.9, System 3.5, yappr.exe 2.3, Memory Compression 0.8, SpotifyLauncher.exe 0.6 |
| rust | 2 | read | after | 24.1 | Aura.Service.exe 12.1, System 8.8, dwm.exe 2.7, NahimicSvc64.exe 1.4, explorer.exe 0.5 |
| rust | 2 | meeting | before | 24.7 | Aura.Service.exe 12.6, System 6.0, SpotifyLauncher.exe 1.4, SearchIndexer.exe 0.8, Memory Compression 0.6 |
| rust | 2 | meeting | after | 38.3 | Aura.Service.exe 18.1, System 3.7, SpotifyLauncher.exe 2.1, T3 Code (Beta).exe 0.4, svchost.exe 0.3 |
| python | 2 | cold-start | before | 22.9 | Aura.Service.exe 13.0, svchost.exe 3.6, System 3.6, WmiPrvSE.exe 1.0, svchost.exe 0.6 |
| python | 2 | cold-start | after | 24.6 | Aura.Service.exe 12.3, System 3.8, SpotifyLauncher.exe 1.4, NahimicSvc64.exe 1.0, pythonw.exe 0.5 |
| python | 2 | idle | before | 24.8 | Aura.Service.exe 11.3, SearchIndexer.exe 5.0, System 3.3, python.exe 0.6, msedgewebview2.exe 0.3 |
| python | 2 | idle | after | 36.8 | Aura.Service.exe 11.2, SDXHelper.exe 9.7, System 3.5, SearchIndexer.exe 2.7, powershell.exe 1.2 |
| python | 2 | warm-start | before | 24.6 | Aura.Service.exe 11.0, System 7.0, PlayerLocationCheckService.exe 3.1, lsass.exe 2.4, T3 Code (Beta).exe 0.2 |
| python | 2 | warm-start | after | 25.6 | Aura.Service.exe 12.2, System 7.4, SpotifyLauncher.exe 1.6, NahimicSvc64.exe 0.7, pythonw.exe 0.3 |
| python | 2 | dictation-short | before | 20.8 | Aura.Service.exe 12.3, System 3.6, SearchIndexer.exe 1.6, svchost.exe 0.8, dwm.exe 0.4 |
| python | 2 | dictation-short | after | 20.3 | Aura.Service.exe 10.8, System 5.1, SpotifyLauncher.exe 2.1, UnifiedSDK.Service.exe 0.5, SearchIndexer.exe 0.3 |
| python | 2 | dictation-short | before | 23.8 | Aura.Service.exe 10.8, SearchIndexer.exe 4.6, System 3.4, ipf_helper.exe 1.2, T3 Code (Beta).exe 0.4 |
| python | 2 | dictation-short | after | 17.4 | Aura.Service.exe 10.4, System 3.2, svchost.exe 0.3, dwm.exe 0.3, WmiPrvSE.exe 0.3 |
| python | 2 | dictation-short | before | 23.1 | Aura.Service.exe 12.1, System 2.9, SearchIndexer.exe 2.1, ipf_helper.exe 1.9, SearchProtocolHost.exe 1.5 |
| python | 2 | dictation-short | after | 16.6 | Aura.Service.exe 9.8, System 3.1, SearchIndexer.exe 0.4, dwm.exe 0.3, svchost.exe 0.2 |
| python | 2 | dictation-short | before | 16.4 | Aura.Service.exe 11.1, System 2.8, SpotifyLauncher.exe 0.8, msedgewebview2.exe 0.2, WmiPrvSE.exe 0.2 |
| python | 2 | dictation-short | after | 27.4 | Aura.Service.exe 11.9, System 8.4, WmiPrvSE.exe 0.8, svchost.exe 0.4, SearchIndexer.exe 0.4 |
| python | 2 | dictation-dictation30 | before | 18.9 | Aura.Service.exe 11.5, System 3.1, WmiPrvSE.exe 1.1, codex.exe 0.5, dwm.exe 0.3 |
| python | 2 | dictation-dictation30 | after | 23.6 | Aura.Service.exe 12.0, System 3.8, ipf_helper.exe 1.8, SpotifyLauncher.exe 1.8, SearchIndexer.exe 1.4 |
| python | 2 | dictation-dictation30 | before | 19.2 | Aura.Service.exe 12.2, System 3.3, SurSvc.exe 0.9, T3 Code (Beta).exe 0.4, dwm.exe 0.2 |
| python | 2 | dictation-dictation30 | after | 26.4 | Aura.Service.exe 10.2, System 9.1, powershell.exe 2.7, esrv_svc.exe 0.9, WmiPrvSE.exe 0.3 |
| python | 2 | dictation-dictation30 | before | 19.2 | Aura.Service.exe 9.3, System 5.3, esrv_svc.exe 0.9, SearchIndexer.exe 0.8, memurai.exe 0.3 |
| python | 2 | dictation-dictation30 | after | 27.5 | Aura.Service.exe 11.7, WmiPrvSE.exe 6.9, System 5.1, esrv_svc.exe 1.8, SearchIndexer.exe 0.8 |
| python | 2 | dictation-dictation30 | before | 21.6 | Aura.Service.exe 11.1, System 4.6, SearchIndexer.exe 3.5, svchost.exe 0.3, LEDKeeper2.exe 0.3 |
| python | 2 | dictation-dictation30 | after | 40.6 | Aura.Service.exe 13.5, System 6.7, esrv_svc.exe 6.2, SpotifyLauncher.exe 3.7, SearchProtocolHost.exe 2.3 |
| python | 2 | foreground | before | 16.4 | Aura.Service.exe 9.9, System 3.4, esrv_svc.exe 1.1, svchost.exe 0.3, T3 Code (Beta).exe 0.3 |
| python | 2 | foreground | after | 41.7 | Aura.Service.exe 14.1, esrv_svc.exe 5.9, System 5.2, powershell.exe 3.8, SearchIndexer.exe 2.3 |
| python | 2 | unload | before | 72.3 | System 15.8, Aura.Service.exe 8.6, esrv_svc.exe 6.8, rustc.exe 6.6, ipf_helper.exe 3.5 |
| python | 2 | unload | after | 72.0 | System 14.9, Aura.Service.exe 12.1, esrv_svc.exe 6.9, link.exe 6.6, rustc.exe 6.5 |
| python | 2 | read | before | 31.0 | WmiPrvSE.exe 3.9, System 2.8, OpenConsole.exe 0.6, OpenConsole.exe 0.5, ms-teams.exe 0.4 |
| python | 2 | read | after | 38.8 | Aura.Service.exe 17.9, svchost.exe 5.5, System 3.7, SearchIndexer.exe 2.0, dwm.exe 0.7 |
| python | 2 | meeting | before | 31.8 | Aura.Service.exe 12.4, System 3.8, svchost.exe 3.6, svchost.exe 2.7, SpotifyLauncher.exe 2.3 |
| python | 2 | meeting | after | 22.2 | Aura.Service.exe 12.4, System 4.8, SearchIndexer.exe 0.5, T3 Code (Beta).exe 0.3, svchost.exe 0.1 |
| python | 3 | cold-start | before | 19.0 | Aura.Service.exe 11.0, System 3.8, svchost.exe 1.9, WmiPrvSE.exe 1.1, Memory Compression 0.6 |
| python | 3 | cold-start | after | 22.3 | Aura.Service.exe 12.4, System 4.1, dwm.exe 1.1, NahimicSvc64.exe 0.9, Memory Compression 0.6 |
| python | 3 | idle | before | 22.9 | Aura.Service.exe 11.0, SearchIndexer.exe 5.2, System 3.1, ms-teams.exe 1.1, WmiPrvSE.exe 0.2 |
| python | 3 | idle | after | 25.4 | Aura.Service.exe 13.5, SearchIndexer.exe 3.4, System 3.2, SearchProtocolHost.exe 1.9, T3 Code (Beta).exe 0.3 |
| python | 3 | warm-start | before | 22.8 | Aura.Service.exe 12.2, System 3.7, WmiPrvSE.exe 1.4, svchost.exe 0.7, T3 Code (Beta).exe 0.6 |
| python | 3 | warm-start | after | 28.2 | Aura.Service.exe 12.1, System 3.1, PlayerLocationCheckService.exe 2.9, lsass.exe 0.9, claude.exe 0.8 |
| python | 3 | dictation-short | before | 21.8 | Aura.Service.exe 12.0, System 4.2, ipf_helper.exe 2.2, SearchIndexer.exe 1.6, dwm.exe 0.5 |
| python | 3 | dictation-short | after | 23.3 | Aura.Service.exe 11.6, System 3.9, svchost.exe 2.5, T3 Code (Beta).exe 0.7, T3 Code (Beta).exe 0.3 |
| python | 3 | dictation-short | before | 17.1 | Aura.Service.exe 11.8, System 3.2, WmiPrvSE.exe 0.4, svchost.exe 0.1, ipfsvc.exe 0.1 |
| python | 3 | dictation-short | after | 22.5 | Aura.Service.exe 12.3, System 3.0, SearchIndexer.exe 2.6, SearchProtocolHost.exe 2.0, WmiPrvSE.exe 1.1 |
| python | 3 | dictation-short | before | 15.7 | Aura.Service.exe 10.3, System 3.1, svchost.exe 0.5, services.exe 0.2, NVDisplay.Container.exe 0.2 |
| python | 3 | dictation-short | after | 16.3 | Aura.Service.exe 10.9, System 2.9, WmiPrvSE.exe 0.4, dwm.exe 0.3, explorer.exe 0.2 |
| python | 3 | dictation-short | before | 21.6 | Aura.Service.exe 11.4, System 5.8, ipf_helper.exe 2.1, SpotifyLauncher.exe 1.9, svchost.exe 0.2 |
| python | 3 | dictation-short | after | 22.2 | Aura.Service.exe 11.2, System 5.4, svchost.exe 2.7, dwm.exe 0.2, T3 Code (Beta).exe 0.2 |
| python | 3 | dictation-dictation30 | before | 23.0 | Aura.Service.exe 12.4, svchost.exe 3.6, System 3.3, WmiPrvSE.exe 1.0, SearchProtocolHost.exe 0.6 |
| python | 3 | dictation-dictation30 | after | 16.8 | Aura.Service.exe 10.4, System 3.1, T3 Code (Beta).exe 0.3, dwm.exe 0.2, NVDisplay.Container.exe 0.2 |
| python | 3 | dictation-dictation30 | before | 18.6 | Aura.Service.exe 10.9, System 3.9, ipf_helper.exe 2.0, T3 Code (Beta).exe 0.5, dwm.exe 0.2 |
| python | 3 | dictation-dictation30 | after | 20.1 | Aura.Service.exe 10.8, claude.exe 2.7, System 2.6, WmiPrvSE.exe 1.3, WmiPrvSE.exe 0.7 |
| python | 3 | dictation-dictation30 | before | 18.3 | Aura.Service.exe 10.5, System 2.8, SpotifyLauncher.exe 2.2, svchost.exe 0.6, svchost.exe 0.1 |
| python | 3 | dictation-dictation30 | after | 30.0 | Aura.Service.exe 12.7, System 6.0, SearchIndexer.exe 4.2, ipf_helper.exe 2.3, SearchProtocolHost.exe 1.5 |
| python | 3 | dictation-dictation30 | before | 21.5 | Aura.Service.exe 11.5, System 3.9, python.exe 0.4, memurai.exe 0.2, T3 Code (Beta).exe 0.2 |
| python | 3 | dictation-dictation30 | after | 23.0 | Aura.Service.exe 12.8, System 4.1, SearchIndexer.exe 2.2, SearchProtocolHost.exe 1.6, WmiPrvSE.exe 0.3 |
| python | 3 | foreground | before | 16.1 | Aura.Service.exe 10.4, System 2.9, WmiPrvSE.exe 0.9, svchost.exe 0.3, ipfsvc.exe 0.2 |
| python | 3 | foreground | after | 28.7 | Aura.Service.exe 12.2, OfficeC2RClient.exe 3.6, SearchIndexer.exe 3.5, System 3.2, SearchProtocolHost.exe 2.2 |
| python | 3 | unload | before | 17.5 | Aura.Service.exe 10.5, System 4.8, svchost.exe 0.2, Aura.App.exe 0.2, WUDFHost.exe 0.1 |
| python | 3 | unload | after | 27.9 | Aura.Service.exe 14.6, System 8.2, T3 Code (Beta).exe 0.4, WmiPrvSE.exe 0.3, memurai.exe 0.2 |
| python | 3 | read | before | 24.7 | Aura.Service.exe 12.7, System 8.3, SpotifyLauncher.exe 2.0, NVDisplay.Container.exe 0.2, svchost.exe 0.1 |
| python | 3 | read | after | 26.6 | Aura.Service.exe 11.1, svchost.exe 8.6, System 3.4, NVDisplay.Container.exe 1.5, dwm.exe 0.9 |
| python | 3 | meeting | before | 18.2 | Aura.Service.exe 10.6, ipf_helper.exe 3.0, System 2.5, T3 Code (Beta).exe 0.2, NgcIso.exe 0.2 |
| python | 3 | meeting | after | 16.0 | Aura.Service.exe 10.5, System 2.9, svchost.exe 0.1, svchost.exe 0.1, ipfsvc.exe 0.1 |
| rust | 3 | cold-start | before | 20.1 | Aura.Service.exe 12.8, svchost.exe 3.8, System 2.7, svchost.exe 0.2, spoolsv.exe 0.1 |
| rust | 3 | cold-start | after | 30.7 | svchost.exe 14.6, Aura.Service.exe 11.1, System 4.2, WmiPrvSE.exe 0.4, T3 Code (Beta).exe 0.3 |
| rust | 3 | idle | before | 15.7 | Aura.Service.exe 10.8, System 2.8, WmiPrvSE.exe 0.4, claude.exe 0.2, pythonw.exe 0.1 |
| rust | 3 | idle | after | 17.6 | Aura.Service.exe 10.6, System 2.7, ipf_helper.exe 1.9, T3 Code (Beta).exe 0.5, svchost.exe 0.2 |
| rust | 3 | warm-start | before | 23.4 | Aura.Service.exe 13.4, System 3.2, svchost.exe 1.4, memurai.exe 0.4, WmiPrvSE.exe 0.3 |
| rust | 3 | warm-start | after | 17.1 | Aura.Service.exe 10.5, System 3.2, DSAService.exe 0.7, svchost.exe 0.1, svchost.exe 0.1 |
| rust | 3 | dictation-short | before | 17.1 | Aura.Service.exe 11.6, System 3.3, svchost.exe 0.4, dwm.exe 0.3, ipfsvc.exe 0.2 |
| rust | 3 | dictation-short | after | 21.8 | Aura.Service.exe 11.8, System 4.8, ipf_helper.exe 2.0, Memory Compression 1.5, SearchIndexer.exe 0.2 |
| rust | 3 | dictation-short | before | 17.9 | Aura.Service.exe 10.2, System 2.6, ipf_helper.exe 2.1, svchost.exe 0.5, T3 Code (Beta).exe 0.5 |
| rust | 3 | dictation-short | after | 21.8 | Aura.Service.exe 11.5, SearchIndexer.exe 2.9, System 2.6, SearchProtocolHost.exe 1.4, WmiPrvSE.exe 1.0 |
| rust | 3 | dictation-short | before | 16.9 | Aura.Service.exe 11.3, System 3.1, T3 Code (Beta).exe 0.2, svchost.exe 0.1, ipfsvc.exe 0.1 |
| rust | 3 | dictation-short | after | 22.9 | Aura.Service.exe 12.4, System 3.6, svchost.exe 2.9, svchost.exe 0.2, dwm.exe 0.2 |
| rust | 3 | dictation-short | before | 19.2 | Aura.Service.exe 11.5, System 3.2, SpotifyLauncher.exe 2.2, ipfsvc.exe 0.2, NVDisplay.Container.exe 0.2 |
| rust | 3 | dictation-short | after | 20.2 | Aura.Service.exe 10.5, System 4.1, ipf_helper.exe 1.8, python.exe 0.5, dwm.exe 0.4 |
| rust | 3 | dictation-dictation30 | before | 20.1 | Aura.Service.exe 12.1, System 3.0, SpotifyLauncher.exe 2.0, WmiPrvSE.exe 0.3, msedgewebview2.exe 0.2 |
| rust | 3 | dictation-dictation30 | after | 22.9 | Aura.Service.exe 12.3, System 3.1, SearchIndexer.exe 2.1, SearchProtocolHost.exe 1.8, svchost.exe 0.8 |
| rust | 3 | dictation-dictation30 | before | 18.6 | Aura.Service.exe 10.8, System 3.4, dwm.exe 0.3, T3 Code (Beta).exe 0.3, Memory Compression 0.3 |
| rust | 3 | dictation-dictation30 | after | 25.0 | Aura.Service.exe 12.6, System 3.2, SearchIndexer.exe 2.7, SearchProtocolHost.exe 1.9, ipf_helper.exe 1.7 |
| rust | 3 | dictation-dictation30 | before | 21.8 | Aura.Service.exe 12.1, SearchIndexer.exe 3.3, System 2.8, SearchProtocolHost.exe 1.7, T3 Code (Beta).exe 0.5 |
| rust | 3 | dictation-dictation30 | after | 19.7 | Aura.Service.exe 11.6, System 3.5, SpotifyLauncher.exe 2.2, WmiPrvSE.exe 0.3, svchost.exe 0.2 |
| rust | 3 | dictation-dictation30 | before | 21.0 | Aura.Service.exe 12.1, System 2.5, SearchIndexer.exe 2.4, SearchProtocolHost.exe 1.8, svchost.exe 0.2 |
| rust | 3 | dictation-dictation30 | after | 16.0 | Aura.Service.exe 10.4, System 3.0, dwm.exe 0.3, pythonw.exe 0.2, T3 Code (Beta).exe 0.2 |
| rust | 3 | foreground | before | 16.9 | Aura.Service.exe 10.9, System 3.9, svchost.exe 0.2, NVDisplay.Container.exe 0.2, pythonw.exe 0.1 |
| rust | 3 | foreground | after | 25.2 | Aura.Service.exe 11.3, System 2.6, SpotifyLauncher.exe 2.5, ipf_helper.exe 2.4, SearchIndexer.exe 1.9 |
| rust | 3 | unload | before | 16.9 | Aura.Service.exe 10.1, System 3.3, T3 Code (Beta).exe 0.3, claude.exe 0.2, svchost.exe 0.1 |
| rust | 3 | unload | after | 24.8 | Aura.Service.exe 11.6, ipf_helper.exe 3.0, System 2.9, SpotifyLauncher.exe 2.2, svchost.exe 1.7 |
| rust | 3 | read | before | 20.8 | Aura.Service.exe 11.5, System 3.6, SearchIndexer.exe 2.2, SearchProtocolHost.exe 1.5, lsass.exe 0.3 |
| rust | 3 | read | after | 19.1 | Aura.Service.exe 11.1, System 3.1, ipf_helper.exe 1.9, svchost.exe 0.9, dwm.exe 0.4 |
| rust | 3 | meeting | before | 21.2 | Aura.Service.exe 10.9, System 2.9, SpotifyLauncher.exe 2.1, ipf_helper.exe 1.3, WmiPrvSE.exe 1.1 |
| rust | 3 | meeting | after | 15.9 | Aura.Service.exe 10.8, System 3.3, dwm.exe 0.6, WmiPrvSE.exe 0.4, pythonw.exe 0.1 |
| rust | 4 | cold-start | before | 14.9 | Aura.Service.exe 10.0, System 3.3, WmiPrvSE.exe 1.0, svchost.exe 0.1, ipfsvc.exe 0.1 |
| rust | 4 | cold-start | after | 25.9 | Aura.Service.exe 11.5, svchost.exe 9.3, System 4.0, dwm.exe 0.2, T3 Code (Beta).exe 0.2 |
| rust | 4 | idle | before | 20.6 | Aura.Service.exe 11.5, System 7.7, memurai.exe 0.2, NVDisplay.Container.exe 0.2, svchost.exe 0.1 |
| rust | 4 | idle | after | 26.7 | Aura.Service.exe 13.4, System 3.0, SearchIndexer.exe 2.6, SearchProtocolHost.exe 1.5, ipf_helper.exe 1.4 |
| rust | 4 | warm-start | before | 23.9 | Aura.Service.exe 13.2, System 3.6, WmiPrvSE.exe 1.2, memurai.exe 0.4, AdskLicensingService.exe 0.4 |
| rust | 4 | warm-start | after | 23.2 | Aura.Service.exe 12.2, SpotifyLauncher.exe 3.7, System 3.5, svchost.exe 0.3, memurai.exe 0.2 |
| rust | 4 | dictation-short | before | 18.6 | Aura.Service.exe 12.4, System 3.3, dwm.exe 1.2, Memory Compression 0.6, svchost.exe 0.1 |
| rust | 4 | dictation-short | after | 32.3 | msedgewebview2.exe 12.6, Aura.Service.exe 7.2, System 4.6, ipf_helper.exe 2.0, SearchIndexer.exe 1.1 |
| rust | 4 | dictation-short | before | 18.0 | Aura.Service.exe 11.2, System 5.2, svchost.exe 0.4, T3 Code (Beta).exe 0.2, dwm.exe 0.1 |
| rust | 4 | dictation-short | after | 22.8 | Aura.Service.exe 13.0, System 3.4, SpotifyLauncher.exe 1.5, svchost.exe 0.5, dwm.exe 0.4 |
| rust | 4 | dictation-short | before | 22.3 | Aura.Service.exe 10.8, System 3.1, SearchIndexer.exe 1.3, SearchProtocolHost.exe 1.1, WmiPrvSE.exe 1.0 |
| rust | 4 | dictation-short | after | 30.2 | Aura.Service.exe 11.9, SearchIndexer.exe 8.6, System 3.8, ipf_helper.exe 1.8, SearchProtocolHost.exe 1.4 |
| rust | 4 | dictation-short | before | 21.8 | Aura.Service.exe 11.8, System 3.3, SearchIndexer.exe 2.1, SearchProtocolHost.exe 1.1, WmiPrvSE.exe 0.4 |
| rust | 4 | dictation-short | after | 23.0 | Aura.Service.exe 11.7, System 4.3, WmiPrvSE.exe 1.3, svchost.exe 0.4, msedgewebview2.exe 0.4 |
| rust | 4 | dictation-dictation30 | before | 19.8 | Aura.Service.exe 12.0, System 4.2, SpotifyLauncher.exe 2.1, T3 Code (Beta).exe 0.4, dwm.exe 0.2 |
| rust | 4 | dictation-dictation30 | after | 18.4 | Aura.Service.exe 11.6, System 3.9, dwm.exe 0.3, NVDisplay.Container.exe 0.3, svchost.exe 0.2 |
| rust | 4 | dictation-dictation30 | before | 19.6 | Aura.Service.exe 11.9, System 2.9, memurai.exe 0.3, NVDisplay.Container.exe 0.3, WmiPrvSE.exe 0.2 |
| rust | 4 | dictation-dictation30 | after | 23.3 | Aura.Service.exe 10.3, System 3.7, SpotifyLauncher.exe 2.9, svchost.exe 2.0, services.exe 1.4 |
| rust | 4 | dictation-dictation30 | before | 18.7 | Aura.Service.exe 11.6, System 3.5, WmiPrvSE.exe 1.2, dwm.exe 0.2, NVDisplay.Container.exe 0.2 |
| rust | 4 | dictation-dictation30 | after | 22.0 | Aura.Service.exe 11.6, System 3.4, SearchIndexer.exe 3.2, SearchProtocolHost.exe 1.5, svchost.exe 0.2 |
| rust | 4 | dictation-dictation30 | before | 16.1 | Aura.Service.exe 11.8, System 3.0, msedgewebview2.exe 0.2, WmiPrvSE.exe 0.2, svchost.exe 0.1 |
| rust | 4 | dictation-dictation30 | after | 27.3 | Aura.Service.exe 12.8, SearchIndexer.exe 4.2, System 3.6, SpotifyLauncher.exe 2.3, SearchProtocolHost.exe 2.1 |
| rust | 4 | foreground | before | 19.7 | Aura.Service.exe 13.2, System 3.7, git-credential-manager.exe 1.0, T3 Code (Beta).exe 0.3, claude.exe 0.2 |
| rust | 4 | foreground | after | 18.0 | Aura.Service.exe 10.5, System 3.6, T3 Code (Beta).exe 0.5, dwm.exe 0.3, NVDisplay.Container.exe 0.2 |
| rust | 4 | unload | before | 18.0 | Aura.Service.exe 10.2, System 2.9, SpotifyLauncher.exe 1.8, WmiPrvSE.exe 1.2, T3 Code (Beta).exe 0.2 |
| rust | 4 | unload | after | 23.0 | Aura.Service.exe 11.3, SearchIndexer.exe 3.3, System 2.7, ipf_helper.exe 1.1, WmiPrvSE.exe 1.0 |
| rust | 4 | read | before | 23.3 | Aura.Service.exe 12.5, SearchIndexer.exe 3.0, System 2.8, SearchProtocolHost.exe 1.4, ipf_helper.exe 0.8 |
| rust | 4 | read | after | 18.2 | Aura.Service.exe 10.8, System 2.4, SearchIndexer.exe 1.0, SearchProtocolHost.exe 0.8, dwm.exe 0.7 |
| rust | 4 | meeting | before | 19.9 | Aura.Service.exe 11.8, System 3.4, SearchIndexer.exe 2.5, SearchProtocolHost.exe 1.7, lsass.exe 0.2 |
| rust | 4 | meeting | after | 21.2 | Aura.Service.exe 12.0, System 3.2, dwm.exe 0.4, svchost.exe 0.3, svchost.exe 0.3 |
| python | 4 | cold-start | before | 22.8 | Aura.Service.exe 13.0, System 3.9, ms-teams.exe 1.3, Memory Compression 0.8, svchost.exe 0.4 |
| python | 4 | cold-start | after | 20.5 | Aura.Service.exe 12.9, System 3.7, pythonw.exe 0.6, dwm.exe 0.6, WmiPrvSE.exe 0.6 |
| python | 4 | idle | before | 18.7 | Aura.Service.exe 11.8, System 2.5, services.exe 1.4, svchost.exe 0.6, memurai.exe 0.3 |
| python | 4 | idle | after | 22.1 | Aura.Service.exe 11.5, svchost.exe 4.2, System 2.9, WmiPrvSE.exe 1.4, SurSvc.exe 0.4 |
| python | 4 | warm-start | before | 17.9 | Aura.Service.exe 10.7, System 3.0, WmiPrvSE.exe 1.8, SpotifyLauncher.exe 1.2, svchost.exe 0.2 |
| python | 4 | warm-start | after | 31.0 | Aura.Service.exe 12.2, WmiPrvSE.exe 7.6, System 4.9, NahimicSvc64.exe 1.8, esrv_svc.exe 1.3 |
| python | 4 | dictation-short | before | 22.0 | Aura.Service.exe 12.4, System 2.4, esrv_svc.exe 1.5, SpotifyLauncher.exe 1.5, dwm.exe 0.4 |
| python | 4 | dictation-short | after | 19.6 | Aura.Service.exe 11.9, System 2.9, WmiPrvSE.exe 1.1, svchost.exe 0.3, T3 Code (Beta).exe 0.3 |
| python | 4 | dictation-short | before | 19.1 | Aura.Service.exe 10.0, System 5.0, esrv_svc.exe 0.4, T3 Code (Beta).exe 0.3, svchost.exe 0.2 |
| python | 4 | dictation-short | after | 28.5 | Aura.Service.exe 12.5, System 2.9, SearchIndexer.exe 2.5, SearchProtocolHost.exe 1.9, ipf_helper.exe 1.7 |
| python | 4 | dictation-short | before | 18.2 | Aura.Service.exe 10.2, System 3.6, SpotifyLauncher.exe 2.1, dwm.exe 0.2, T3 Code (Beta).exe 0.2 |
| python | 4 | dictation-short | after | 18.2 | Aura.Service.exe 11.0, System 3.5, WmiPrvSE.exe 1.4, NVDisplay.Container.exe 0.9, dwm.exe 0.3 |
| python | 4 | dictation-short | before | 15.8 | Aura.Service.exe 11.3, System 2.7, WmiPrvSE.exe 0.3, claude.exe 0.2, dwm.exe 0.1 |
| python | 4 | dictation-short | after | 24.5 | Aura.Service.exe 11.1, System 3.3, SearchIndexer.exe 3.0, SpotifyLauncher.exe 2.0, SearchProtocolHost.exe 1.4 |
| python | 4 | dictation-dictation30 | before | 25.0 | Aura.Service.exe 13.6, System 2.8, SearchIndexer.exe 2.4, SearchProtocolHost.exe 2.1, esrv_svc.exe 1.4 |
| python | 4 | dictation-dictation30 | after | 26.0 | Aura.Service.exe 12.8, System 3.8, SpotifyLauncher.exe 2.4, esrv_svc.exe 1.4, T3 Code (Beta).exe 0.7 |
| python | 4 | dictation-dictation30 | before | 16.9 | Aura.Service.exe 10.5, System 2.8, WmiPrvSE.exe 0.9, svchost.exe 0.2, dwm.exe 0.2 |
| python | 4 | dictation-dictation30 | after | 22.9 | Aura.Service.exe 11.6, System 3.0, esrv_svc.exe 1.8, python.exe 0.7, dwm.exe 0.5 |
| python | 4 | dictation-dictation30 | before | 17.4 | Aura.Service.exe 10.7, System 3.3, WmiPrvSE.exe 1.7, WUDFHost.exe 0.3, svchost.exe 0.2 |
| python | 4 | dictation-dictation30 | after | 22.7 | Aura.Service.exe 11.9, System 3.0, SearchIndexer.exe 3.0, SearchProtocolHost.exe 1.9, dwm.exe 0.2 |
| python | 4 | dictation-dictation30 | before | 18.6 | Aura.Service.exe 10.7, System 2.9, WmiPrvSE.exe 0.3, SpotifyLauncher.exe 0.3, dwm.exe 0.2 |
| python | 4 | dictation-dictation30 | after | 25.5 | Aura.Service.exe 8.8, msedgewebview2.exe 6.9, System 3.0, SearchIndexer.exe 2.1, SearchProtocolHost.exe 1.1 |
| python | 4 | foreground | before | 24.2 | Aura.Service.exe 11.3, System 3.7, SearchIndexer.exe 2.9, SpotifyLauncher.exe 2.2, SearchProtocolHost.exe 2.1 |
| python | 4 | foreground | after | 17.5 | Aura.Service.exe 11.8, System 2.7, SearchProtocolHost.exe 0.2, SearchIndexer.exe 0.2, NVDisplay.Container.exe 0.2 |
| python | 4 | unload | before | 23.9 | Aura.Service.exe 11.6, System 4.2, SearchIndexer.exe 2.2, WmiPrvSE.exe 1.5, SearchProtocolHost.exe 1.0 |
| python | 4 | unload | after | 22.6 | Aura.Service.exe 12.7, System 3.0, WmiPrvSE.exe 2.2, ipf_helper.exe 1.7, esrv_svc.exe 1.5 |
| python | 4 | read | before | 24.5 | Aura.Service.exe 13.3, System 6.4, telemetry_agent.exe 0.4, memurai.exe 0.3, svchost.exe 0.2 |
| python | 4 | read | after | 30.9 | Aura.Service.exe 12.7, SearchIndexer.exe 7.6, System 3.4, svchost.exe 1.4, SpotifyLauncher.exe 1.3 |
| python | 4 | meeting | before | 17.0 | Aura.Service.exe 10.2, System 2.8, SearchIndexer.exe 2.3, T3 Code (Beta).exe 0.3, svchost.exe 0.1 |
| python | 4 | meeting | after | 21.1 | Aura.Service.exe 12.6, System 2.7, SearchIndexer.exe 2.6, SearchProtocolHost.exe 1.6, SpotifyLauncher.exe 0.6 |

## Errors and notes

- rust r2 dictation_dictation30_external_s: nothing pasted (focus moved away from the target)
- rust r2 read_short_first_audio_log_s: no 'read ... first audio' line
- rust r2 read_long_first_audio_log_s: no 'read ... first audio' line
- rust r4 dictation_dictation30_external_s: nothing pasted (focus moved away from the target)
- app=python, round=1, session=cold, killed=['pythonw.exe:1202264', 'pythonw.exe:1226588', 'pythonw.exe:1100688', 'pythonw.exe:1231792']
- app=python, round=1, session=warm, meeting_start_click=real
- app=python, round=1, session=warm, unexpected_dictations=0, unexpected_hotkey_starts=1, dictations_driven=9
- app=python, round=1, session=warm, killed=['pythonw.exe:980688', 'pythonw.exe:1329280', 'pythonw.exe:1195256', 'pythonw.exe:1057180'], errors_in_log=0
- app=python, round=1, other_copy_seen=True
- app=rust, round=1, session=cold, killed=['yappr.exe:1021828']
- app=rust, round=1, session=warm, meeting_start_click=posted
- app=rust, round=1, session=warm, unexpected_dictations=1, unexpected_hotkey_starts=2, dictations_driven=9
- app=rust, round=1, session=warm, killed=['yappr.exe:1191000'], errors_in_log=0
- app=rust, round=1, other_copy_seen=True
- app=rust, round=2, session=cold, killed=['yappr.exe:1190388']
- app=rust, round=2, session=warm, meeting_start_click=posted
- app=rust, round=2, session=warm, unexpected_dictations=1, unexpected_hotkey_starts=3, dictations_driven=9
- app=rust, round=2, session=warm, killed=['yappr.exe:1087292'], errors_in_log=0
- app=rust, round=2, other_copy_seen=True
- app=python, round=2, session=cold, killed=['pythonw.exe:1210536', 'pythonw.exe:1196280', 'pythonw.exe:1273016', 'pythonw.exe:1112668']
- app=python, round=2, session=warm, meeting_start_click=real
- app=python, round=2, session=warm, unexpected_dictations=0, unexpected_hotkey_starts=0, dictations_driven=9
- app=python, round=2, session=warm, killed=['pythonw.exe:1272356', 'pythonw.exe:1249864', 'pythonw.exe:1182608', 'pythonw.exe:1294572'], errors_in_log=0
- app=python, round=2, other_copy_seen=True
- app=python, round=3, session=cold, killed=['pythonw.exe:817100', 'pythonw.exe:1235500', 'pythonw.exe:1051992', 'pythonw.exe:811028']
- app=python, round=3, session=warm, meeting_start_click=real
- app=python, round=3, session=warm, unexpected_dictations=0, unexpected_hotkey_starts=0, dictations_driven=9
- app=python, round=3, session=warm, killed=['pythonw.exe:1297404', 'pythonw.exe:1230932', 'pythonw.exe:1287056', 'pythonw.exe:1317176'], errors_in_log=0
- app=python, round=3, other_copy_seen=False
- app=rust, round=3, session=cold, killed=['yappr.exe:1014152']
- app=rust, round=3, session=warm, meeting_start_click=posted
- app=rust, round=3, session=warm, unexpected_dictations=0, unexpected_hotkey_starts=0, dictations_driven=9
- app=rust, round=3, session=warm, killed=['yappr.exe:802456'], errors_in_log=0
- app=rust, round=3, other_copy_seen=False
- app=rust, round=4, session=cold, killed=['yappr.exe:1267600']
- app=rust, round=4, session=warm, meeting_start_click=posted
- app=rust, round=4, session=warm, unexpected_dictations=0, unexpected_hotkey_starts=0, dictations_driven=9
- app=rust, round=4, session=warm, killed=['yappr.exe:1129468'], errors_in_log=0
- app=rust, round=4, other_copy_seen=False
- app=python, round=4, session=cold, killed=['pythonw.exe:1066904', 'pythonw.exe:1155844', 'pythonw.exe:1164556', 'pythonw.exe:19640']
- app=python, round=4, session=warm, meeting_start_click=real
- app=python, round=4, session=warm, unexpected_dictations=0, unexpected_hotkey_starts=0, dictations_driven=9
- app=python, round=4, session=warm, killed=['pythonw.exe:440928', 'pythonw.exe:975432', 'pythonw.exe:1070052', 'pythonw.exe:987564'], errors_in_log=0
- app=python, round=4, other_copy_seen=False
