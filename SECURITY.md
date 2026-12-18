# Security

Yappr has no telemetry or Yappr server. Speech recognition and read-aloud run on your CPU. Yappr does not upload audio or send the selection to a speech service.

## Keys and AI requests

**Save** next to the key in Settings writes to [Windows Credential Manager](crates/core/src/vault.rs). Look under Windows Credentials for the service `Yappr` and entries ending in `@Yappr`. The accounts are `anthropic-api-key`, `llm-api-key` and `google-refresh-token`. This preserves the previous Python keyring layout. Yappr keeps these values out of settings, history, usage records and logs.

`YAPPR_ANTHROPIC_API_KEY` and `YAPPR_API_KEY` override the stored Claude and OpenAI-compatible keys respectively. The corresponding `MURMUR_` names are fallbacks. Avoid putting secrets in command lines or shared scripts.

The [Rust client](crates/core/src/llm.rs) sends Claude's key in the x-api-key header to `https://api.anthropic.com`. OpenAI-compatible requests send a bearer token to **your configured Base URL**. Check it carefully before testing or changing providers. All compatible servers share the same key slot. HTTPS is required except for HTTP on localhost, 127.0.0.1 or [::1]. The client refuses redirects.

- **Test connection** sends a short test sentence. AI cleanup sends dictation text and dictionary spellings. Opt-in screen spellings can add matching names and email addresses from the target window.
- Meeting summaries and re-summaries send the transcript, dictionary spellings and attendee names. Yappr excludes calendar email fields and names containing @ from the spelling hints. Anything spoken or entered in the dictionary can still appear in the request.
- Turn off AI cleanup to keep dictation local. Leave keys unset, including environment overrides, to avoid AI requests. Provider retention and charges depend on your account.

Programs running as you can read your credentials. Use a dedicated key and set spending limits where available. Revoke a leaked key immediately at the provider and replace it. Removing a file or commit cannot revoke it.

## Local data

Protect the profile in `%LOCALAPPDATA%\Yappr` and your chosen meeting folder. The files are readable by programs with access to those folders.

- `settings.json` can contain your Google email and private ICS URL. Treat the URL like a password. `dictionary.json` holds your words and learned corrections. `history.jsonl` includes raw and cleaned dictations even when paste fails.
- `usage.jsonl` records request type, model, time, token counts and estimated cost. Review `yappr.log` and update logs before sharing them.
- Dictation audio stays in memory. Meeting audio is written under `audio` and removed after successful processing. Recovery may need leftover files. The transcript, summary and `state.json` can contain names, addresses and meeting links. A synced notes folder can upload **audio as well as notes** through your sync provider.
- Retention removes old dictation history and whole meeting directories. Unfinished meetings get up to 30 extra days. Keep unrelated files outside those directories.
- Clipboard restoration cannot prevent other programs seeing a copy. Yappr marks dictation pastes to exclude them from Windows history and cloud sync. Copying a selection for read-aloud can still expose it to clipboard history or sync.
- Correction learning uses Windows UI Automation on the pasted field and saves learned words. Screen spellings use the target window for the current dictation. Both avoid password fields. Disable either in **Settings → Spelling**.

## Calendar

[Google sign-in](crates/core/src/google_auth.rs) opens Google's page at accounts.google.com in your browser. It requests `openid email` and `calendar.events.readonly`. The callback uses a random local port on 127.0.0.1, state and PKCE. Token exchange, refresh and revocation use oauth2.googleapis.com. Calendar requests use www.googleapis.com. These requests refuse redirects. Short-lived access tokens stay in memory.

**Disconnect** clears the local sign-in and requests revocation. If offline or unsure, remove access at [Google Account connections](https://myaccount.google.com/connections). Protect your [desktop client file](docs/google-setup.md) and keep it out of Git.

The [ICS reader](crates/core/src/calendar_watch.rs) fetches the calendar link you supply when Google is disconnected. Use HTTPS. Webcal links are converted to HTTPS, but explicit HTTP links can expose the private URL and events.

## Downloads and updates

Trust the source before installing, especially forks. Modified builds can access your keys. The installer and updater use GitHub for releases and checksums. A matching checksum checks integrity but cannot protect against a compromised publisher. The main channel builds upstream code locally and can fetch Cargo dependencies. Installation also downloads eSpeak NG from GitHub. Missing model files come from Hugging Face. See [component notices](docs/licenses.md).

## Contributors and reporting

Never commit credentials, private calendar links, client JSON, recordings, profile data or personal paths. With Python available, enable the staged scan using `git config core.hooksPath .githooks`. The hook skips scanning if it cannot find Python. Run `python tools/scan_history.py --staged` before committing. [Secret scan CI](.github/workflows/secret-scan.yml) runs `python tools/scan_history.py` over Git history on pushes and pull requests.

Report security problems privately through **Security → Report a vulnerability** on GitHub. Please avoid public issues for undisclosed vulnerabilities.
