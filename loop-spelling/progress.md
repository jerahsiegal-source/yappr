# Progress: INTENT-spelling.md

Base: main @ 97b5e53. Branch: spelling/auto-learn-screen.
Baseline (2026-12-03): 177 passed, 1 failed (tests/test_speech_text.py::test_huge_selections_clean_quickly, a timing test, fails on main too).
Regression check per item: `.venv/Scripts/python -m pytest -q` (13 s, so the full suite runs every item).

Size guesses: D1 new yappr/learn.py ~200 lines + uia.py ~150 + app hook ~30 + clickable toast ~40. D2 none beyond D1 (dictionary already used). D3 tests ~120. D4 new yappr/screen.py ~150 + cleanup hook ~30. D5 tests ~60. D6 timing script ~60. D7 settings + web UI ~60. D8 owner. D9 suite.
Helpers: none; tightly linked changes in a codebase already mapped.

## Decisions
- State folder is loop-spelling/ (matches loop-cleanup/ etc.), tracked in git like the others.
- Read other apps' text with Windows UI Automation through `comtypes` (new dependency, pure Python, widely used); no screenshots/OCR, so password fields can be skipped by their IsPassword flag.
- "Said out loud" email = the speaker says the address (maybe mangled: "bryan dot kim at example dot com"); Yappr swaps in the exact on-screen address. "his email" without saying it would add words not said, which the Never list forbids.
- Screen read starts when dictation starts, in the background, so it costs ~nothing at paste time.

## Found, not fixed

## Blocked

## Log
- D1/D3 built: yappr/uia.py (UI Automation reader), yappr/learn.py (diff + watcher + dictionary add/undo), Undo button on bar toasts, settings learn_from_edits (on) / screen_context (off).
- D1 real-app runs (tools/try_learn.py, throwaway dictionary): Notepad (scratch file), Chrome textarea, Chrome contenteditable (Gmail-style), Word: all learned "Bryan"/"Caitlin", toast fired, Undo emptied the dictionary.
- D1 gaps: classic Outlook only shows its first-run wizard on this PC; Slack opens blank (not signed in / stuck); real Gmail would mean typing into the owner's account. -> owner check in the end-to-end session.
- Notepad restores the owner's open tabs: test only in a scratch file. Evidence screenshots show other windows, so loop-*/evidence/*.png is gitignored.
- D3 pass: 28 tests (8 respellings, 13 non-learning edits, own-typo outside paste, settle-while-typing, Undo, off switch). Full suite 206 passed.
- D4/D5 built: yappr/screen.py (terms from the foreground window, sound-alike matcher, spoken-email matcher with letter names), Cleaner.clean(raw, screen), App reads the window at dictation start and waits at most 0.25 s for it.
- Can't run a sandboxed Yappr next to the owner's live one (single-instance mutex), and stopping theirs isn't mine to do. Real-app checks run Yappr's real pipeline from tools/try_screen.py (Kokoro voice -> Transcriber -> ScreenReader -> Cleaner -> paste).
- D4 runs: Gmail-style page: "Brian"->"Bryan", "Kitlin"->"Caitlin", "bryan dot kim at example dot com"->bryan.kim@example.com, "see.more at example.com"->c.moore@example.com (after adding letter names, attempt 2 of that case). Chat-style page: "Sean"->"Shawn", "McKenzie"->"Mackenzie", "m.lo at exampel.com"->m.lowe@example.com.
- Only on-screen terms that would change a said word (plus emails when an address is said) go to the AI; unrelated screens leave the prompt byte-identical (test).
- D5 pass.
- D6 pass: cleanup median on-off -0.03 s, p90 +0.15 s (40 each way, alternating); window reads 0.03-0.55 s during talk; 0.25 s cap at paste.

## Found, not fixed (appended)
- Pre-existing: a counted-out list ("first... second... third...") sometimes gets a made-up lead-in sentence from the cleanup AI ("To fix the login bug, ship the update, and tell the customers:"). Same with screen context off.
- Pre-existing: tests/test_speech_text.py::test_huge_selections_clean_quickly is timing-sensitive and fails now and then.
- D7 pass: new Settings > Spelling section with both switches; screenshots light/dark; test for defaults and saving. Wording points to "My words" (the dictionary page name in the window).
- D1: bar toast rendered (D1-bar-toast.png) and Undo click runs the undo and closes the toast.
- D2 pass (Notepad, real pipeline). D9 pass (227 passed).

## Review round 1 (fresh reviewer, VERDICT: CHANGES) -> fixes
- F1 fixed: learning needs a name-like spelling (a capital that isn't just the sentence start, inner caps or a digit); plurals/tenses/possessives (suffix check), contractions, emails, synonyms, regional spellings and the user's own lowercase typos teach nothing. 15 new NO_LEARN cases from the review.
- F2 fixed: settle 3.0 s and leaving the box only counts settled text; a word learned earlier in the same watch that disappears (half-typed "Bry", slip "Brain") is undone and the later spelling is learned from the word as heard. Watcher tests for both.
- F3 fixed: replaced the vowel-blind key with real spelling variants only (y/i, c/k/ck, ph/f, silent h, -ie/-ei, doubled letters, Mac/Mc); only capitalised words (names) change; email addresses must match letter for letter after those variants (no ratio). The review's 20+ near misses are now tests and stay as said. Trade-off: badly misheard names/addresses ("Kitlin" for Caitlin, "m.lo at exampel.com") are left as said.
- F4 fixed: the AI only gets the spellings Yappr actually used (screen_fix returns them), so "Mark"+"Marc" sends nothing and "at work" sends no address.
- F5 fixed: Undo puts back aliases taken off a hand-added entry (test).
- F6 fixed: window_text reads only Document subtrees when there are any (web page, email, Word doc), else skips tabs/toolbars/menus/title bars. Checked live: a two-tab test window read only the active page; other tab, address bar and buttons absent (evidence/F6-tabs.txt).
- F7 fixed: Store.update_dictionary does read-modify-write under the store lock; learner, Undo and My-words add/remove use it.
- F10 fixed (lock around comtypes generation). F11 fixed (poll every 1.5 s after the first 20 s).
- F8, F9 (lowercase unusual words like "kubectl" not used), F12: noted, not changed.
- Re-ran real pipeline: chat page "McKenzie"->"Mackenzie"; mail page Bryan, bryan.kim@example.com, c.moore@example.com exact, "Tom and Dan" unchanged.
- Gotcha: test pages collect my earlier pastes; with both spellings on screen Yappr (correctly) won't choose. Use fresh windows.

## Review round 2 (CHANGES, no blockers) -> fixes
- R1 fixed: caps-only changes to everyday words ("not" -> "NOT") aren't learned; "nasa" -> "NASA" still is.
- R2 fixed: a name at the start of a sentence or of the paste is learned ("Brian said hi." -> "Bryan"); only everyday words are refused there.
- R3 fixed: no more auto-undo when a learned word disappears. An earlier learning is replaced only when the user respells that same word again (judged against the word as heard), and Undo can't run twice. An unlearned one-word swap (half-typed "Bry") keeps the original as the baseline.
- R4 fixed: at a sentence start, words that are also everyday words/names (mark, ray, rob, bill, will...) stay; mid-sentence everyday words never change.
- R5 fixed: when two on-screen addresses each fit a stretch of the words before "at", nothing changes.
- R8 fixed: name-to-name edits need ratio >= 0.65 (Brian->Bryan, Shawn->Sean yes; Brian->Bruno, Kaitlyn->Katie no).
- R6 (exact odd matches like "met at example dot com" with met@example.com on screen) and R7 (Sean/Shawn not matched on screen) accepted, noted for owner.
- Suite 278 passed; Chrome rich editor re-check learned Bryan with toast and Undo (D1-recheck.txt).

## Review round 3 (CHANGES: one should) -> fixes; review closed (3-round cap)
- N1 fixed: a non-spelling word swap ("sent" -> "send", "deck" -> "slides") no longer blocks a name fix in the same paste: respellings skips swaps that aren't spellings, and the old baseline is kept only for a half-typed-looking word (shorter, same first letter). Tests fail on 7e4dac3 (N1-base-fail.txt), pass now.
- N4 fixed: the learner's record of recent learnings is guarded by its lock.
- N2 (both kim@ and bryan.kim@ on screen -> left as said), N3 (Dan -> Dana learnable; Undo covers it): accepted, noted for owner.
- Suite 280 passed; Chrome editor re-check learned Caitlin, toast, Undo.
