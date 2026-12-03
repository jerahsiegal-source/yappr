# Now

- Brief: INTENT-spelling.md · base main (now incl. #11, #12, merged in) · branch spelling/auto-learn-screen
- Phase: done (stopped at owner gate)
- Passing: D2, D3, D5, D6, D7, D9. Waiting on owner: D1 (Gmail/Slack/Outlook), D4 (real Gmail/Outlook/chat), D8 (end-to-end session) — see handoff.md checklist.
- Review: 3 rounds, all blocker/should findings fixed; accepted trade-offs listed in handoff.md.
- Next: owner restarts Yappr on this branch (install.ps1 for comtypes) and runs the checklist; then tick D1/D4/D8.
- Regression check: `.venv/Scripts/python -m pytest -q` (~2 min now with main's update tests).
- Gotchas: owner's live Yappr runs from this checkout (editable) and holds the single-instance mutex; Notepad reopens owner tabs (use scratch file); test pages keep earlier pastes (use fresh windows); evidence PNGs are gitignored.
