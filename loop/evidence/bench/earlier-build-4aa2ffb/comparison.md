# Yappr measurements

**Incomplete suite coverage**

- Baseline read13 has 2 of 5 trials.
- Baseline read20 has 0 of 5 trials.
- Baseline interrupt has 0 of 5 trials.
- Baseline window has 0 of 5 trials.
- Baseline meeting has 0 of 3 trials.
- Baseline concurrent has 0 of 5 trials.
- Baseline long has 0 of 1 trials.
- Baseline idle has 0 of 1 trials.
- Candidate read13 has 2 of 5 trials.
- Candidate read20 has 0 of 5 trials.
- Candidate interrupt has 0 of 5 trials.
- Candidate window has 0 of 5 trials.
- Candidate meeting has 0 of 3 trials.
- Candidate concurrent has 0 of 5 trials.
- Candidate long has 0 of 1 trials.
- Candidate idle has 0 of 1 trials.

Values show median / nearest-rank p95 / median absolute deviation. Δ is candidate minus baseline in the metric's units. Lower is better.

| Metric | n | Baseline | Candidate | Δ median / p95 | Noise | Verdict |
|---|---:|---:|---:|---:|---:|---|
| back_to_back.active_cpu_s | 5 / 5 | 9.9062 / 10.2500 / 0.1719 | 8.5781 / 8.7187 / 0.1406 | -1.3281 / -1.5312 | 0.2548 | incomplete |
| back_to_back.back_to_back_s | 5 / 5 | 1.1398 / 1.8586 / 0.1213 | 0.9728 / 1.2443 / 0.0894 | -0.1670 / -0.6144 | 0.1798 | incomplete |
| back_to_back.cpu_s | 5 / 5 | 9.9062 / 10.2500 / 0.1562 | 8.5781 / 8.7188 / 0.1406 | -1.3281 / -1.5312 | 0.2317 | incomplete |
| back_to_back.paste_s | 5 / 5 | 12.8588 / 13.6443 / 0.2643 | 12.6319 / 13.1242 / 0.4039 | -0.2268 / -0.5201 | 0.5988 | incomplete |
| back_to_back.peak.private_MiB | 5 / 5 | 1042.0350 / 1043.7580 / 1.7230 | 935.5940 / 936.0780 / 0.4840 | -106.4410 / -107.6800 | 2.5545 | incomplete |
| back_to_back.peak.ws_MiB | 5 / 5 | 973.4730 / 979.8440 / 3.0040 | 885.2770 / 902.3400 / 8.8990 | -88.1960 / -77.5040 | 13.1937 | incomplete |
| back_to_back.ready.private_MiB | 5 / 5 | 249.9140 / 251.2300 / 0.3010 | 192.4880 / 192.5980 / 0.0860 | -57.4260 / -58.6320 | 0.4463 | incomplete |
| back_to_back.ready.ws_MiB | 5 / 5 | 272.7500 / 273.5900 / 0.4100 | 190.3870 / 190.8090 / 0.1760 | -82.3630 / -82.7810 | 0.6079 | incomplete |
| llm.active_cpu_s | 5 / 5 | 5.4375 / 6.0938 / 0.1250 | 5.2188 / 8.4062 / 0.3125 | -0.2188 / +2.3125 | 0.4633 | incomplete |
| llm.cpu_s | 5 / 5 | 5.4375 / 6.0938 / 0.1250 | 5.2188 / 8.4062 / 0.3125 | -0.2188 / +2.3125 | 0.4633 | incomplete |
| llm.paste_s | 5 / 5 | 1.3599 / 1.8567 / 0.1720 | 2.8486 / 4.0003 / 1.1517 | +1.4887 / +2.1436 | 1.7075 | incomplete |
| llm.peak.private_MiB | 5 / 5 | 980.1720 / 1037.4300 / 9.6100 | 934.2070 / 937.3590 / 0.2970 | -45.9650 / -100.0710 | 14.2478 | incomplete |
| llm.peak.ws_MiB | 5 / 5 | 952.4060 / 987.3280 / 8.0320 | 901.4690 / 914.0700 / 7.3590 | -50.9370 / -73.2580 | 11.9082 | incomplete |
| llm.ready.private_MiB | 5 / 5 | 249.9340 / 250.7380 / 0.3480 | 192.3240 / 192.5470 / 0.2230 | -57.6100 / -58.1910 | 0.5159 | incomplete |
| llm.ready.ws_MiB | 5 / 5 | 273.5590 / 274.2890 / 0.3430 | 190.5740 / 190.6210 / 0.0470 | -82.9850 / -83.6680 | 0.5085 | incomplete |
| read13.cpu_s | 2 / 2 | 64.8516 / 67.6562 / 2.8047 | 70.9609 / 74.1406 / 3.1797 | +6.1094 / +6.4844 | 4.7142 | incomplete |
| read13.device_underflows | 2 / 2 | 0.0000 / 0.0000 / 0.0000 | 0.0000 / 0.0000 / 0.0000 | +0.0000 / +0.0000 | 0.0000 | incomplete |
| read13.first_audio_s | 2 / 2 | 0.9896 / 1.1283 / 0.1388 | 0.9722 / 0.9753 / 0.0031 | -0.0173 / -0.1531 | 0.2057 | incomplete |
| read13.gap_s | 2 / 2 | 0.0000 / 0.0000 / 0.0000 | 0.0000 / 0.0000 / 0.0000 | +0.0000 / +0.0000 | 0.0000 | incomplete |
| read13.gaps | 2 / 2 | 0.0000 / 0.0000 / 0.0000 | 0.0000 / 0.0000 / 0.0000 | +0.0000 / +0.0000 | 0.0000 | incomplete |
| read13.pause_s | 2 / 2 | 0.1788 / 0.1838 / 0.0050 | 0.2124 / 0.2152 / 0.0028 | +0.0336 / +0.0314 | 0.0074 | incomplete |
| read13.peak.private_MiB | 2 / 2 | 719.6235 / 719.6880 / 0.0645 | 666.8085 / 666.8200 / 0.0115 | -52.8150 / -52.8680 | 0.0956 | incomplete |
| read13.peak.ws_MiB | 2 / 2 | 555.0725 / 556.1840 / 1.1115 | 422.8750 / 424.1950 / 1.3200 | -132.1975 / -131.9890 | 1.9570 | incomplete |
| read13.resume_s | 2 / 2 | 0.1790 / 0.1817 / 0.0027 | 0.1774 / 0.1841 / 0.0067 | -0.0016 / +0.0024 | 0.0099 | incomplete |
| read13.stop_s | 2 / 2 | 0.0800 / 0.1384 / 0.0584 | 0.0638 / 0.0738 / 0.0100 | -0.0162 / -0.0645 | 0.0865 | incomplete |
| rules.active_cpu_s | 5 / 5 | 7.4531 / 8.9063 / 1.4063 | 7.2812 / 8.2188 / 0.2969 | -0.1719 / -0.6875 | 2.0849 | incomplete |
| rules.cpu_s | 5 / 5 | 7.7344 / 9.2812 / 1.3125 | 7.3750 / 8.2969 / 0.3125 | -0.3594 / -0.9844 | 1.9459 | incomplete |
| rules.paste_s | 5 / 5 | 3.6323 / 4.2149 / 0.5827 | 4.4210 / 6.7159 / 1.3847 | +0.7887 / +2.5009 | 2.0530 | incomplete |
| rules.peak.private_MiB | 5 / 5 | 1036.8980 / 1041.7890 / 4.8910 | 896.4020 / 936.0160 / 29.7140 | -140.4960 / -105.7730 | 44.0540 | incomplete |
| rules.peak.ws_MiB | 5 / 5 | 958.6370 / 999.0470 / 14.5320 | 850.8240 / 907.9770 / 0.0970 | -107.8130 / -91.0700 | 21.5451 | incomplete |
| rules.ready.private_MiB | 5 / 5 | 249.4800 / 250.1480 / 0.2690 | 192.2460 / 192.5660 / 0.2460 | -57.2340 / -57.5820 | 0.3988 | incomplete |
| rules.ready.ws_MiB | 5 / 5 | 273.4770 / 274.1480 / 0.6710 | 190.2770 / 190.6840 / 0.1610 | -83.2000 / -83.4640 | 0.9948 | incomplete |
| rules.unloaded.private_MiB | 5 / 5 | 307.3280 / 310.3400 / 0.6210 | 197.0590 / 204.4220 / 0.3510 | -110.2690 / -105.9180 | 0.9207 | incomplete |
| rules.unloaded.ws_MiB | 5 / 5 | 259.3750 / 270.0270 / 6.6210 | 146.5700 / 178.7230 / 6.8360 | -112.8050 / -91.3040 | 10.1351 | incomplete |
| startup.cold.cpu_s | 20 / 20 | 0.9531 / 1.1562 / 0.0781 | 0.2734 / 0.3125 / 0.0234 | -0.6797 / -0.8438 | 0.1158 | incomplete |
| startup.cold.hotkeys_s | 20 / 20 | 1.1786 / 3.5637 / 0.1069 | 0.6774 / 0.9018 / 0.0740 | -0.5012 / -2.6619 | 0.1586 | incomplete |
| startup.cold.started_s | 20 / 20 | 0.8282 / 2.1222 / 0.0766 | 0.6203 / 0.8485 / 0.0544 | -0.2079 / -1.2737 | 0.1136 | incomplete |
| startup.warm.cpu_s | 20 / 20 | 0.9688 / 1.1250 / 0.0703 | 0.2500 / 0.3438 / 0.0156 | -0.7188 / -0.7812 | 0.1042 | incomplete |
| startup.warm.hotkeys_s | 20 / 20 | 1.1186 / 2.6344 / 0.1298 | 0.6460 / 0.7625 / 0.0277 | -0.4725 / -1.8719 | 0.1925 | incomplete |
| startup.warm.started_s | 20 / 20 | 0.7827 / 1.0399 / 0.0740 | 0.5804 / 0.6460 / 0.0251 | -0.2023 / -0.3939 | 0.1097 | incomplete |

## Run context

Other CPU includes the harness and the foreground timing process. Review contention before interpreting a comparison.

| App | Suite | Run | Other CPU % | Wall seconds |
|---|---|---:|---:|---:|
| baseline | back_to_back | 1 | 36.98 | 41.68 |
| baseline | back_to_back | 2 | 29.97 | 51.35 |
| baseline | back_to_back | 3 | 36.81 | 41.16 |
| baseline | back_to_back | 4 | 28.93 | 49.62 |
| baseline | back_to_back | 5 | 49.50 | 35.53 |
| baseline | llm | 1 | 35.43 | 22.91 |
| baseline | llm | 2 | 23.85 | 38.73 |
| baseline | llm | 3 | 26.64 | 27.45 |
| baseline | llm | 4 | 22.94 | 29.94 |
| baseline | llm | 5 | 25.88 | 30.83 |
| baseline | read13 | 1 | 40.46 | 39.64 |
| baseline | read13 | 4 | 38.69 | 28.05 |
| baseline | rules | 1 | 26.19 | 31.95 |
| baseline | rules | 2 | 31.13 | 31.87 |
| baseline | rules | 3 | 25.70 | 32.37 |
| baseline | rules | 4 | 28.80 | 33.13 |
| baseline | rules | 5 | 34.97 | 41.33 |
| baseline | cold | 1 | 33.58 | 3.98 |
| baseline | warm | 1 | 46.56 | 2.63 |
| baseline | cold | 2 | 40.49 | 1.54 |
| baseline | warm | 2 | 36.56 | 1.30 |
| baseline | cold | 3 | 30.61 | 1.22 |
| baseline | warm | 3 | 23.55 | 1.09 |
| baseline | cold | 4 | 24.44 | 1.14 |
| baseline | warm | 4 | 33.25 | 1.25 |
| baseline | cold | 5 | 27.95 | 3.56 |
| baseline | warm | 5 | 30.70 | 2.71 |
| baseline | cold | 6 | 24.91 | 1.11 |
| baseline | warm | 6 | 24.57 | 0.95 |
| baseline | cold | 7 | 27.44 | 1.31 |
| baseline | warm | 7 | 30.11 | 1.02 |
| baseline | cold | 8 | 27.59 | 1.13 |
| baseline | warm | 8 | 30.54 | 1.01 |
| baseline | cold | 9 | 23.19 | 2.43 |
| baseline | warm | 9 | 25.90 | 0.95 |
| baseline | cold | 10 | 26.69 | 1.11 |
| baseline | warm | 10 | 25.26 | 0.97 |
| baseline | cold | 11 | 26.92 | 1.11 |
| baseline | warm | 11 | 30.72 | 0.99 |
| baseline | cold | 12 | 21.96 | 1.08 |
| baseline | warm | 12 | 31.48 | 1.16 |
| baseline | cold | 13 | 25.70 | 1.33 |
| baseline | warm | 13 | 34.11 | 1.75 |
| baseline | cold | 14 | 34.84 | 1.22 |
| baseline | warm | 14 | 39.51 | 1.10 |
| baseline | cold | 15 | 26.72 | 1.09 |
| baseline | warm | 15 | 31.75 | 1.17 |
| baseline | cold | 16 | 31.24 | 2.81 |
| baseline | warm | 16 | 30.23 | 1.11 |
| baseline | cold | 17 | 30.20 | 1.51 |
| baseline | warm | 17 | 36.14 | 1.48 |
| baseline | cold | 18 | 22.34 | 0.99 |
| baseline | warm | 18 | 19.38 | 1.42 |
| baseline | cold | 19 | 26.84 | 1.06 |
| baseline | warm | 19 | 33.23 | 1.12 |
| baseline | cold | 20 | 35.19 | 1.14 |
| baseline | warm | 20 | 36.05 | 1.09 |
| candidate | back_to_back | 1 | 36.39 | 36.53 |
| candidate | back_to_back | 2 | 35.31 | 39.70 |
| candidate | back_to_back | 3 | 29.77 | 41.59 |
| candidate | back_to_back | 4 | 46.90 | 33.53 |
| candidate | back_to_back | 5 | 48.08 | 36.57 |
| candidate | llm | 1 | 24.82 | 24.24 |
| candidate | llm | 2 | 25.85 | 24.62 |
| candidate | llm | 3 | 25.80 | 27.18 |
| candidate | llm | 4 | 25.10 | 25.43 |
| candidate | llm | 5 | 25.29 | 25.31 |
| candidate | read13 | 1 | 37.35 | 32.74 |
| candidate | read13 | 2 | 56.57 | 29.37 |
| candidate | rules | 1 | 26.09 | 32.09 |
| candidate | rules | 2 | 33.07 | 31.85 |
| candidate | rules | 3 | 24.93 | 48.31 |
| candidate | rules | 4 | 36.60 | 32.07 |
| candidate | rules | 5 | 39.97 | 32.40 |
| candidate | cold | 1 | 39.83 | 0.99 |
| candidate | warm | 1 | 20.88 | 0.76 |
| candidate | cold | 2 | 42.26 | 0.66 |
| candidate | warm | 2 | 38.66 | 0.60 |
| candidate | cold | 3 | 21.60 | 0.58 |
| candidate | warm | 3 | 24.45 | 0.60 |
| candidate | cold | 4 | 35.71 | 0.75 |
| candidate | warm | 4 | 32.85 | 0.95 |
| candidate | cold | 5 | 26.03 | 0.76 |
| candidate | warm | 5 | 22.88 | 0.65 |
| candidate | cold | 6 | 25.72 | 0.65 |
| candidate | warm | 6 | 23.26 | 0.67 |
| candidate | cold | 7 | 27.51 | 0.90 |
| candidate | warm | 7 | 21.69 | 0.61 |
| candidate | cold | 8 | 26.89 | 0.78 |
| candidate | warm | 8 | 24.25 | 0.70 |
| candidate | cold | 9 | 29.87 | 0.65 |
| candidate | warm | 9 | 28.61 | 0.63 |
| candidate | cold | 10 | 23.09 | 0.57 |
| candidate | warm | 10 | 21.41 | 0.61 |
| candidate | cold | 11 | 24.54 | 0.73 |
| candidate | warm | 11 | 24.01 | 0.65 |
| candidate | cold | 12 | 26.23 | 0.70 |
| candidate | warm | 12 | 23.13 | 0.64 |
| candidate | cold | 13 | 35.40 | 0.79 |
| candidate | warm | 13 | 35.89 | 0.69 |
| candidate | cold | 14 | 32.70 | 0.62 |
| candidate | warm | 14 | 33.21 | 0.66 |
| candidate | cold | 15 | 32.48 | 0.84 |
| candidate | warm | 15 | 35.20 | 0.55 |
| candidate | cold | 16 | 36.69 | 0.75 |
| candidate | warm | 16 | 28.68 | 0.68 |
| candidate | cold | 17 | 26.19 | 0.66 |
| candidate | warm | 17 | 21.63 | 0.62 |
| candidate | cold | 18 | 26.88 | 0.56 |
| candidate | warm | 18 | 24.44 | 0.64 |
| candidate | cold | 19 | 30.73 | 0.62 |
| candidate | warm | 19 | 27.44 | 0.63 |
| candidate | cold | 20 | 24.31 | 0.62 |
| candidate | warm | 20 | 26.24 | 0.67 |

## Incomplete evidence

- ('read13', 2) unmatched or inputs differ
- ('read13', 4) unmatched or inputs differ
