# Handoff: Yappr keeps itself up to date

**Branch:** `autoupdate/v1` (17 commits on top of origin/main 97b5e53; merges as a fast-forward). **Not pushed.**
**Worktree:** `Documents\Projects\yappr-autoupdate`. Your dev folder and your running Yappr were not touched.
**Status: stopped at owner gates.** 6 of 10 Done items pass; 4 need you (D1, D7, D8, D9).

## What was built

- `yappr/updater.py` checks GitHub every 4 hours (and on **Check now**), decides what this copy may do, and hands the install to a helper.
- `yappr/update_helper.py` (standard library only) runs from a copy outside the folder, after Yappr has quit. It moves the clone forward, installs dependencies if `pyproject.toml` changed, runs `python -m yappr --selfcheck`, starts the new version and waits for it to say it's running. If any step fails, it goes back to the old version, starts that, and skips the bad version from then on.
- Channels per install folder, in `.yappr-update` (gitignored): `releases` (default), `main` (yours), `off`. Set with `install.ps1 -Channel`.
- Only an exact copy of the repo is ever moved (clean, no commits of its own, on main or at a release). Forks with changes, edited copies, other branches and zip downloads only get a "new version is out" notification.
- Installs never happen mid-dictation, mid-read-aloud, mid-meeting, or while meeting notes are still being written. Automatic installs also wait for 2 minutes without a hotkey and the Yappr window closed.
- Settings → General: an **Update Yappr automatically** switch (shows your version) and a **Check now** button. Tray: **Check for updates now**. After each update, a Windows notification shows the release notes.
- `install.ps1`: a development folder (git hooks, or branches besides main) starts with `off`. A fresh clone on `releases` starts from the latest release, not unreleased main. It works without git (zip downloads).
- CI: `.github/workflows/release.yml` publishes a release for a `vX.Y.Z` tag only if the tag is on main, matches the version in `pyproject.toml` and `__init__.py`, has CHANGELOG notes, and the full test suite passes on Windows. `tests.yml` runs the suite on PRs and main.
- Docs: README "Updates" and "Releasing" sections, and `CHANGELOG.md`.

## Done items

| | Item | Status | Evidence |
|---|---|---|---|
| D1 | Your daily copy follows main | **gate** | Needs you: see below |
| D2 | Users follow releases | pass | Test install: main moved, the copy stayed put through 2 checks; v0.2.0 published, installed 9 s later with its notes; v0.2.1 likewise |
| D3 | Never mid-use | pass | Meeting: held from 11:53:18 until the notes were written, installed 11:54:01. Read-aloud: read finished 11:55:24.0, install 11:55:25.2. Dictation: pasted 11:56:29.20, install 11:56:29.41 |
| D4 | Dependencies follow | pass | v0.3.1 added `tomli-w` (missing before). The helper logged "installing dependencies", and the new version, which imports it, started |
| D5 | Bad update recovery | pass | v0.4.0 (won't load) and v0.4.1 (crashes on start) each went back to v0.3.1 within about 10 s, with a notification. Both are skipped afterwards; v0.4.3 installed normally. Re-checked after the review fixes (v0.5.2) |
| D6 | Hands off modified copies | pass | Local edit, own commit, zip download: each got a notification, and file hashes and git state were identical before and after |
| D7 | Controls | **blocked** | Works (switch off = 0 checks in 45 s; Check now installed v0.4.6; tray item tested), but **no screenshots**: you declined screen control |
| D8 | Release safety | **gate** | Workflow written and checked locally; needs a push to see a real CI run block a release |
| D9 | Docs | **gate** | Needs your review: README "Updates" and "Releasing", CHANGELOG.md |
| D10 | No regressions | pass | 210 tests pass (baseline 178). Hotkeys, startup and data carry-over unchanged |

## Waiting on you

1. **D1, your daily copy.** I'd do this once the branch is merged to main:
   - Clone the repo to `%LOCALAPPDATA%\Programs\Yappr` and run `install.ps1 -Channel main` there. Your settings, history, key and notes live in `%LOCALAPPDATA%\Yappr`, so they carry over unchanged.
   - Quit the Yappr running from the dev folder (while it's idle) and start the new copy from the Start Menu. The shortcut now points at the daily copy.
   - If **Start with Windows** is on, turn it off and on again from the new copy's Settings, so Windows starts the daily copy, not the dev folder.
   - Write `off` into `Documents\Projects\Voice-to-text\.yappr-update`, so the dev folder is never auto-updated even if you rerun install.ps1 there.
   - Then merge a harmless change and watch it arrive.
2. **D8:** push the branch, merge it, then try a tag whose tests fail (or that's off main) and watch the release get refused.
3. **D7:** a few screenshots (Settings → General rows, tray menu, an update notification). You can take these yourself, or allow screen control for the Yappr test copy.
4. **D9:** read the README sections and CHANGELOG.
5. **Security:** turn on two-factor sign-in for your GitHub account. Once this is merged, anything on main reaches your copy and any published release reaches everyone. Also consider protecting `main` (Settings → Branches → require the "tests" check).

## Decisions made

- Git-based updates (move the clone), because Yappr already runs from a git clone in editable mode.
- Channel belongs to the folder, not settings, because your dev folder and daily copy share one data folder.
- Users follow published GitHub Releases, not bare tags, so CI can gate them.
- Updates fetch from the original repo, not `origin`, so unchanged forks update too.
- The install runs from a copy of the old, known-good helper after the app quits, because pip can't replace files a running Yappr holds, and the undo must not depend on the new code.
- A version that failed is remembered and skipped until a newer one comes out, so one bad release can't loop on hundreds of machines.
- Added a Settings **Check now** button besides the tray item.

## Review

Independent reviewer, 3 rounds, final verdict **APPROVE**. It found and I fixed:
- **Blocker:** the undo could reset away a commit made between the check and the install. Now the helper only ever undoes its own move.
- A good release could be marked bad after a local edit or a precondition failure.
- A Yappr started mid-update was treated as a failure.
- The dev folder could get the `releases` channel if you reran install.ps1 there.
- A release tag off main could strand users.
- A race on the finishing-meetings list.
- Fresh installs ran unreleased main.
- **Blocker:** install.ps1 broke for zip downloads.
- Version parsing, slow first Check now, and no log line when the URL overrides are in effect.

Declined: removing `loop-autoupdate/` and `INTENT-autoupdate.md` from the branch. main already ships the earlier loop folders.

## Found, not fixed

- A rollback after a dependency upgrade doesn't downgrade packages the new version upgraded (the old version's ranges usually still accept them).
- Copies that only get notified see the message once per version per run (again after a restart).
- The test copy reads your Google sign-in from Credential Manager (read-only calendar), like the real app.
- An early test run put two test meetings in `Documents\Yappr\Meetings`. That folder was new and only held those two; it was moved to `%TEMP%\yu\stray-Documents-Yappr`. Your notes in `Documents\Murmur\Meetings` were untouched.
- Earlier finding, not part of this work: a timed-out cleanup can take about 8.5 s (SDK retry).

## Cross-model review prompt

> Review branch `autoupdate/v1` in `C:\Users\33goa\Documents\Projects\yappr-autoupdate` against `INTENT-autoupdate.md`, using `loop-autoupdate/done.json`, `loop-autoupdate/progress.md` and this handoff. Follow the work-loop reviewer brief: intent fit, Done list integrity, real evidence, regressions, foundations, limits, scope. Read-only. Don't start or stop Yappr. Output VERDICT plus findings ranked blocker, should or nit.

## Staging checklist (repeat by hand)

1. In the daily copy: Settings → General shows "Update Yappr automatically" with your version, and a Check now button.
2. Tray → Check for updates now → you get a notification ("up to date" or "ready").
3. Merge a small change to main → within about 4 hours (or on Check now, once you're idle) a notification "Yappr updated to main …" shows that change's title.
4. Start a dictation or meeting, then Check now → it doesn't install until you finish.
5. Turn the switch off → no automatic updates; Check now still works.
6. In the dev folder, Yappr never changes your branch or files.

Test install for repeat runs: `%TEMP%\yu` (`tools/e2e_update.py` explains the commands).
