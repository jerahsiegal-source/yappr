Here's a quick summary of the changes I made:

1. **Fixed the paste bug** in `yappr/paste.py` — the clipboard was restored before the target app read it.
2. Updated `config.toml` so the server starts on port 8080 instead of 3000.
3. Added a retry with exponential backoff (up to 5 attempts) around the HTTP call.

To test it, run `cargo test -p yappr-tts --release` and then open https://github.com/example/yappr/pull/42 to review the diff. If the build still fails, delete the `target/` folder and try again.
