# Observation contract

Append UTF-8, one event per line, to the configured log in the scratch data directory.
Flush immediately. Baseline timestamps use local YYYY-MM-DD HH:MM:SS,mmm.
The runner matches message substrings in the new portion of the file, uses
the observer's performance counter for elapsed times, and retains matching
INFO lines with the following logger names. Do not rotate within one trial.

| Logger | Exact message template | Meaning |
|---|---|---|
| yappr | `Yappr started` | Bar constructed, tray and hook startup requested. No first-paint assertion. |
| yappr | `hotkey %s (recording=%s, pending=%d)` | Dispatch before handling. Events used are start, read and read_pause. Recording is True/False and pending is the count. |
| yappr | `window opened (%s)` | Child launch requested, page today. The driver checks DOM readiness separately. |
| yappr.tts | `voice model loaded in %.1fs` | After warm-up synthesis. |
| yappr.stt | `STT model loaded in %.1fs` | Diagnostic, after warm-up recognition. |
| yappr.stt | `STT model unloaded (idle)` | After model release and collection. |
| yappr | `dictation %.1fs audio -> ready in %.2fs (stt %.2fs, %s)` | Audio duration, release-to-text-ready, STT duration, rules or llm. Emit after paste attempt. The editor independently timestamps insertion. |
| yappr.tts | `read stopped at %.1fx: %d chars, %d chunks, first audio %.3fs (first synth %ss), gaps %d (%.2fs), device underflows %d` | Speed, cleaned characters, synthesized chunks, callback first audio, first synth seconds, underrun count, underrun seconds and device underflow count. Natural end uses finished instead of stopped and does not satisfy a stop trial. |
| yappr.meeting | `meeting chunk %d transcribed (%d+%d segments)` | Zero-based chunk, mic and system segment counts after transcript/state writes and audio deletion. |

No hook-ready line exists. The helper emits ready on a private pipe and
the parent discards it. Startup probes dispatch a cancelled Ctrl+Shift tap.
Pause and resume have identical dispatch messages. Actual sound transitions
come from the default WASAPI loopback, never from dispatch or synthesis time.

## Non-log interfaces required of the candidate

Use the same settings.json, .onboarded marker, environment hooks and fake
capture behavior as f8eef60. In particular support YAPPR_TEST_CHORD,
YAPPR_FAKE_MIC, YAPPR_FAKE_MEETING (mic.wav and sys.wav at 16 kHz mono),
YAPPR_FAKE_MEETING_SPEED, YAPPR_TEST_OPEN_WINDOW=today and the test-only
YAPPR_WINDOW_TEST_DIR file bridge. The latter consumes a numbered .js,
writes .out JSON with ok and value, then deletes the .js. The Today page
must expose window.pywebview.api, #mt and api('toggle_meeting') or adapt
the test bridge to recognize the equivalent readiness and toggle requests.
Write history.jsonl with text and pasted for each dictation before the
dictation timing entry. The editor hash must match the accumulated text.
Honor YAPPR_API_KEY and local OpenAI-compatible settings. Test profiles
must bypass credential access, imports and autorun migration.

Under meetings_dir create one subfolder, state.json before capture,
audio/mic_0001.flac at the next five-minute boundary, and transcript.md
and summary.md. Final state must have finished=true, failed_chunks=[] and
no error. There is no baseline queue-start or stop-received event.
The measured first chunk includes monitor scheduling and any queue delay.
Finalization includes the test bridge's polling interval (up to 200 ms
before dispatch), pending transcription, carry, local summary and cleanup.
