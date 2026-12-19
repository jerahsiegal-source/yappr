# Native workspace

| Package | Responsibility |
|---|---|
| [yappr](app) | Windows tray, bar, hotkeys, UI Automation, clipboard, capture, meeting recovery, WebView2 window and update worker |
| [yappr-core](core) | Profile, credential vault, migration, retention, dictionary, cleanup, AI clients, Google sign-in and calendars |
| [yappr-stt](stt) | Parakeet transcription, audio segmentation and model lifecycle |
| [yappr-tts](tts) | Speech text preparation, Kokoro synthesis, eSpeak NG phonemes and streaming playback |
| [yappr-ort](stt/runtime) | Shared ONNX Runtime environment and Hugging Face cache access |

The app embeds [web](../yappr/web) and [artwork](../yappr/assets) at compile time. The same executable handles the tray, window, self-check and update helper modes. [Packaging](../packaging/README.md) adds a stable launcher, an asset utility and native dependencies. Use the [build and installation commands](../README.md#development) to prepare a working installation. A Cargo binary alone lacks the complete runtime layout.

## Baseline checks

The only Python package left at the root is the one-time upgrade bridge. Do not launch it as a development app. Python is still used for the secret scanner, fixtures and comparison tools. Use a baseline virtual environment with the original dependencies. From the repository root, in a fresh PowerShell session, extract the original modules to a new directory.

```powershell
$env:YAPPR_TEST_VAULT = "YapprFixture-$([guid]::NewGuid())"
$env:YAPPR_DATA_DIR = Join-Path $env:TEMP ("yappr-test-" + [guid]::NewGuid())
$env:YAPPR_TEST_CHORD = "ctrl+shift"
New-Item -ItemType Directory -Path $env:YAPPR_DATA_DIR | Out-Null
git archive -o "$env:YAPPR_DATA_DIR\base.zip" f8eef60 yappr tools
Expand-Archive "$env:YAPPR_DATA_DIR\base.zip" "$env:YAPPR_DATA_DIR\base"
$env:PYTHONPATH = "$env:YAPPR_DATA_DIR\base"
$env:BASE_PYTHON = (Get-Command python.exe).Source
cargo test -p yappr-core python_compat -- --ignored
python -m pytest tests/test_updater.py
```

Use that extracted tree as PYTHONPATH for the [voice comparisons](tts/README.md) too. The [end-to-end benchmark](../tools/bench/README.md) prepares its own baseline. Historical demo and recording scripts belong with the original tree at f8eef60.

The [regression map](../loop/evidence/test-map.md) and [updater map](../loop/evidence/update/test-map.md) refer to original test names. Three pip checks still load the old helper directly from Git. They cover changed and unchanged dependencies and rollback after pip failure. The [bridge harness](../tools/e2e_bridge.py) tests the transition to native installation.
