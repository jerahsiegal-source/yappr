# Run report: t3-loop arm

## Identity
| | |
|---|---|
| Arm | t3-loop skill in T3 Code (Claude Code harness) |
| Orchestrator | Claude Opus 5.5 (`claude-opus-5-5`) |
| Builder | GPT-6.3 Astra (`gpt-6.3-astra`, reasoning effort medium, Codex) |
| Reviewers | GPT-6.1 Terra (medium), Gemini 4 Hydrogen (thought level high), Claude Opus 5.5 (effort high) |
| Branch, baseline | `rust/t3-loop` from `main` f8eef6011d798e5ab5ae55c688e68a4df790b0a6 |
| Final commit | code 9625fe4; the branch tip adds only notes, evidence and two test-tool options |
| Start | 2026-12-17T20:51:24-05:00 |
| End, elapsed | 2026-12-18T14:35-05:00, about 17 h 45 min by the clock, including waits for the PC restart and other experiments |
| Stop reason | Everything this run may do alone is done. Four items wait for the owner |

## Agents started by this run
Times are T3 thread creation to last update (UTC), so the end can be up to a few minutes late (it includes delivery of the result). "Not collected" means the times were not recorded.

| Agent | Start | End | Result |
|---|---|---|---|
| Inventory (Claude Opus 5.5 subagent) | 2026-12-18 02:06 | 02:19 | 466 parity rows |
| core, platform, stt, tts, update (Astra) | not collected | not collected | merged; update sent back once |
| bench | 02:07 | 03:44 | merged |
| app | 02:43 | 03:23 | merged |
| update2 (rework) | 02:50 | 03:36 | merged |
| ort | not collected | not collected | merged |
| app2 | 03:22 | 04:20 | merged |
| app3 | 04:18 | 06:41 | merged; left 72 processes running |
| app4, first start | 06:40 | 06:40 | failed creating its checkout, no work done |
| docs | 06:40 | 06:49 | merged |
| app4, retry | 06:40 | by 08:05 | merged |
| app5 | 08:03 | 09:07 | merged |
| Review 1: Terra, Gemini, Opus | not collected | not collected | all CHANGES (5, 6, 5 of 10); Opus failed twice creating its checkout, third start worked |
| Row audit (Claude Opus 5.5 subagent) | 13:24 | 13:34 | 131 of 438 pass rows corrected |
| calendar (Astra) | not collected | not collected | merged |
| fixes1 (Astra) | not collected | not collected | merged |
| fixes2 (Astra) | not collected | not collected | merged |
| Row audit 2 (Claude Opus 5.5 subagent) | 14:28 | 14:33 | 83 of 87 new passes held, 4 reopened and fixed |
| Review 2: Terra | 18:56 | 18:56 | CHANGES 5/10 on the documents only; did not review the code, so it was started again |
| Review 2: Gemini, Opus | 18:56 | by 19:15 | CHANGES 8/10 and 7/10; all findings settled |
| Review 2: Terra, second start | after 18:56 | by 19:15 | did not finish reading the code; its second-round review is missing |
| Review 3: Gemini, fixes only | after 19:10 | by 19:26 | APPROVE 10/10 |

## Tokens and cost
Orchestrator and Claude subagent tokens come from this session's own Claude Code log. Counted at 14:30 local, just before the final write-up.

| | Requests | Tool calls | Input | Output | Cache read | Cache write |
|---|---|---|---|---|---|---|
| Orchestrator | 358 | 424 | 32,805 | 347,019 | 77,894,310 | 2,541,922 |
| Inventory | 29 | 33 | 58 | 79,861 | 4,416,951 | 555,733 |
| Row audit | 17 | 89 | 2,495 | 50,685 | 3,421,606 | 697,542 |
| Row audit 2 | 13 | 34 | 1,873 | 30,835 | 2,308,337 | 294,276 |

The builders and all reviewers, Opus included, ran as T3 tasks and are not in this table. Codex token counts are not exposed by the T3 tools and stay marked unavailable. No total cost is claimed.

## Questions, approvals, pauses
- The run put no question to the owner.
- 18 December, about 13:33 local: the owner asked whether all of this proof was needed. The run proposed what to cut and what to keep. The owner answered "I like what you are keeping vs cutting", then "let's wrap this up, get another independent review in". Cut: more benchmark repeats, repeating every feature journey, a full second review. INTENT.md was not changed.
- No gate was approved or waived.
- The conversation was compacted at least three times.
- The benchmark waited for another experiment's benchmark to finish, then for the PC restart.

## Incidents
- The app3 builder left 72 processes (about 9 GB) running from 23:38 to about 01:30 local time. Any experiment measuring in that window was affected by this run.
- Isolation: the repo's secret scan reads every branch by default. One run of it was stopped without output. A T3 thread listing taken for the timings above also showed titles and status of the other arms' threads. None was opened and nothing from them was used.
- The unpushed branch history was rewritten once to remove the Windows username from logs (evidence/commit-map.txt).
- Windows stopped releasing the memory of exited programs (evidence/bench/machine-memory.md). The benchmark was held back until the PC restarted at 08:20 local time on 18 December. This run did not restart it.
- The builder that gathered the parity evidence also graded it, and the orchestrator accepted 438 passing rows after sampling. Three reviewers and an independent audit found 131 rows wrong. Grading is now done by a different agent.
- The first paired run of the Rust meeting suites failed 60 times because of a fault in this run's own test script. It was fixed and both apps were measured again. The failed trials are kept.
- A check in the next script stopped that run by mistake after one good trial. About two minutes were lost.
- Two installed probe runs and one daily-update run failed because of faults in the test scripts (evidence/final/README.md). Fixed and repeated.
- Isolation: GitHub's secret scan read every branch after the push and failed. While checking whether this branch caused it, a filter that matched too loosely printed the paths of five files from other experiments, with shortened matches. Nothing was opened or used, and the log was deleted.
