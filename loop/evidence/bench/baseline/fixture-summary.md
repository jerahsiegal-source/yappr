# Yappr measurements

**Incomplete suite coverage**

- Baseline rules has 1 of 5 trials.
- Baseline llm has 0 of 5 trials.
- Baseline back_to_back has 0 of 5 trials.
- Baseline read13 has 0 of 5 trials.
- Baseline read20 has 0 of 5 trials.
- Baseline interrupt has 0 of 5 trials.
- Baseline concurrent has 0 of 5 trials.

Values show median / nearest-rank p95 / median absolute deviation. Δ is candidate minus baseline in the metric's units. Lower is better.

| Metric | n | Baseline | Candidate | Δ median / p95 | Noise | Verdict |
|---|---:|---:|---:|---:|---:|---|
| idle.cpu_s | 1 / 0 | 2.5312 / 2.5312 / 0.0000 | — | — | — | baseline only |
| idle.ready.private_MiB | 1 / 0 | 249.6130 / 249.6130 / 0.0000 | — | — | — | baseline only |
| idle.ready.ws_MiB | 1 / 0 | 273.7850 / 273.7850 / 0.0000 | — | — | — | baseline only |
| long.chunk_cpu_s | 1 / 0 | 78.7500 / 78.7500 / 0.0000 | — | — | — | baseline only |
| long.chunk_peak.private_MiB | 1 / 0 | 1310.8670 / 1310.8670 / 0.0000 | — | — | — | baseline only |
| long.chunk_peak.ws_MiB | 1 / 0 | 1477.3320 / 1477.3320 / 0.0000 | — | — | — | baseline only |
| long.chunk_s | 1 / 0 | 164.7411 / 164.7411 / 0.0000 | — | — | — | baseline only |
| long.cpu_s | 1 / 0 | 1173.6562 / 1173.6562 / 0.0000 | — | — | — | baseline only |
| long.finalize_cpu_s | 1 / 0 | 1031.4219 / 1031.4219 / 0.0000 | — | — | — | baseline only |
| long.finalize_s | 1 / 0 | 1116.6764 / 1116.6764 / 0.0000 | — | — | — | baseline only |
| long.foreground_loss_pct | 1 / 0 | -25.7814 / -25.7814 / 0.0000 | — | — | — | baseline only |
| long.open.private_MiB | 1 / 0 | 488.3710 / 488.3710 / 0.0000 | — | — | — | baseline only |
| long.open.ws_MiB | 1 / 0 | 693.6020 / 693.6020 / 0.0000 | — | — | — | baseline only |
| long.session_peak.private_MiB | 1 / 0 | 1359.6210 / 1359.6210 / 0.0000 | — | — | — | baseline only |
| long.session_peak.ws_MiB | 1 / 0 | 1526.0000 / 1526.0000 / 0.0000 | — | — | — | baseline only |
| long.within_call_median_s | 1 / 0 | 758.2742 / 758.2742 / 0.0000 | — | — | — | baseline only |
| long.within_call_p95_s | 1 / 0 | 1115.3564 / 1115.3564 / 0.0000 | — | — | — | baseline only |
| meeting.chunk_cpu_s | 3 / 0 | 72.2969 / 89.0938 / 13.3125 | — | — | — | baseline only |
| meeting.chunk_peak.private_MiB | 3 / 0 | 1309.6250 / 1311.5780 / 1.8090 | — | — | — | baseline only |
| meeting.chunk_peak.ws_MiB | 3 / 0 | 1487.4650 / 1493.9690 / 2.8170 | — | — | — | baseline only |
| meeting.chunk_s | 3 / 0 | 74.4785 / 259.6581 / 13.1386 | — | — | — | baseline only |
| meeting.cpu_s | 3 / 0 | 82.7031 / 99.6094 / 12.8438 | — | — | — | baseline only |
| meeting.finalize_cpu_s | 3 / 0 | 7.7031 / 8.5781 / 0.8750 | — | — | — | baseline only |
| meeting.finalize_s | 3 / 0 | 15.7583 / 17.2210 / 1.4627 | — | — | — | baseline only |
| meeting.foreground_loss_pct | 3 / 0 | 27.8939 / 30.0279 / 2.1340 | — | — | — | baseline only |
| meeting.open.private_MiB | 3 / 0 | 482.5940 / 483.1800 / 0.5860 | — | — | — | baseline only |
| meeting.open.ws_MiB | 3 / 0 | 675.2190 / 676.9730 / 1.7540 | — | — | — | baseline only |
| meeting.session_peak.private_MiB | 3 / 0 | 1311.5780 / 1331.9880 / 1.9530 | — | — | — | baseline only |
| meeting.session_peak.ws_MiB | 3 / 0 | 1493.9690 / 1497.9060 / 3.9370 | — | — | — | baseline only |
| rules.active_cpu_s | 1 / 0 | 7.6406 / 7.6406 / 0.0000 | — | — | — | baseline only |
| rules.cpu_s | 1 / 0 | 8.0469 / 8.0469 / 0.0000 | — | — | — | baseline only |
| rules.paste_s | 1 / 0 | 1.3424 / 1.3424 / 0.0000 | — | — | — | baseline only |
| rules.peak.private_MiB | 1 / 0 | 1037.5940 / 1037.5940 / 0.0000 | — | — | — | baseline only |
| rules.peak.ws_MiB | 1 / 0 | 1027.0350 / 1027.0350 / 0.0000 | — | — | — | baseline only |
| rules.ready.private_MiB | 1 / 0 | 249.1640 / 249.1640 / 0.0000 | — | — | — | baseline only |
| rules.ready.ws_MiB | 1 / 0 | 274.5080 / 274.5080 / 0.0000 | — | — | — | baseline only |
| rules.unloaded.private_MiB | 1 / 0 | 306.6910 / 306.6910 / 0.0000 | — | — | — | baseline only |
| rules.unloaded.ws_MiB | 1 / 0 | 300.9490 / 300.9490 / 0.0000 | — | — | — | baseline only |
| startup.cold.cpu_s | 3 / 0 | 1.1094 / 1.3438 / 0.0156 | — | — | — | baseline only |
| startup.cold.hotkeys_s | 3 / 0 | 1.6994 / 3.2193 / 0.1706 | — | — | — | baseline only |
| startup.cold.started_s | 3 / 0 | 1.1989 / 2.8382 / 0.0498 | — | — | — | baseline only |
| startup.warm.cpu_s | 3 / 0 | 1.2812 / 1.3125 / 0.0312 | — | — | — | baseline only |
| startup.warm.hotkeys_s | 3 / 0 | 1.8243 / 2.3040 / 0.2173 | — | — | — | baseline only |
| startup.warm.started_s | 3 / 0 | 1.5017 / 1.5436 / 0.0420 | — | — | — | baseline only |
| window.cpu_s | 5 / 0 | 2.9688 / 4.4219 / 0.6406 | — | — | — | baseline only |
| window.open.private_MiB | 5 / 0 | 483.3550 / 486.9020 / 1.3480 | — | — | — | baseline only |
| window.open.ws_MiB | 5 / 0 | 680.5000 / 690.3710 / 7.8400 | — | — | — | baseline only |

## Run context

Other CPU includes the harness and the foreground timing process. Review contention before interpreting a comparison.

| App | Suite | Run | Other CPU % | Wall seconds |
|---|---|---:|---:|---:|
| baseline | idle | 2 | 97.13 | 622.55 |
| baseline | long | 1 | 86.80 | 1412.28 |
| baseline | meeting | 1 | 97.10 | 318.14 |
| baseline | meeting | 2 | 89.44 | 106.54 |
| baseline | meeting | 3 | 72.58 | 139.24 |
| baseline | rules | 1 | 93.02 | 33.13 |
| baseline | cold | 1 | 86.85 | 3.22 |
| baseline | warm | 1 | 95.34 | 1.82 |
| baseline | cold | 2 | 95.82 | 1.53 |
| baseline | warm | 2 | 95.10 | 1.61 |
| baseline | cold | 3 | 95.85 | 1.70 |
| baseline | warm | 3 | 96.81 | 2.30 |
| baseline | window | 1 | 95.16 | 22.62 |
| baseline | window | 2 | 99.29 | 27.47 |
| baseline | window | 3 | 80.17 | 44.85 |
| baseline | window | 4 | 92.22 | 44.25 |
| baseline | window | 5 | 98.37 | 36.70 |

## baseline long call, trial 1

Each interval shows the peak sampled tree memory since launch.

| Elapsed s | Working set MiB | Private MiB |
|---:|---:|---:|
| 0–30 | 695.2 | 518.4 |
| 30–60 | 734.0 | 530.4 |
| 60–90 | 1408.7 | 1205.6 |
| 90–120 | 1429.3 | 1253.9 |
| 120–150 | 1471.4 | 1310.2 |
| 150–180 | 1472.1 | 1305.0 |
| 180–210 | 1477.3 | 1310.9 |
| 210–240 | 1457.4 | 1290.0 |
| 240–270 | 1477.8 | 1308.5 |
| 270–300 | 1459.3 | 1305.4 |
| 300–330 | 1463.7 | 1293.1 |
| 330–360 | 1482.2 | 1311.5 |
| 360–390 | 1480.6 | 1309.6 |
| 390–420 | 1522.8 | 1351.9 |
| 420–450 | 1517.5 | 1346.2 |
| 450–480 | 1484.5 | 1312.7 |
| 480–510 | 1487.7 | 1315.7 |
| 510–540 | 1522.6 | 1350.6 |
| 540–570 | 1522.6 | 1350.6 |
| 570–600 | 1486.7 | 1314.4 |
| 600–630 | 1496.6 | 1323.0 |
| 630–660 | 1523.2 | 1349.7 |
| 660–690 | 1526.0 | 1352.5 |
| 690–720 | 1486.1 | 1312.6 |
| 720–750 | 1485.1 | 1311.3 |
| 750–780 | 1487.1 | 1313.4 |
| 780–810 | 1469.1 | 1295.3 |
| 810–840 | 1489.0 | 1315.1 |
| 840–870 | 1487.2 | 1313.5 |
| 870–900 | 1298.3 | 1354.8 |
| 900–930 | 1297.0 | 1353.5 |
| 930–960 | 1280.0 | 1336.0 |
| 960–990 | 1259.8 | 1315.5 |
| 990–1020 | 1282.9 | 1338.7 |
| 1020–1050 | 1262.4 | 1318.1 |
| 1050–1080 | 1265.0 | 1320.5 |
| 1080–1110 | 1299.6 | 1355.0 |
| 1110–1140 | 1296.4 | 1351.7 |
| 1140–1170 | 1299.3 | 1354.7 |
| 1170–1200 | 1284.8 | 1340.0 |
| 1200–1230 | 1273.2 | 1318.6 |
| 1230–1260 | 1292.9 | 1340.9 |
| 1260–1290 | 1163.6 | 1319.8 |
| 1290–1320 | 1057.1 | 1319.2 |
| 1320–1350 | 1097.9 | 1359.6 |
| 1350–1380 | 1057.0 | 1318.5 |
| 1380–1410 | 1062.1 | 1323.4 |
| 1410–1440 | 1002.9 | 1269.4 |

| Chunk | Boundary s | Completion s | Latency s |
|---:|---:|---:|---:|
| 0 | 15.09 | 179.82 | 164.73 |
| 1 | 35.05 | 338.16 | 303.11 |
| 2 | 48.67 | 415.50 | 366.83 |
| 3 | 61.69 | 482.69 | 420.99 |
| 4 | 75.23 | 521.11 | 445.89 |
| 5 | 90.46 | 580.18 | 489.72 |
| 6 | 105.54 | 644.43 | 538.89 |
| 7 | 123.71 | 796.22 | 672.50 |
| 8 | 135.13 | 882.29 | 747.17 |
| 9 | 150.17 | 919.55 | 769.38 |
| 10 | 165.10 | 1002.25 | 837.15 |
| 11 | 180.04 | 1047.26 | 867.22 |
| 12 | 195.14 | 1138.89 | 943.75 |
| 13 | 210.50 | 1182.12 | 971.62 |
| 14 | 225.96 | 1228.92 | 1002.96 |
| 15 | 240.66 | 1283.47 | 1042.81 |
| 16 | 255.26 | 1313.58 | 1058.32 |
| 17 | 270.07 | 1385.43 | 1115.36 |
