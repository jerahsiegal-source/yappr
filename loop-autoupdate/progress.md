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

## Log

## Found, not fixed

## Blocked
