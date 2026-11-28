# Intent: Yappr keeps itself up to date

## Outcome
When the owner merges to `main`, their own copy of Yappr is running the new code within a few hours (or right away from "Check for updates now"), without them doing anything. When the owner publishes a release, every normal install out there picks it up the same way. A bad update never leaves anyone with a broken Yappr.

## Why
The owner's priority is their own copy: they keep improving Yappr and want to use the latest version without reinstalling by hand. Others updating too is a nice extra, but the owner expects hundreds of users, so updates have to be safe as well as automatic. One bad push must not break hundreds of machines, and nobody's own changes get overwritten. If you have to choose, pick "safe and a bit slower" over "instant".

## Who uses it
- **The owner** wants their daily Yappr to follow `main`. Done when a merge to main shows up in their running app with a tray message, and their dev folder (often on a feature branch) is never touched.
- **A user who cloned the repo** wants to get each new release without thinking about it. Done when a published release installs while they're idle, and a tray message says what changed.
- **Someone with a fork, local edits or a zip download** wants to know a new version is out. Done when they see a message with a link, and none of their files changed.

## Done when (all must pass)
- [ ] **Owner's daily copy:** a separate daily-use install that follows `main`, with the Start Menu shortcut pointing at it. Settings, history, AI key and meeting notes are unchanged. Evidence: merge a harmless change to main; the running app updates on its own and shows the tray message.
- [ ] **Users follow releases:** normal installs update only to tagged releases, never to raw main. Evidence: an end-to-end run against a test repo. A new commit on main is ignored, a new tag installs.
- [ ] **Never mid-use:** an update never installs or restarts while Yappr is dictating, reading aloud or recording a meeting. Evidence: start an update during each of the three; each one finishes first.
- [ ] **Dependencies follow:** when an update changes the dependencies, they're installed before the new version starts. Evidence: an end-to-end run with a dependency change.
- [ ] **Bad update recovery:** if a new version fails to install or to start, Yappr goes back to the last working version on its own and says so. Evidence: publish a deliberately broken test release; the app recovers to the old version and keeps working.
- [ ] **Hands off modified copies:** forks with changes, copies with local edits and zip downloads are never overwritten. They get a "new version available" message with a link instead. Forks without changes update normally. Evidence: one test of each case; `git status` and file hashes are unchanged afterwards.
- [ ] **Controls:** a Settings switch turns automatic updates off. The tray has "Check for updates now", and the tray message says what changed. Evidence: clicking through the real app, with screenshots.
- [ ] **Release safety:** a release can only go out after the full test suite passes on GitHub. Evidence: a CI run that blocks a release with a failing test.
- [ ] **Docs:** the README says how updates work, how to turn them off, and the one-time manual pull for people who installed before the updater existed. There's a short changelog. Evidence: owner review.
- [ ] **No regressions:** the full test suite passes, and the hotkeys, startup and data carry-over behave exactly as before.

Partial completion is not done. If any item can't be met, stop and report which one and why.

## Never
- Overwrite, reset or discard anyone's local changes or commits.
- Touch the owner's dev folder (`Documents\Projects\Voice-to-text`) as part of an update.
- Lose or move settings, the AI key, history or meeting notes.
- Restart or install in the middle of dictation, read-aloud or a meeting recording.
- Change how the hotkeys or startup behave.
- Quit Wispr Flow (it's still running with the same Ctrl+Win hotkeys).
- Push, tag, publish a release or change GitHub settings without asking.

## Stop and ask before
- Setting up the daily-use copy and switching the owner's Start Menu shortcut over to it.
- Any GitHub change: pushing, creating the first release tag, branch protection, CI that blocks releases.
- Anything that sends data anywhere other than GitHub's normal update check.

## Yours to decide
Everything not listed above: how and how often it checks (somewhere around "at startup and every few hours"), git or downloaded releases, how recovery works, where the daily-use copy lives, message wording and the order of work. The owner's own account security (two-factor sign-in) is theirs to do; just remind them. Prefer whatever best serves the Why.
