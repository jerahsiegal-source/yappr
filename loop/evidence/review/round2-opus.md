# Round 2, Claude Opus 5.5 (high), on 7e612e0
VERDICT: CHANGES, SCORE: 7/10, no blocker. Findings come from reading, except item 1, which it ran through the Python libraries.

| ID | Level | Finding | Outcome |
|---|---|---|---|
| 1 | should | A calendar's own time zone is lost when its name starts with `/`. | fixed, test |
| 2 | should | No "updated" notice after leaving Python (same as Gemini F2). | fixed |
| 3 | should | Quitting can lose a dictation still being processed. | fixed: quit waits for it, up to 120 s, test |
| 4 | should | A failed last audio write still reports "notes ready" and skips the other track. | fixed: both tracks closed, note added, test |
| 5 | should | The Google lock is held during a network request and can stall the window. | fixed, test also covers a disconnect in between |
| 6 | should | README and PR read better than the evidence (90-minute calls at 20x speed, two flagged rows). | fixed in both and in D5 |
| 7 | should | The run report contradicts the log about owner questions. | fixed |
| nits | | Clipboard restore over Yappr's own paste; a panic while starting a meeting; duplicate check; dropped error causes; test count; P396 differs by design. | all fixed |

New tests fail on the old behaviour and pass with the fix: [red and green](../fixes4/red-green.txt).
