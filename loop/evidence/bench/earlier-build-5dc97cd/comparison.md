# Yappr measurements

**Incomplete suite coverage**

- Baseline startup has 0 of 3 trials.
- Baseline rules has 0 of 5 trials.
- Baseline llm has 0 of 5 trials.
- Baseline back_to_back has 0 of 5 trials.
- Baseline read13 has 4 of 5 trials.
- Baseline read20 has 0 of 5 trials.
- Baseline interrupt has 0 of 5 trials.
- Baseline window has 0 of 5 trials.
- Baseline meeting has 0 of 3 trials.
- Baseline concurrent has 0 of 5 trials.
- Baseline long has 0 of 1 trials.
- Baseline idle has 0 of 1 trials.
- Candidate startup has 0 of 3 trials.
- Candidate rules has 0 of 5 trials.
- Candidate llm has 0 of 5 trials.
- Candidate back_to_back has 0 of 5 trials.
- Candidate read13 has 3 of 5 trials.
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
| read13.cpu_s | 4 / 3 | 64.1562 / 67.2344 / 2.7031 | 62.5938 / 63.8750 / 1.2812 | -1.5625 / -3.3594 | 4.0077 | incomplete |
| read13.device_underflows | 4 / 3 | 0.0000 / 0.0000 / 0.0000 | 0.0000 / 0.0000 / 0.0000 | +0.0000 / +0.0000 | 0.0000 | incomplete |
| read13.first_audio_s | 4 / 3 | 0.9110 / 0.9757 / 0.0596 | 0.7112 / 0.7871 / 0.0759 | -0.1998 / -0.1886 | 0.1125 | incomplete |
| read13.gap_s | 4 / 3 | 0.0000 / 0.0000 / 0.0000 | 0.0000 / 0.0000 / 0.0000 | +0.0000 / +0.0000 | 0.0000 | incomplete |
| read13.gaps | 4 / 3 | 0.0000 / 0.0000 / 0.0000 | 0.0000 / 0.0000 / 0.0000 | +0.0000 / +0.0000 | 0.0000 | incomplete |
| read13.pause_s | 4 / 3 | 0.1722 / 0.2658 / 0.0144 | 0.1936 / 0.2008 / 0.0072 | +0.0214 / -0.0650 | 0.0214 | incomplete |
| read13.peak.private_MiB | 4 / 3 | 719.4900 / 720.9260 / 0.7070 | 667.2810 / 667.7620 / 0.4140 | -52.2090 / -53.1640 | 1.0482 | incomplete |
| read13.peak.ws_MiB | 4 / 3 | 555.9005 / 559.2930 / 2.3865 | 427.3200 / 429.0470 / 1.7270 | -128.5805 / -130.2460 | 3.5382 | incomplete |
| read13.resume_s | 4 / 3 | 0.1717 / 0.7786 / 0.0077 | 0.1666 / 0.1698 / 0.0032 | -0.0052 / -0.6089 | 0.0115 | incomplete |
| read13.stop_s | 4 / 3 | 0.0067 / 0.0107 / 0.0007 | 0.0151 / 0.0181 / 0.0015 | +0.0083 / +0.0074 | 0.0022 | incomplete |

## Run context

Other CPU includes the harness and the foreground timing process. Review contention before interpreting a comparison.

| App | Suite | Run | Other CPU % | Wall seconds |
|---|---|---:|---:|---:|
| baseline | read13 | 2 | 36.19 | 30.77 |
| baseline | read13 | 3 | 35.45 | 33.03 |
| baseline | read13 | 4 | 36.13 | 32.74 |
| baseline | read13 | 5 | 34.71 | 34.36 |
| candidate | read13 | 1 | 33.71 | 30.04 |
| candidate | read13 | 3 | 36.42 | 30.36 |
| candidate | read13 | 5 | 32.41 | 30.47 |

## Incomplete evidence

- ('read13', 1) unmatched or inputs differ
- ('read13', 2) unmatched or inputs differ
- ('read13', 4) unmatched or inputs differ
