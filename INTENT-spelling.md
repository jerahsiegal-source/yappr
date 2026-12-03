# Intent: Spell it right the first time (auto-learn + screen context)

## Outcome
Yappr gets names, emails and unusual words right without me fixing them. When I do fix a word in text Yappr just pasted, it learns that spelling and uses it from then on. When the word, name or email is already on my screen in the window I'm dictating into, Yappr uses that exact spelling: "email Brian" comes out "Bryan" if that's how it's written there, and saying someone's email pastes the real address shown on screen.

## Why
I keep correcting the same words, and Yappr keeps producing things that sound right but aren't exact. That's the main annoyance left, and it's the feature I liked most in Wispr Flow. Yappr already has a dictionary, but I have to fill it in by hand, so it never keeps up. A good tradeoff: get the spelling exactly right, at nearly today's speed, without screen text being stored or sent beyond what's needed.

## Who uses it
- I want to fix a misspelled name once in the pasted text; done when Yappr shows "Added Bryan to dictionary · Undo" and spells it right the next time I say it.
- I want to dictate a reply to an email on screen; done when names and email addresses in my dictation match the ones in that email exactly.

## Done when (all must pass)
- [ ] **Learns from my fixes.** When I edit a word in text Yappr just pasted (in common apps: browser fields, Gmail, Outlook, Word, Slack, Notepad), the corrected spelling is saved to the dictionary with how it sounded, and a toast says what was added with an Undo. Evidence: in the real app, fix a word in each of those apps and see the toast and the new dictionary entry.
- [ ] **Uses what it learned.** Next time I say the word, it comes out with my spelling. Evidence: dictate it again after the fix, in the real app.
- [ ] **Doesn't learn junk.** Rewriting a sentence, deleting text, adding words, or fixing a typo I made myself doesn't create entries. Undo removes the entry completely. Evidence: a test set of real-looking edits (made up, not from my history) where only true respellings are saved; plus checking Undo in the app.
- [ ] **Uses spellings from the active window.** Names, emails and unusual words visible in the window I'm dictating into are used when what I say sounds like them. Evidence: open an email from "Bryan" with his address showing, dictate "reply to Brian at his email" style sentences; the pasted text has "Bryan" and the exact address. Covers at least Gmail in the browser, Outlook and a chat app.
- [ ] **Never forces a wrong match.** If nothing on screen sounds like what I said, the text is the same as without screen context. Evidence: eval cases where on-screen names are near but different ("Brian" said, "Brianna" on screen) stay as said.
- [ ] **Speed.** With screen context on, dictation is no more than ~0.3 s slower than today (median and slow cases). With it off, no slower at all. Evidence: before/after timing on the same set.
- [ ] **Settings.** Auto-learn is on by default with an off switch. Screen context is off by default, with an on switch that says plainly what it reads and where it goes. Evidence: screenshots of the settings page.
- [ ] **End to end.** One real session: fix a name, see it learned, then reply to an on-screen email by voice and get names and address right. Evidence: owner check.
- [ ] **No regressions.** Existing tests pass. Hand-added dictionary entries, cleanup quality, the no-AI fallback and meeting notes work as before.

Partial completion is not done. If any item cannot be met, stop and report which and why.

## Never
- Store screen text, or send anything beyond the trimmed names, emails and unusual words to the cleanup AI I already use. Nothing goes to a new service.
- Read password fields or anything typed into them, or learn words from them.
- Read windows other than the one I'm dictating into.
- Put my real dictations, screen text or dictionary in git. Test cases are made up.
- Change or paste words I didn't say (screen context only fixes spelling of what I said).
- Quit or interfere with Wispr Flow while testing.

## Stop and ask before
- Changing the AI model or provider, or anything that noticeably raises the cost per dictation.
- Going past the ~0.3 s slowdown.
- Reading anything beyond the active window (other windows, background tabs, a browser extension).

## Yours to decide
Everything not listed above: how edits are detected, how screen text is read, how matches are made, toast design, order of work. Prefer what best serves the Why.
