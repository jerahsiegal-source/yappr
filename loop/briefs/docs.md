# docs: retire the Python app and make the documentation match the Rust app

Why: the finished branch must be a Rust app someone can install, update and review. The old Python application is
still in the tree, and README, SECURITY and CHANGELOG still describe it.

- Remove the superseded Python application modules under yappr/ and the Python tests that loop/evidence/test-map.md
  and loop/evidence/update/test-map.md show as replaced. First check every mapped Rust test really exists by name;
  keep any Python test whose replacement is missing and report it.
- KEEP: the one-time Python-to-Rust upgrade bridge (yappr/__init__.py, __main__.py, update_helper.py, pyproject.toml),
  yappr/web, yappr/assets and everything packaging/, install.ps1, crates/ or the release workflow reads. Trace those
  references before deleting. Leave paths where they are.
- Remove tools/ scripts that only drive the old app. Keep what the bench, the bridge test or current evidence uses.
  The baseline stays available through git at f8eef60.
- Update README, SECURITY, CHANGELOG, docs/, crates/README.md and licence notes to what the code does now: install,
  update channels, upgrade from the Python version, development, releasing, files and credentials, network use. Check
  each claim against the code; loop/evidence/parity-inventory.md lists places the README was already wrong. Plain,
  short wording. No performance or memory numbers: leave a clearly marked `TODO(bench)` where the README had them.
- Check .github/workflows and .githooks for steps that break once the Python files are gone, and fix them.
- Write loop/pr.md: PR title and description (what changed, how it was verified, known gaps), ending with the line
  "🤖 Generated with [Claude Code](https://claude.com/claude-code)".

Limits: another builder is changing crates/, packaging/, install.ps1, crates/*/README.md and the parity inventory at
the same time, so do not edit those; report what they need. Memory on this PC is short: do not run cargo builds, the
app or anything that uses the desktop. Verify by reading, searching for dangling references, parsing the workflow YAML
and byte-compiling the Python files you keep. The orchestrator runs the full build when merging.

Report branch, commit, files removed and kept with reasons, and any claim you could not confirm in the code.
