# Handoff: Spell it right the first time

Branch `spelling/auto-learn-screen` (from `main`, with `main`'s auto-update work merged in). Not merged, no PR.

## Summary
- **Learn from my fixes** (on by default). After Yappr pastes, it watches that text box for up to 2 minutes, only while the box keeps focus. When you respell a name or term it typed ("Brian" → "Bryan") and stop typing for 3 seconds, the new spelling goes into My words, and the bar shows "Added Bryan to dictionary · Undo". It reads the box through Windows UI Automation and never reads password fields.
- **Use spellings from my screen** (off by default; Settings → Spelling). When you start talking, Yappr reads the window you're dictating into, only the page or document itself (not other browser tabs, the address bar or toolbars), and keeps the names and email addresses in memory for that one dictation. A name the speech engine wrote with a different spelling of the same name ("Brian"/"Bryan", "Eric"/"Erik", "McKenzie"/"Mackenzie") takes the on-screen spelling. An address you say out loud ("bryan dot kim at example dot com", even heard as "brian.kim at example.com") becomes the exact on-screen address. Only the spellings it actually used go to your AI.
- New files: `yappr/uia.py`, `yappr/learn.py`, `yappr/screen.py`. Changed files: cleanup, app, bar toast (Undo button), settings, API (dictionary edits are now one locked step), Settings page. New dependency: `comtypes`.

## Done items
| Item | Status | Evidence |
|---|---|---|
| D1 Learns from my fixes | **Waiting on you** for Gmail, Outlook and Slack | Notepad, Chrome text box, Chrome rich editor (Gmail-style) and Word each learned the fix, showed the toast and undid it (`try_learn.py`, D1-recheck.txt). Bar toast with Undo: D1-bar-toast.png. Classic Outlook only shows its setup wizard on this PC, Slack opened blank, and real Gmail would mean typing into your account. |
| D2 Uses what it learned | Pass | D2-check.txt: in Notepad, dictated "Brian", fixed it to Bryan, and the next dictation pasted "Bryan said the deck looks great." |
| D3 Doesn't learn junk | Pass | 56 tests, including every case from three review rounds (plurals, tenses, possessives, contractions, synonyms, British spellings, your own typos, emphasis caps, email edits, other people's names, half-typed words, slip-then-fix chains, Undo of hand-added entries) |
| D4 Uses spellings from the active window | **Waiting on you** for real Gmail, Outlook and a chat app | Real pipeline (Yappr's voice → speech-to-text → screen read → cleanup → paste) on local Gmail-style and chat-style pages: Bryan, Mackenzie, bryan.kim@example.com and c.moore@example.com came out exact, and "Tom and Dan" was unchanged (D4-mail.txt, D4-chat.txt) |
| D5 Never forces a wrong match | Pass | 45 tests: 25+ near misses stay as said (Tom/Tim, Dan/Dean, Ann/Anna, bottle/Battle, Mark the date/Marc, dan@ vs dana@…). An unrelated screen leaves both the text and the AI prompt identical. |
| D6 Speed | Pass | Cleanup median with screen context on vs off: −0.03 s, slow cases +0.15 s (40 each way). Window reads take 0.03–0.6 s and happen while you talk; a paste waits at most 0.25 s for one. |
| D7 Settings | Pass | Settings → Spelling, screenshots in light and dark (D7-settings-*.png, local only). Test: learn on, screen off by default, and both save. |
| D8 End to end | **Waiting on you** | See the checklist below |
| D9 No regressions | Pass | 317 tests passed after merging `main` |

## Not done, and why
D1, D4 and D8 need your live Yappr running this branch, plus your real Gmail, Slack and Outlook. Your Yappr was running throughout, and Windows allows only one Yappr at a time, so I didn't stop it to run a test copy.

## Decisions made
- UI Automation (`comtypes`) instead of screenshots/OCR: it reads text directly and can tell which boxes are password fields.
- "Said out loud" means you say the address; "his email" without saying it would add words you didn't say (a Never).
- **Owner confirmed (review, 2026-12-03):** addresses stay exact-match. The part after the @ must be exactly what you said, and only spelling variants are allowed before it. "his email" inserts nothing, and a badly misheard address is left as said.
- Only name-like spellings are learned: the new spelling needs a capital letter that isn't just the sentence start, inner capitals or a digit. Lowercase word fixes never teach anything.
- Screen matching only accepts real spelling variants (y/i, c/k, ph/f, silent h, doubled letters, -ie/-ei, Mac/Mc) and exact addresses. **Trade-off:** a badly misheard name or address ("Kitlin" for Caitlin, "m.lo at exampel.com" for m.lowe@example.com) is left as said, and Sean/Shawn isn't treated as the same name. Fuzzier matching was what turned Tom into Tim and dan@ into dana@ in review round 1.
- When two on-screen spellings or addresses both fit, Yappr doesn't guess.

## Found, not fixed
- Lowercase unusual words on screen ("kubectl", "nginx") aren't used, only names and capitalised or camel-case terms.
- If you say an address that is itself on screen in an odd way ("we met at example dot com" with met@example.com showing), it becomes that address. This is rare.
- With both kim@example.com and bryan.kim@example.com on screen, saying either one leaves the text as said.
- A name fix to a near name one letter longer ("Dan" → "Dana") is learned; Undo covers it.
- Already in `main`: a counted-out list sometimes gets an invented lead-in sentence from the cleanup AI.
- Already in `main`: `test_huge_selections_clean_quickly` is timing-sensitive and fails now and then.

## Final check (recommended before merging: this reads other apps' text)
Run `/review` on branch `spelling/auto-learn-screen`.

## Staging test checklist (D8, about 10 minutes)
1. Quit Yappr from the tray, run `.\install.ps1` (it installs `comtypes`), and start Yappr from the Start menu.
2. **Learn:** in Gmail, Slack and Outlook (if you use it), dictate a sentence with a name and fix the name by hand. Within about 3 s you should see "Added … to dictionary · Undo". Try Undo once, then check My words.
3. **Use it:** dictate the name again. It should come out your way.
4. **Junk check:** fix a plural or a typo in a pasted sentence. Nothing should be added.
5. **Screen:** turn on Settings → Spelling → "Use spellings from my screen". Open an email from someone whose name has an unusual spelling, click Reply, and dictate a sentence that uses their name and says their address. Both should come out exactly as on screen. Do the same in a Slack DM.
6. **Speed:** dictations should feel as fast as before.
