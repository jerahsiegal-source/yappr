# Changelog

Each release's notes are shown in the Windows notification after Yappr updates itself, so keep the
lines short and about what people will notice. New work goes under "Unreleased" until it's released.

## Unreleased

- Yappr now runs as a native Windows x64 app. The installer sets up local speech without Python. Existing Yappr installations can switch through a one-time upgrade.
- Read-aloud adjusts pauses between phrases and how it reads dates, numbers and money. You can still choose from eight voices.
- Release updates can install without Git. The main channel builds from a Git checkout with Rust installed.
- Fixed Start opening after a long Ctrl+Win hold. If another window takes focus, click where you want the text and press Alt+Shift+Z.
- Yappr now updates itself from GitHub. It checks every few hours and installs new versions when you're not using it. If a new version won't start, it goes back to the one you had.
- Settings → General has a switch for automatic updates and a Check now button. The tray menu has "Check for updates now".
- When you fix a name Yappr typed (Brian → Bryan), it adds your spelling to My words, with Undo. You can turn this off in Settings → Spelling.
- New, off by default: Settings → Spelling → "Use spellings from my screen" spells names and email addresses you say the way the window you're dictating into shows them.

## 0.1.0

- First version as Yappr (formerly Murmur): hotkey dictation, meeting notes and read-aloud.
