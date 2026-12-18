# Rust workspace layout

| Crate | What it owns | Python it replaces |
|---|---|---|
| `crates/core` (`yappr-core`) | settings, paths, Credential Manager, Murmur migration, storage (history, usage, meeting folders, retention), text logic with no OS dependency: local cleanup rules, dictionary, speech-text cleanup for read-aloud, learn/respelling logic, LLM clients, Google auth, calendar (ICS + Google) | config.py, storage.py, cleanup.py, speech_text.py, learn.py (pure parts), llm.py, google_auth.py, calendar_watch.py |
| `crates/stt` (`yappr-stt`) | local speech-to-text: Parakeet TDT 0.6B v2 (int8) through ONNX Runtime, load/unload lifecycle | stt.py (+ onnx-asr) |
| `crates/tts` (`yappr-tts`) | local read-aloud voice: Kokoro-82M through ONNX Runtime, espeak-ng phonemes, streaming Reader with pause/stop/speed, WASAPI playback | tts.py (+ kokoro-onnx) |
| `crates/app` (`yappr` binary) | Windows integration and the app itself: hotkeys, paste/clipboard, UI Automation, screen spellings, audio capture (mic + loopback), meetings, bar, tray, WebView2 window, named-pipe API, updater, notifications, startup | app.py, hotkeys.py, hotkey_host.py, paste.py, uia.py, screen.py, audio.py, meeting.py, ui.py, window.py, api.py, settings_ui.py, updater.py, update_helper.py |
