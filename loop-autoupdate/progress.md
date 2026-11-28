# Work loop: Yappr keeps itself up to date

Brief: INTENT-autoupdate.md · Base: origin/main (97b5e53) · Branch: autoupdate/v1
Worktree: `Documents\Projects\yappr-autoupdate` (separate folder, so the owner's dev folder and running Yappr are untouched).

## Baseline
- `pytest -q`: 178 passed, 0 failed (8.3 s), 2026-11-28, run from the worktree with the dev folder's .venv.
- Regression check per item: full suite.
- End-to-end runs use throwaway clones in the scratchpad, a local bare repo standing in for GitHub (`YAPPR_UPDATE_URL`) and a local JSON file standing in for GitHub's "latest release" API (`YAPPR_UPDATE_RELEASES_URL`), with `YAPPR_DATA_DIR` set and the Ctrl+Shift test chord, so the owner's running Yappr and Wispr Flow are untouched.

## Gates planned
- D1 needs the owner: setting up the daily-use copy and switching the Start Menu shortcut, and a merge to main (push) so the copy has something to pull.
- D8 needs a push to GitHub to show a real CI run blocking a release.

## Decisions
- Git-based updates (move the clone to a newer commit), since Yappr already runs from a git clone in editable mode. No new download format or installer.
- Per-folder channel file `.yappr-update` (releases | main | off), written by `install.ps1 -Channel` and gitignored. Why: the owner's dev folder and daily copy share one data folder, so the channel must belong to the folder, not to settings. A folder without the file is never changed (notify only), which keeps the dev folder safe by default.
- Users follow published GitHub Releases (the API's "latest release"), not bare tags, so CI can gate them: release.yml publishes only after the Windows test suite passes.
- Fetch from the original repo URL, not `origin`, so unchanged forks update and the check never depends on how a copy was cloned.
- Only fast-forwards: the copy must be clean, on main or detached at a release, and an ancestor of the target. Anything else is notify-only.
- The install runs in a copy of `update_helper.py` (stdlib only), started after the app exits. Why: pip can't replace DLLs the running app holds, and the undo must be done by the old, known-good code, not the new code being tried.
- Health = the new app writes `healthy-<nonce>` 3 s after start; the helper waits up to 120 s, and ends a hung version with `taskkill /T` (the venv's pythonw is a launcher with the real app as its child).
- Failed versions go in bad-versions.json and are skipped until a newer one comes out, so one bad release can't loop on hundreds of machines.
- Automatic installs need 2 minutes without a hotkey and the window closed; Check now (tray or Settings) installs as soon as nothing is in use. Busy = recording, pasting, reading aloud, meeting running or its notes still being written.
- When the copy is stopping for an update, a hotkey can't start a new dictation, reading or meeting (closes the last-moment race).
- Single-instance lock gets a suffix only when YAPPR_DATA_DIR is set, so end-to-end runs can sit next to the owner's real Yappr. Normal startup is unchanged.
- Added a Check now button in Settings (the brief asked for the tray item): it was needed to drive tests with the window open, and gives the same action a second home.
- release_check.py makes the tag, pyproject version and __version__ agree, because zip downloads compare __version__ with the latest release.

## Log
- Core updater + helper + 19 unit tests (real git repos in temp folders, a stub app for the helper).
- E2E test copy at %TEMP%\yu (own venv, local repo as GitHub, file as the releases API, fake AI on :8765). main channel: changes installed ~9 s after publishing.
- Bug found by e2e: the "updated" message showed one restart late (the app read the result before the helper wrote it). Fixed: wait for the result matching HEAD.
- D2 releases channel, D3 (meeting, read-aloud, dictation), D4 deps, D5 two broken releases + recovery, D6 three modified-copy cases: all with real-app evidence (see done.json).
- Bug found by unit test: the last-moment guard didn't count meetings whose notes were still being written. Fixed.
- Bug found by e2e: Check now was silently dropped if a background check was running. Fixed (waits, then answers).
- Owner declined screen control for D7, so it was driven from inside the window; screenshots still needed.
- Full suite 206 passed.

- Review round 1 (CHANGES, 13 findings): fixed F1-F11 (F5 is part of the D1 gate), declined F12 (loop files ship on main like loop-cleanup/ui/video), F13 in handoff.
- Review round 2 (CHANGES): install.ps1 broke without git (blocker), early-start mutex, @{u} message, part-way switch. All fixed; channel block checked under EAP=Stop on zip/detached/dev folders.
- Review round 3: APPROVE. Full suite 210 passed. Branch fast-forwards onto origin/main 97b5e53.
- Stopped at owner gates: D1, D8, D9; D7 blocked on screenshots.

## Found, not fixed
- A rollback after a dependency upgrade reinstalls the old pyproject, but pip doesn't downgrade packages the new version upgraded (the old ranges usually still accept them). Rare; a full fix would need a lock file.
- Copies that are notify-only get the message once per version per app run (so again after each restart). Fine for now; could be remembered on disk.
- tools/e2e_update.py points the test copy's AI at tools/fake_llm.py, but the test copy still reads the real Google sign-in from Credential Manager (read-only calendar), the same as the real app.
- An early e2e run saved two test meetings into Documents\Yappr\Meetings (the default notes folder; the owner's real notes are in Documents\Murmur\Meetings and weren't touched). Moved to %TEMP%\yu\stray-Documents-Yappr; the tool now gives test copies their own folder.

## Blocked
- D7: needs screenshots of the Settings rows, the tray menu and a Windows notification. The owner declined screen control.
