<p align="center"><img src="branding/yappr-1024.png" alt="Yappr icon: Skip the dog, barking" width="160"></p>

# Yappr

**An open-source, local alternative to Wispr Flow, for Windows.** Starring Skip, the original yapper.

Hold **Ctrl+Win** to dictate, click **Notes** on the bar to record a meeting, or select text and press **Ctrl+Alt+X** to hear it. Speech recognition and read-aloud run locally on the CPU. AI cleanup and meeting summaries are optional.

[Watch the original walkthrough](https://github.com/user-attachments/assets/71ffa7cf-e1b3-449f-89d5-8aa980b931bd)

## Install

Use Windows 10 or 11 x64 with the WebView2 Runtime. Nothing else is needed: no Python and no Visual C++ runtime to install. For a published native release, download [install.ps1](https://github.com/jerahsiegal-source/yappr/blob/main/install.ps1) from the official repository, review it and run this in its folder.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1 -Channel releases
```

Before the first native release, use the [source build](#development). The installer fetches the release ZIP and checksum from GitHub, downloads missing speech files and runs a self-check. Open **Yappr** from Start. The launcher lives at `%LOCALAPPDATA%\Programs\Yappr\yappr.exe`.

Try dictation in the welcome window. Use the tray icon by the clock to open Settings, select your microphone or enable **Start Yappr when Windows starts**. Drag the bar to move it or right-click to hide it. Hotkeys still work.

### Updates and upgrades

- **releases** is the fresh-install default. Automatic checks run every few hours. Installation waits for idle time with the window closed and no active session. If the new build fails startup, the updater tries to restore the previous version and remembers the failure.
- **Settings → General → Update Yappr automatically** controls background checks. **Check now** and the tray's **Check for updates now** still work with that switch off. Rerun the installer with `-Channel off` to disable both kinds of checks.
- For **main**, run `install.ps1` with `-FromSource -Channel main` from a clean Git clone on main. Keep the clone and build tools. Updates build from source and require a fast-forward. Local tracked edits or a conflicting branch can leave you with a notification only. Rerun the release command above to switch back.
- **From Python Yappr**, let the old updater finish. Its one-time bridge stages and checks the native app before switching shortcuts. It needs the matching published tag unless building main with Cargo. If you have no updater, quit the old app and run the installer manually. Start from the new shortcut. Keep your old files until you verify your settings, keys and notes.
- **From Murmur**, the installer replaces the shortcut and migrates existing startup registration. On first normal launch Yappr copies legacy profile files if it has no settings yet, tries to copy missing API keys and keeps an existing `Documents\Murmur\Meetings` folder unless another path is configured.

## Hotkeys

| Keys | What it does |
|---|---|
| Hold **Ctrl+Win** | Dictate while held and release to paste |
| **Ctrl+Win**, then **Space** | Keep listening hands-free after you let go |
| **Ctrl+Win** (while hands-free) | Stop and paste |
| **Alt+Shift+Z** | Paste the last result again (if it didn't land) |
| Ctrl+Win + any other key | Ignored, so Windows shortcuts like Ctrl+Win+→ still work |
| **Ctrl+Alt+X** | Read the highlighted text aloud (no need to copy). Press again to stop |
| **Ctrl+Alt+P** | Pause / resume reading |
| **Ctrl+Alt+]** / **Ctrl+Alt+[** | Read faster / slower (0.8×–2.0×, remembered) |

If a different window has focus when the text is ready, Yappr skips the automatic paste. Click where you want the text and press **Alt+Shift+Z**.

Yappr puts your previous clipboard text back after pasting, and asks Windows not to keep dictations in clipboard history.

Other tools using the same shortcut can react too. Choose a different binding in the other tool to avoid conflicts.

## Read aloud

Choose among eight US and UK voices in **Settings → Read aloud** and use **Hear sample**. Yappr copies the selection briefly, restores clipboard text and prepares more speech as you listen. It shortens paths to filenames and links to site names, reads tables by row and skips fenced code in prose. Select code alone to hear it. Dictating stops playback.

## AI helper and spelling

In **Settings → AI helper**, choose Claude or an OpenAI-compatible service. For the latter, check the Base URL and model before entering a key. Use **Test connection** and **Save** beside the key. Other settings save automatically. The usage estimate uses your configured token prices. Your provider handles billing.

Turn off **Tidy up my dictation with AI** to use local rules while keeping AI summaries. Without a key you can still dictate, read aloud and save transcripts.

Use **My words** for preferred spellings and **Sounds like** for common mistakes. Under **Settings → Spelling**, **Learn from my fixes** watches for corrections after a paste and offers Undo. **Use spellings from my screen** is off by default. Read [what the AI provider receives](SECURITY.md) before enabling it.

## Meetings and Google Calendar

Get everyone's permission before recording. Click **Notes** on the bar, then **Stop** to finish. Yappr captures your mic and system playback, including sounds from other apps. It transcribes chunks locally and removes processed audio. Interrupted sessions can leave audio for recovery on restart.

Open **Notes** to view the timestamped transcript and summary or choose **Write the summary again** after adding a key. **Settings → Meetings** controls the notes folder, retention and calendar link. Paste a private ICS URL or [set up Google Calendar](docs/google-setup.md) and click **Connect Google Calendar**. Google takes priority over ICS. The **Meeting starting** prompt offers **Take notes** and **Not now**. A calendar event alone never starts recording.

## Files and privacy

The default profile is `%LOCALAPPDATA%\Yappr`. It contains settings, dictionary, raw and cleaned dictation history, usage estimates and logs. Keys and Google refresh tokens use Windows Credential Manager. Meeting folders under `%USERPROFILE%\Documents\Yappr\Meetings` contain `transcript.md`, `summary.md` and `state.json`. Retention defaults to 90 days for history and meeting folders. Back up anything you want to keep elsewhere. See [Security](SECURITY.md) for network and storage details.

## Resource use

Measured on one Windows 11 PC, CPU only, against the Python version. Values are medians. Your times depend on your PC. [Full results](loop/evidence/bench/paired/report.md).

| | Python | Rust |
|---|---:|---:|
| Start until the hotkey works (cold) | 0.60 s | 0.43 s |
| Key release to pasted text | 0.77 s | 0.69 s |
| Read-aloud hotkey to first sound (1.3×) | 0.66 s | 0.57 s |
| One 5-minute meeting piece | 19.7 s | 16.8 s |
| RAM, idle with the voice ready | 273 MiB | 189 MiB |
| RAM, window open | 717 MiB | 543 MiB |
| RAM, peak while dictating | 968 MiB | 865 MiB |
| RAM, peak during a 90-minute meeting | 1,552 MiB | 1,307 MiB |

RAM is the working set of every Yappr process, including the window's WebView2 processes. The 90-minute meetings used recorded audio fed in at 20 times normal speed, two per app. Memory stayed flat after the first piece.

## Development

Use stable Rust for x64 MSVC, Visual Studio C++ Build Tools with the Windows SDK, Git and PowerShell. From the repository root run the following commands. The last one installs the local build for your Windows account.

```powershell
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_DATA_DIR = Join-Path $env:TEMP ("yappr-test-" + [guid]::NewGuid())
$env:YAPPR_TEST_CHORD = "ctrl+shift"
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
powershell -NoProfile -ExecutionPolicy Bypass -File .\packaging\build.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1 -FromSource -Channel off -NoStart
```

A custom `YAPPR_DATA_DIR` alone keeps the normal Windows credential service and meetings setting. Set `YAPPR_TEST_VAULT` to a unique scratch service for tests. This also redirects the default meetings folder and startup entry. The scratch variables isolate app tests only. The installer still changes your installation and shortcuts. Use a disposable Windows account for installation tests. See the [workspace guide](crates/README.md) for baseline comparisons and [packaging notes](packaging/README.md) for update checks.

### Releasing

Move the release notes under a matching version heading in [CHANGELOG.md](CHANGELOG.md), update the workspace version and lockfile, and keep the bridge in the tagged tree. After review and Windows checks, tag the approved commit on main with `v` followed by the version. Pushing that tag triggers [release.yml](.github/workflows/release.yml). It checks ancestry, version and notes, runs tests and Clippy, builds and publishes `dist/yappr-windows-x64.zip` and its `.sha256` file.

## License

Yappr's own code is [MIT licensed](LICENSE). See [third-party notices](docs/licenses.md) for the native runtime, downloaded models and pronunciation engine.
