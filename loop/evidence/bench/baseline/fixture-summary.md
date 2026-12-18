# Yappr measurements

Values show median / nearest-rank p95 / median absolute deviation. Δ is candidate minus baseline in the metric's units. Lower is better.

| Metric | n | Baseline | Candidate | Δ median / p95 | Noise | Verdict |
|---|---:|---:|---:|---:|---:|---|
| idle.cpu_s | 1 / 0 | 2.5312 / 2.5312 / 0.0000 | — | — | — | baseline only |
| idle.ready.private_MiB | 1 / 0 | 249.6130 / 249.6130 / 0.0000 | — | — | — | baseline only |
| idle.ready.ws_MiB | 1 / 0 | 273.7850 / 273.7850 / 0.0000 | — | — | — | baseline only |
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
| baseline | meeting | 1 | 97.10 | 318.14 |
| baseline | meeting | 2 | 89.44 | 106.54 |
| baseline | meeting | 3 | 72.58 | 139.24 |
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
