# Handoff: Yappr in Rust

## Summary
Yappr on Windows now runs in Rust from start to finish. On this PC it uses less memory than the Python app in every state measured, and typical times are better or equal. The final build (9625fe4) passes its automated checks, installs, upgrades from Python with a copied test profile, and goes back when an update is bad. It is not ready to release: four items need the owner.

## Done items
| Item | Status | Proof or blocker |
|---|---|---|
| D1 Complete Rust app | blocked | Works here with Python off PATH. No clean Windows PC to try |
| D2 All features | blocked | 437 of 466 rows pass, 2 do not apply, 22 pending, 5 need a live Google sign-in ([inventory](evidence/parity-inventory.md)) |
| D3 Read-aloud | pass | [final journeys](evidence/final/README.md), [benchmark](evidence/bench/paired/README.md) |
| D4 Natural voice | blocked | Owner's listening choice ([samples](evidence/tts/samples.md)) |
| D5 Speed | pass | [benchmark](evidence/bench/paired/README.md), [same transcripts](evidence/final/stt-final.txt) |
| D6 Memory | pass | [benchmark](evidence/bench/paired/README.md) |
| D7 Install and upgrade | pass | [final journeys](evidence/final/README.md) |
| D8 Ready to ship | blocked | Local checks pass ([output](evidence/orchestrator-final/)). Windows CI starts when the PR opens. GitHub's secret scan is red because of other branches, see below |
| D9 Proof | pass | [matrix](evidence/acceptance-matrix.md) |
| D10 Run record | pass | [run report](run-report.md) |

## Weak spots in the proof
- The 22 pending rows are mostly things this PC could not show safely: a real microphone failing, switching microphone or headset during a call, network capture of a whole session, and a real startup entry. The related code is tested, the real event is not.
- The benchmark ran on 1e9c1dc, before the last fixes. Those change quitting, the last write of a meeting, calendar zones, Google refresh, the update notice and log texts.
- The 90-minute call ran at 20 times speed, with two pairs.
- Two rows were flagged worse: stopping at 2.0x after a fixed delay (7 against 17 ms, equal at varied positions) and the slowest of ten meeting finishes.

## Decisions
- Owner, 18 December: lighter finish, with fewer benchmark repeats, features not all repeated on the final build and no full second review. INTENT.md is unchanged.
- Kokoro stays as the voice engine. Phrase breaks, pauses and number reading changed.
- Deliberate differences from Python are marked "by design" in the inventory.

## Found, not fixed
- GitHub's "Secret scan" is red on this branch. The workflow reads every branch in the repository and reports 269 findings, none in a file of this branch or of main. It will stay red on the PR while the branches with those findings exist. The scan was not changed, because narrowing a security check is the owner's decision. See [secret-scan.txt](evidence/final/secret-scan.txt) for the same scan on this branch alone.
- `packaging/native`: the test-only `update-host` binary lacks dependencies, so the two update test scripts only run in their installed modes. The app is not affected.

## Reviews
| Round | Commit | Result |
|---|---|---|
| 1, whole branch | a1472d0 | Terra 5, Gemini 6, Opus 5 of 10, all CHANGES |
| 2, findings and new code | 7e612e0 | Gemini 8, Opus 7, both CHANGES, no blocker in the code. Terra started twice and never reviewed the code |
| 3, last fixes only | d67e9de | Gemini APPROVE, 10 of 10 |

All findings and outcomes are in [evidence/review](evidence/review/). Opus did not look again after its round 2 findings were fixed.

## Disputes
None open. Opus F16 in round 1 was declined with a reason in its file.

## Final check
An independent `/review` of this branch before merging is recommended: it touches saved data, credentials and the updater.

## Before release
1. Open the PR with the text in [pr.md](pr.md) and wait for Windows CI. Decide what to do about the red secret scan.
2. Install on a clean Windows 10 or 11 PC, dictate, read aloud, and restart Windows to check that Yappr starts.
3. Connect and disconnect Google with a test account.
4. Listen to the samples and choose the voice.
5. Change headset during a call and try a blocked microphone.
6. Upgrade a spare copy of a real Python install, and check settings, history and the saved key.
