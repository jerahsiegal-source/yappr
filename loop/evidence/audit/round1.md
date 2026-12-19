P005 | UNPROVEN | hotkey machine is reset after Stop | in the app: hands-free, click Stop, then one chord press starts a new dictation
P009 | UNPROVEN | real microphone failure in the running app (evidence is a fixture WAV and a detached bar) | block mic access for the test app, hold the chord, capture the toast, then dictate again
P010 | UNPROVEN | no audio file on disk and nothing sent; the cited test is about capture failure | watch the data and temp folders and network bytes during one dictation
P012 | UNPROVEN | one whole pass at 15 s or less | unit or fixture: 12 s WAV with a pause at 10.5 s, assert the final text comes from the full recording, and 16 s takes the other path
P013 | DIFFERS | crates/app/src/audio.rs:301 | pieces can be cut from 10 s (Python passes segment_min_s=15, so from 15 s). Dictations of 10-15 s may transcribe a piece that the final whole-recording pass then repeats. Longer ones can be split earlier than in Python.
P014 | WRONG-CITATION | crates/app/src/audio.rs audio::tests::pauses (the app uses this copy, not the cited stt/audio one)
P015 | DIFFERS | crates/app/src/audio.rs:301 | forced cut without a pause comes at 40 s (4 x 10). Python with its 15 s minimum cuts at 60 s.
P021 | WRONG-CITATION | app5/probe.txt --keys --focus with skipped.png; runtime::integration::queued_target
P026 | UNPROVEN | last text loaded from history at startup | seed history.jsonl, start, press Alt+Shift+Z in an editor without dictating
P032 | WRONG-CITATION | app5/probe.txt session settings (encoder int8, threads=4) and --keys --net. The 0.5 s warm-up is in crates/stt/src/model.rs Model::load (source only)
P034 | UNPROVEN | a non-16 kHz file raises an error | unit test with a 44.1 kHz WAV
P059 | WRONG-CITATION | app5/tests.txt hotkeys::tests::alternate_and_reset and shortcuts
P065 | WRONG-CITATION | app4/extended.log and extended-history.jsonl (30 s give-up, pasted false)
P069 | WRONG-CITATION | app5/probe.txt --keys --focus and app5/unpasted.txt (repaste into another window)
P073 | UNPROVEN | the 0.15 s limit and the log line (only the size limit is asserted) | unit test with a past start time, plus a log check
P084 | DIFFERS | crates/app/src/paste.rs:390 | a late copy is put back only if the clipboard owner's root window is the window that had focus. Python always puts it back. Apps that own the clipboard through a hidden window (OLE apps, Chromium) would leave the late copy in place. From source, not run. The late-copy path has no test.
P091 | UNPROVEN | skipped when AI tidy-up is off (no test has the switch off with an AI available). Under 4 words and no client are in text::fast_path and text::hints, not the cited C8 | extend text::fast_path with use_llm_cleanup=false and zero calls
P095 | DIFFERS | crates/core/src/cleanup.rs:199 | the fallback works, but the AI error is discarded and nothing is logged. Python logs "LLM cleanup failed, using rules: ..." and "LLM output rejected: ...".
P100 | DIFFERS | crates/core/src/llm.rs | by design: plain HTTPS through ureq, not Anthropic's official SDK, with one fixed retry instead of the SDK's timing. No test shows the retry for Claude.
P101 | UNPROVEN | cache writes priced at 2x and recorded as cache_write | unit: usage with cache_creation tokens, assert cost and fields
P102 | UNPROVEN | the exact error texts | mock server returning 401, 429, 500, a dropped connection and a refusal
P103 | UNPROVEN | unexpected JSON raises an error. The request format itself is shown by llm::tests::python_compat in core/compat.txt | mock server returning {} with HTTP 200
P106 | UNPROVEN | unavailable without base URL or model, and the text "no API key configured" | unit table over key, URL and model
P112 | UNPROVEN | a typed key is tested without being saved | test a typed key with an empty vault, then read has_key
P114 | DIFFERS | crates/core/src/llm.rs:320 | a DNS failure from ureq reads "Dns Failed: resolve dns name ...", which matches none of the keywords. The user gets "Couldn't connect to the AI service. Check the key and try again." instead of "Couldn't reach the AI service. Check your internet connection and the service address." From source, not run. The unit test uses Python-style error text.
P117 | UNPROVEN | file bytes: UTF-8 with non-ASCII kept, indent 2 | unit: save a word such as "Zoe" with an accent and compare exact bytes
P119 | WRONG-CITATION | app5/tests.txt regression::window_roundtrip
P120 | WRONG-CITATION | app5/tests.txt regression::window_roundtrip
P122 | WRONG-CITATION | app4/probe.txt --models (summary spellings), with the cited --extended for dictation
P129 | WRONG-CITATION | app5/learned.png; app5/probe.txt --learn --native --hidden; runtime::integration::context_and_announcements
P131 | WRONG-CITATION | app5/tests.txt regression::watcher_rebases_and_undoes; profile::settled_edit_sequences
P139 | UNPROVEN | waits at most 0.25 s (the test uses a closed channel, which returns at once) | unit: a screen reader that never answers, assert the finish time
P142 | UNPROVEN | limits of 50 addresses and 400 words | unit: oversized text
P149 | UNPROVEN | pressing the shortcut again stops reading, in the app | press Ctrl+Alt+X twice and log the active state
P155 | UNPROVEN | reading starts once the voice has loaded (only the toast is tested, with a failing reader) | press Ctrl+Alt+X within 3 s of start and capture toast, then audio
P159 | UNPROVEN | ftp and bare www. addresses | add cases to text_tests
P160 | UNPROVEN | task boxes, images and HTML tags | add cases to text_tests
P162 | UNPROVEN | the approximately, at least, at most and " & " symbols | add cases to text_tests
P164 | DIFFERS | crates/tts/src/speech_text.rs:278 | the pause after a cut is 0.09 s at , ; : and 0.015 s elsewhere, not 0.06 s. Deliberate per progress.md. No test asserts any pause length.
P165 | DIFFERS | crates/tts/src/voice.rs:238 | tts_voices.npz is never written to the data folder. Voices are read from the cached .bin files. Accepted in progress.md, but the row still names the file.
P168 | UNPROVEN | the "Speed N x" toast, including when nothing is being read | press both speed keys and capture the bar
P170 | UNPROVEN | the "Paused" and "Reading" toasts | press Ctrl+Alt+P twice while reading and capture the bar
P173 | UNPROVEN | the toast "Couldn't play sound - check your speakers". The MME fallback is reader_tests::fallback, not the cited C91. Rust opens the Windows default speakers directly, not by name | unit on Playback with a missing output DLL, or a test PC with no speakers
P174 | UNPROVEN | the toast "Couldn't load the voice - see the log" (only the error signal is tested) | unit on Playback with a missing model
P180 | UNPROVEN | clicking the bar's Notes and Stop buttons toggles a meeting | click both in the fixture session
P183 | UNPROVEN | the 30-minute rule for events without an end | unit: current_event with end None at +29 and +31 min
P184 | WRONG-CITATION | crates/core/tests/storage.rs safe_unique, with app4/meeting/.yappr-meeting
P191 | UNPROVEN | the 45 s paragraph limit | unit: one speaker, continuous segments over 45 s
P196 | UNPROVEN | the 6 s toast from a device error | unit: send DeviceError through meeting::start and read the bar command
P208 | UNPROVEN | the "Finishing meeting notes..." toast, in a capture | quit during a fixture meeting and capture the bar. It lasts 6 s here and 600 s in Python, so a long wait ends with no message
P209 | WRONG-CITATION | app4/probe.txt --tray --refresh
P213 | DIFFERS | crates/core/src/calendar_watch.rs:186 | only five Windows time-zone names are known (Eastern, Pacific, Central, Mountain, GMT). Any other, such as "W. Europe Standard Time", makes the whole feed fail, so no meeting shows. A date-only EXDATE or RDATE on a timed event also fails the whole feed. The covered cases are proved by crates/core/tests/calendar.rs recurrence, not the cited C113.
P215 | WRONG-CITATION | crates/core/tests/calendar.rs timing; app4/probe.txt --tray
P216 | UNPROVEN | card text and look, no focus taken, closes after 5 minutes | calendar session: capture the card, check the foreground window, wait 5 minutes
P219 | UNPROVEN | focus time, working location and birthday are skipped; 50-event limit and order | add the three event types and two query asserts to google_tests
P221 | UNPROVEN | countdown on the running app's bar and its 30 s refresh (text and look are in platform/rust-countdown.png and bar::bar_states_and_tray) | calendar session: two captures a minute apart
P224 | DIFFERS | crates/core/src/google_auth.rs:44 | an invalid google-client.json is skipped silently. Python logs "... isn't a valid Google client file". The environment variables and the unwrapped file form have no test.
P227 | UNPROVEN | most sentences: cancelled by the user, refused, no answer, unreachable, not finished, Credential Manager. Text matches Python in source | unit table over the sign-in failures
P229 | UNPROVEN | renewal 60 s before expiry | unit: expires_in 61 and 59
P232 | UNPROVEN | 401 retry, 403, other HTTP and offline texts, redirect refusal | mock calendar server with those answers
P235 | WRONG-CITATION | app4/checks.txt api::browser_dispatch; regression::calendar_metadata_is_local_and_links_are_restricted
P237 | WRONG-CITATION | app4/probe.txt --models; regression::calendar_summary_keeps_links_local
P239 | UNPROVEN | malformed lines are skipped | unit: a bad line between two good ones
P240 | UNPROVEN | lines with an unreadable ts are kept | unit: bad ts in storage::retention
P247 | DIFFERS | crates/core/src/config.rs:92 | saved values are type-checked on load and a wrong type falls back to the default. The row says they are not checked. Accepted in progress.md.
P249 | UNPROVEN | "Unknown AI service" and nothing saved | unit: save llm_provider "x"
P262 | WRONG-CITATION | app5/tests.txt tests::model_lifecycle; app4/probe.txt --memory
P263 | UNPROVEN | the chosen microphone is used for the next dictation and meeting | choose a second input in the app and log the opened device
P266 | WRONG-CITATION | app4/probe.txt --pages (private inputs)
P271 | WRONG-CITATION | app4/probe.txt --pages and --quit --menu (visible state)
P276 | DIFFERS | crates/app/src/api.rs:61 | retention_days 3.5 is refused with "That isn't a number. Nothing was saved." The window sends a number, which Python truncates to 3 and saves.
P277 | WRONG-CITATION | regression::window_settings_persist_atomically; app4/probe.txt --tray --refresh and --memory
P283 | WRONG-CITATION | crates/app/src/pipe.rs pipe::tests::roundtrip (wrong key and "_" methods refused)
P287 | UNPROVEN | the current page is marked | read the active rail button on each page
P291 | WRONG-CITATION | app5/tests.txt regression::window_roundtrip
P296 | UNPROVEN | the text "Starts in N min" and "Starting now" | calendar session: read the Today page
P297 | UNPROVEN | "Nothing on your calendar for the next few hours." | empty .ics, read the Today page
P298 | UNPROVEN | the "Stopping notes..." and "Taking notes" toasts and the refresh after 1.2 s, from the card button | click the card button twice in the fixture session
P302 | UNPROVEN | where "Show me", "Set up" and "Connect" lead | click each with an empty profile
P304 | UNPROVEN | YESTERDAY and dated headings | seed notes and history for three days, read both lists
P305 | UNPROVEN | "writing notes..." when summary.md is missing | same seeded profile with one folder lacking summary.md
P306 | UNPROVEN | "With ...", "None." and "Open in Google Calendar" on the page | same seeded profile with an event and an empty section
P307 | WRONG-CITATION | app5/tests.txt regression::notes_list_and_reader
P310 | UNPROVEN | the toast "Couldn't write the summary: ..." | unreachable AI, click "Write the summary again"
P312 | WRONG-CITATION | app4/probe.txt --pages; regression::window_roundtrip
P313 | UNPROVEN | the empty-page button and its toast | click it with an empty profile
P319 | UNPROVEN | opening Settings at a section scrolls to it | click each section link and read the scroll position
P324 | UNPROVEN | a custom model and custom prices survive a provider switch | set a custom model, switch, read settings
P329 | UNPROVEN | the layout when Google is available | dummy google-client.json, read the Settings page
P330 | UNPROVEN | the live speed label while dragging | send an input event to the slider and read the label
P331 | UNPROVEN | the toasts for startup, update check and bar moved back | click each in Settings and read the toast
P334 | UNPROVEN | on top for 1.5 s | fresh profile: read the topmost style at 0.5 s and 2.5 s
P337 | UNPROVEN | the button reads "Check and save" with no key and "Next" with one | read step 2 in both states
P338 | UNPROVEN | the failure path shows the plain error and saves no key | mock 401 in step 2
P339 | UNPROVEN | a calendar link typed in step 3 is saved | finish the welcome with a link and read settings
P343 | WRONG-CITATION | platform/rust-handsfree.png (same bar code in the platform demo, not the installed app); bar::bar_states_and_tray
P346 | UNPROVEN | clicking elsewhere on the bar opens the window | click the bar text
P350 | UNPROVEN | "Move it back" from the bar menu (Settings is shown) | drag, choose the menu item, compare position and settings
P365 | UNPROVEN | the message body (only titles are logged) | record title and body in the update trial
P366 | UNPROVEN | both bodies, and the "run install.ps1 again" case at all | record the body, plus a unit test for rolled_back=false
P367 | UNPROVEN | the log line, and that nothing is shown | unit: result with skipped=true
P368 | UNPROVEN | the message body. The title is in app4/probe.txt | record the body
P369 | UNPROVEN | the message body | record the body
P370 | UNPROVEN | the message body | record the body
P371 | UNPROVEN | the message body, and once per version for background checks. The reason text differs, see P390 | record the body, plus a unit test with two background checks and one manual
P372 | DIFFERS | crates/app/src/update/mod.rs:290 | "You have <version>." always shows the Cargo version (0.2.0). Python shows git describe, and Rust Settings shows YAPPR_VERSION, so the notification and Settings can disagree. On the main channel it never names the commit.
P378 | DIFFERS | crates/app/src/runtime.rs:96 | every line is written "INFO yappr:", including errors and warnings, with no logger names. YAPPR_DEBUG does not exist in the Rust code.
P380 | DIFFERS | crates/app/src/startup.rs:93 | by design: the Run value is "<install>\yappr.exe", not "<pythonw.exe>" -m yappr.
P381 | DIFFERS | crates/app/src/bar.rs:849 | by design: the prompt icon is built from embedded yappr-64.png, not yappr.ico, so there is no missing-icon warning.
P383 | UNPROVEN | an invalid value counts as not set up (only missing is tested) | unit: "foo" in .yappr-update
P386 | UNPROVEN | the User-Agent and 404 as up to date (the test passes null directly) | local server answering 404 and recording the header
P387 | DIFFERS | crates/app/src/update/worker.rs:201 | internal only: main is fetched into refs/yappr-update/candidate, not refs/yappr-update/main.
P389 | DIFFERS | crates/app/src/update/worker.rs:231 | a bad version is skipped, but the reason "<label> didn't work here before; waiting for the next one" is neither kept nor logged.
P390 | DIFFERS | crates/app/src/update/worker.rs:92 | the reason text shown to users changed: "local edits", "changes of its own" and "on the branch <x>" lost "this copy has/is". Not set up reads "this copy isn't set up for updates (without git or installer)" instead of "... for automatic updates (run install.ps1 once)". "Cargo is unavailable" is new.
P391 | DIFFERS | crates/app/src/update/worker.rs:235 | an unmanaged copy without git is told "this copy isn't set up for updates (without git or installer)", not "this copy was downloaded without git". A copy made by the installer updates itself without git (by design).
P396 | DIFFERS | crates/app/src/update/mod.rs:113 | by design: no helper.py. The old yappr.exe runs as helper, with plan-<pid>.json and other plan fields. The state folder is 16 hex digits from Rust's DefaultHasher, not sha1[:10]. Rust does not promise that hash stays the same between toolchains, so a rebuilt app could lose sight of bad-versions.json.
P399 | DIFFERS | crates/app/src/update/worker.rs | by design: there are no dependencies to reinstall. Each update is a whole package.
P400 | DIFFERS | crates/app/src/update/mod.rs:158 | the self-check is stopped after 120 s, not 5 minutes. A slow PC could roll back a good update.
P402 | DIFFERS | crates/app/src/update/worker.rs:434 | helper.log gets only the final "install complete: ..." line, and some failures overwrite the file. Python logs each step. last-update.json is equivalent.
P408 | DIFFERS | install.ps1 | by design: installs the native package. No Python search, .venv, pip or editable install.
P410 | DIFFERS | install.ps1:136 | by design: the installer never moves the clone back to a release tag. It installs the latest release package.
P412 | DIFFERS | install.ps1:114 | by design: the shortcut runs yappr.exe, not pythonw -m yappr. The rest of the row matches.
P421 | DIFFERS | crates/app/src/update/mod.rs:81, crates/app/src/startup.rs:8 | YAPPR_UPDATE_*, YAPPR_FAKE_MIC, YAPPR_FAKE_MEETING(_SPEED) and YAPPR_TEST_CHORD have no MURMUR_* fallback. With only MURMUR_DATA_DIR set, the app uses that folder but takes the normal lock name, so it clashes with the real app. The cited test covers the two API key variables only.
P426 | DIFFERS | install.ps1:120 | by design: the Murmur shortcut is replaced, but the old Python package is not removed.
P427 | UNPROVEN | no audio leaves during dictation and meetings. The cited --ui run sends only text. app5 --net sampled dictation and reading, not a meeting | byte-level capture over one dictation and one meeting, with only text to the local AI
P431 | UNPROVEN | a full journey with every network use (socket sampling of two short runs) | the same capture over start, dictation, reading, meeting, calendar and update check
P435 | WRONG-CITATION | app5/probe.txt --extras (sentinel absent from profile files), app4/probe.txt --credentials, app4/native-editor.log. Google codes and tokens are covered by source reading only
P452 | WRONG-CITATION | app5/probe.txt "observed release to exact paste seconds": 0.625, 0.453, 0.718, 0.656, 0.468 (one just over 0.7, polling included), with method "rules" in app5/keys.jsonl
P457 | WRONG-CITATION | runtime::integration::capture_failures_and_recovery (bar returns to the meeting state), with the cited app4/during.*
P458 | WRONG-CITATION | app5/refused-dictation.png and refused-meeting.png (app5/probe.txt --keys --signals), with app4/selection.log for the interrupt
P463 | UNPROVEN | microphone change without restart. The other settings are in --memory, --tray --refresh and --settings | same run as P263

Counts: DIFFERS 29, WRONG-CITATION 29, UNPROVEN 73, no problem found 307.
Rows checked: 438 (every row marked pass, P001-P466 less the 28 not marked pass). Ranges not checked: none.
Each row has one line. Where a row differs and also lacks proof, it is listed as DIFFERS.
Method: read-only comparison of source, test bodies, probe scripts and saved evidence. Nothing was built, run or tested.
