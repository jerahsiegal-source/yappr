# Round 2, Gemini 4 Hydrogen (high), on 7e612e0
VERDICT: CHANGES, SCORE: 8/10. Confirmed the round 1 code fixes one by one and recomputed every median and p95 from all 236 trials: all match.

| ID | Level | Finding | Outcome |
|---|---|---|---|
| F1 | blocker | `done.json` all pending, final journeys missing, run report a draft, owner gates open. | fixed at finish; owner gates stay open and are named |
| F2 | should | The first start after leaving Python never shows "Yappr updated to ...". The Python helper writes its result under the clone folder's hash. | fixed: `results()` in `update/worker.rs`, test, and the real bridge journey now waits for the notice |
| F3 | should | "238 tests" does not match the log (236 passed, 5 ignored), and the update helper's own test is not in the evidence. | fixed: counts restated, helper test added |
| F4 | should | D5 lists nothing missing. | fixed in the matrix |
| F5 | nit | Case-sensitive `TZID` check and a duplicate `if`. | fixed |
