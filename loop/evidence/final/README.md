# Final journeys

Build 9625fe4, package SHA-256 `b9322547bf0a81eabf2fe1f38a73cc1d326b7bc070f8c578d58c181fd280bd81`, installed `yappr.exe` `371be97552c61ac9859bf0ff58f32e46155cf8bfb71ced01e837c3494160bbda`. 18 December 2026, 14:15 to 14:27. Scratch profile, scratch credential name, redirected Run and Start Menu entries. Output in `journeys/`. Every journey below passed on its first try.

| Journey | Command | Shown |
|---|---|---|
| Fresh install | `tools/app3_install.ps1` ([output](../orchestrator-final/install.txt)) | Python off PATH, shortcut and Run point at the launcher, old Murmur shortcut gone |
| Upgrade from Python | `tools/e2e_bridge.py <folder> --installed` | The real f8eef60 helper upgrades a copied synthetic profile. A package with a missing library goes back to Python. Settings, dictionary, history, usage, saved key, shortcut and Run survive both ways. The new app shows "Yappr updated to" |
| Release updates | `tools/e2e_update_rust.ps1 -InstalledPython <python>` | Waits for an open window and a running meeting, installs, restarts. Damaged, crashing and hanging updates each go back |
| Daily updates | `tools/e2e_update_main.ps1 -Installed <folder>` | Builds from a disposable source folder, switches and restarts |
| Channels, older versions | `tools/app5_channels.ps1`, `tools/fixes1_upgrade.ps1` | Channel choice kept, launcher replaced, unused versions removed, busy and unrelated folders kept |
| Read-aloud words | `tools/app4_probe.py` | Sample played on the real speakers, recorded and transcribed: every word back at 1.0x |
| Meeting and recovery | `tools/app4_probe.py`, `--fixture` | Notes and summary written, audio removed. App closed during a call: the part so far is recovered at the next start |
| Eight voices, after idle | `tools/app4_probe.py --voices` | Eight voices at 1.0x, then 2.0x after 65 s idle. 0 gaps, 0 underflows |
| 2.0x | `tools/app4_probe.py --fast` | 0 gaps, 0 underflows. The recogniser misheard the recording, see below |
| Dictation | `tools/app4_probe.py --keys` | Short tap cancelled, hold, hands-free, paste again |
| Selection | `tools/app4_probe.py --read` | Read, pause, speed, resume, dictation interrupts, clipboard restored |

**Words at 2.0x.** The recogniser mishears fast speech from both apps. The same six texts at 2.0x gave 74 errors in 724 words for Python and 79 for Rust ([transcripts](wer-2x.jsonl); `TTS_SPEEDS=2`, `tools/tts_samples.py`, `tools/tts_wer.py`). No phrase is missing from either. This check cannot prove that every word is clear to a person at 2.0x.

**Transcription quality.** [Final speech code against saved Python output](stt-final.txt).

**Earlier tries.** On 1e9c1dc two probe runs failed because of the probe: it looked for the wrong sentence after recovery and waited 65 s with a 30 s limit. The daily test first failed because Git's `tar` was picked up instead of Windows'. All three were test faults and are corrected.
