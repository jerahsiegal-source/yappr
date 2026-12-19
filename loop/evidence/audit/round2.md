P005 | OK | fixes2/handsfree.png; probe.txt --speech "hands-free Stop" pasted text, then "one subsequent hold" with a fresh hotkey start/stop
P010 | NOT-SHOWN | (still pending, correctly) no short-lived audio file or connection: the trace only sampled every 80 ms | event-level file and network trace over one dictation
P012 | OK | probe.txt --segments: one submission of 192000 samples for 12 s; runtime.rs stop() duration<=15 uses full_audio; audio::fixes2_whole covers the 15 s boundary
P013 | OK | probe.txt --segments: 246400 samples submitted 1.4 s before stop, 25600 tail, sum 17.0 s, parts pasted joined by a space (17 s fixture STT, not the planned 40 s)
P015 | OK | audio::tests::pauses: none at 60 s, cut one sample later; segment_cut is the function the recorder calls
P026 | OK | probe.txt --seeded "startup Alt+Shift+Z Fixture dictation 0."; failed paste kept: app5/probe.txt:209 and integration::queued_target
P034 | OK | audio::fixes2_wav (44.1 kHz gives "expected 16 kHz WAV"); Wav::new is the recorder's path; installed runs use the WAV as mic
P072 | NOT-SHOWN | (still pending, correctly) image put back after a dictation in the installed app; paste::tests::roundtrip covers DIB, files, RTF, HTML and privacy formats on an isolated station | copy an image, dictate, compare the clipboard image
P073 | OK | paste::tests::roundtrip: expired start keeps text, drops the custom format, logs "partial clipboard snapshot"; paste.rs:74 MAX 32 MB, :146 150 ms
P077 | OK | paste::tests::clipboard_failures (writes new, then old) and roundtrip (failed reopen returns false, original text back)
P080 | OK | paste::tests::clipboard_failures: exactly 50 waits of 10 ms
P084 | DIFFERS | crates/app/src/paste.rs:812 (late_owner), :416-426 | Python restores after any late copy within 2 s. Rust restores only if the clipboard owner is the same root window or same process AND Windows saw no input of any kind since the copy attempt. Moving the mouse, or releasing Ctrl/Alt/X after the attempt ends, leaves the late copy on the clipboard; so does an app whose clipboard owner is another process. The same-process hidden-window case is fixed and tested. No installed late copy was observed (--speech shows only the immediate restore)
P091 | OK | text::fixes2_off (switch off, zero calls), text::fast_path, text::hints
P095 | OK | text::fixes1_private_warnings, llm fixes2_private_categories and connection_test_and_timeout. Test only: no installed bad-key dictation, but Cleaner is the shipped path
P101 | OK | llm::tests::messages (ttl 1h, cache_read 1200 and cost) and fixes2_provider (cache_write 1000000 at 2x)
P102 | OK | llm::tests::fixes2_provider: 401, 429, 500, refusal and dropped connection texts; fallback in text::fallback
P103 | OK | llm::tests::openai, fixes2_provider ({} gives "unexpected response"), core/compat.txt:13 python_compat
P106 | OK | llm::tests::fixes2_provider last loop: key, model, base each cleared; "no API key configured"
P112 | OK | probe.txt --fixes2 "without typed/saved key ... Add your key first."; 401 line has_key False; vault asserts in connection_test_and_timeout
P114 | DIFFERS | crates/core/src/llm.rs:295-303 | "network error" and "io error" are matched before the timeout texts, so a real ureq timeout ("Network Error: timed out reading response") says "Couldn't reach the AI service..." instead of Python's and the row's "The AI service took too long to answer. Check your internet connection and try again." fixes2_network and connection_test_and_timeout assert the wrong text. c9ba49b gave the right text for "timed out". The brief's Part A line asked for this, against the row. DNS, refused and TLS are right
P117 | OK | storage::fixes2_dictionary: exact bytes with a non-ASCII word, indent 2, file written by Store; atomic_write in source
P139 | OK | integration::fixes2_screen_wait (240-600 ms with a reader that never answers), context_and_announcements; 1500 ms budget at uia.rs:194
P140 | OK | probe.txt --document2 (252028): only FixtureDocumentVisible present, password/toolbar/tab/menu/title absent, 7-character cap; uia::fixes2_document_limit, privacy, document_scope
P142 | OK | text::fixes2_limits (50, 400), text::screen_cases
P149 | OK | probe.txt --speech events: 828 chars selected, reader active=true, second hotkey read, "read stopped", active=false
P155 | OK | fixes2/read-first.png "Loading voice..."; probe.txt --speech: model loaded 09:13:54.220, first audio 1.519 s after the press at 53.051
P159 | OK | text_tests::fixes2_markup (ftp, www., port), test_urls_become_site_names
P160 | OK | text_tests::fixes2_markup (task boxes, image, HTML), test_markdown_symbols_not_read, test_markdown_links_to_files_read_link_text
P162 | OK | text_tests::fixes2_markup, test_arrows_emoji_and_snake_case, test_comparisons_and_spaced_slashes, test_programming_symbols_read_sensibly
P168 | OK | fixes2/speed-up.png "Speed 1.4x", speed-down.png "Speed 1.3x" after reading stopped, saved values in probe.txt; reader_tests::speed; runtime.rs 1.2 s
P170 | OK | fixes2/paused.png, resumed.png; probe.txt "bar Paused for 1.2s", "bar Reading for 1.2s"; reader_tests::pause (silence, then resumes)
P173 | NOT-SHOWN | (still pending, correctly) both outputs failing in the app, and a long device name; Rust opens the Windows default, not a name match | disposable PC with no usable speakers, capture the toast
P174 | OK | reader_tests::missing_model (stops, error set) and integration::fixes2_output (exact toast). Two halves: the link is the string "Voice synthesis failed" at tts/reader.rs:338 and app/engine.rs:260, which I read but no test covers
P180 | OK | fixes2/notes-button.png, stop-meeting.png, probe.txt "Notes and Stop toggled meeting"; card buttons in --fixes2; tray app4/probe.txt:532-533
P183 | OK | calendar::fixes2_skipped (29 and 31 min without an end), calendar::timing, runtime::double_click_and_calendar_start, app4/probe.txt:568
P191 | OK | meeting::fixes2_paragraph (second paragraph at 45 s), regression::speaker_echo_and_paragraphs
P196 | OK | audio::tests::reconnect_deadlines (DeviceError, note, retry after 30 s) and integration::fixes2_device_error (text, 6 s). The arm joining them, meeting.rs DeviceError => device_error, I read in source only
P208 | OK | fixes2/finishing.png, probe.txt --finish2 "quit waited 4.05 summary ready True"; integration::fixes2_notice 600 s
P213 | OK | probe.txt --calendar2 (W. Europe time, one broken event, count logged without its title), fixes2/prompt.png; calendar::recurrence, outlook_future_override; http feed fetched in --trace2. webcal read in source (calendar_watch.rs:154-159)
P216 | NOT-SHOWN | "Untitled meeting" for a blank title and the 48-character cut (bar.rs:822-828 matches Python, but nothing tests or shows it). The rest is shown: prompt.png, foreground unchanged, visible at 296 s, closed at 300.2 s | a feed with no SUMMARY and one with a 60-character title, capture both cards
P219 | OK | calendar::google_filter_and_metadata (all skipped types, room, both link sources); refresh_revocation_and_source_preference (singleEvents, orderBy, maxResults 50)
P221 | OK | fixes2/countdown-first.png "in 1 min", countdown-second.png "now" 62 s later; title cut at bar.rs:811 test; 30000 ms timer
P224 | OK | google fixes2_client_environment, client_discovery (raw and wrapped), integration::fixes2_client_warning; probe.txt "Google absent True" and "Google configured"
P225 | NOT-SHOWN | (blocked, correctly) the live browser sign-in | Connect with a Google test account
P227 | OK | google fixes2_sign_in, fixes2_sign_in_failures, partial_grant: every sentence asserted and equal to f8eef60
P229 | OK | google fixes2_expiry (61 s kept, 59 s renewed), connect_pkce_wrong_state with a scratch Credential Manager entry; USER const "google-refresh-token"
P230 | NOT-SHOWN | (blocked, correctly) email saved and shown after a live connect | same live sign-in
P232 | OK | google fixes2_calendar_http: 401 retried with the new token, 403, 500, 302 not followed and reported as offline, as Python does
P233 | NOT-SHOWN | (blocked, correctly) confirm, revoke and toast on a live account | disconnect the live test account
P234 | NOT-SHOWN | (blocked, correctly) pending row, Cancel, polling and toast | leave live consent pending, cancel, then finish
P239 | OK | storage::fixes2_malformed, history_roundtrip
P240 | OK | storage::fixes2_malformed (bad ts kept after purge at 90 days), retention
P249 | OK | api::fixes2_settings "Unknown AI service" (error, so nothing saved), regression::field_contract
P268 | NOT-SHOWN | (blocked, correctly) email returned only while connected, set and cleared by a live account; not editable is shown by regression::field_contract | same live sign-in
P276 | OK | api::fixes2_settings (3.5 saved as 3, "3.5" refused), settings_are_atomic_and_restrict_editable_fields; the three sentences read at api.rs:47-56, identical to Python
P278 | OK | fixes2/taskbar.txt (one button for both processes; same app id set in main.rs:10), app5/probe.txt:857-860, app4/probe.txt:447-448, probe.txt "selectable"
P287 | OK | probe.txt "rail" lines (one current page for each of four), "rail geometry" (settings at 630), "brand"
P296 | OK | probe.txt --calendar2 "CET Today" (Starts in 1 min) and "later Today" (Starting now)
P297 | OK | probe.txt "connected empty" and "empty checklist"
P298 | OK | probe.txt toasts "Taking notes", "Stopping notes...", each followed by "card refresh"; app.js unchanged since f8eef60
P302 | OK | probe.txt "Get set up 2 of 3 / 0 of 3", "Show me Step 1 of 3", "setup destination ai / meetings"; app4/probe.txt:452 hidden
P304 | OK | probe.txt --seeded lists: TODAY, YESTERDAY, MON, DEC 14, first item open in both modes
P305 | OK | probe.txt --seeded "seeded meetings" (newest first, 1 min, 1 next step, writing notes...); regression::notes_list_and_reader
P306 | OK | probe.txt --seeded: With Ada and Lee, None., Review., three buttons; done/to do labels app4/probe.txt "collapsed"
P310 | OK | probe.txt --seeded "Writing...", "Couldn't write the summary: ..."; app4/probe.txt "Summary updated"
P313 | OK | probe.txt "empty notes", toast "Taking notes"
P319 | OK | probe.txt "settings sections" and six "scroll" lines (last one is at the page end, in view)
P324 | OK | probe.txt "switch custom" keeps fixture-model, 7, 17; app4/probe.txt "provider #prov" defaults
P329 | OK | probe.txt --seeded "Google configured"; "Google absent True"; app4/empty-settings.txt without Google
P330 | OK | probe.txt "read settings" (8 voices, 0.7, 2, 0.1) and "speed input 1.7x"; clamp in regression::field_contract
P331 | OK | probe.txt toasts (both startup texts, Checking for updates, Bar moved back), --trace2 "general settings" and "microphone labels"
P334 | OK | probe.txt "visible after launch ... topmost True", "topmost cleared after visible 1.5"; 0.6 s timer read in source
P337 | OK | probe.txt "empty key" (Check and save) and "saved key Next"; app4/probe.txt "provider #wprov"
P338 | OK | probe.txt "empty key validation", "401 ... has key False", "accepted ... Key saved", "step three". The bad-address branch was not run; app.js is byte-identical to f8eef60
P339 | OK | probe.txt "step three", "calendar link persisted, marker Welcome finished.", "connected empty"
P346 | OK | probe.txt "bar center restored minimized window", "Notes and Stop toggled meeting"
P350 | OK | probe.txt --finish2 "bar menu reset [0.4, 0.75] [] center 959 screen 1920"; Settings toast "Bar moved back"
P352 | NOT-SHOWN | (still pending, correctly) idle CPU | isolated idle benchmark
P354 | NOT-SHOWN | (still pending, correctly) live tooltip and icon; tray missing is shown by --fallback | read the tray tooltip on a disposable desktop
P364 | OK | fixes2/fallback-title.png, fallback-before.png (3.7 s), fallback-after.png (4.5 s); balloon success=true and log lines in --trace2
P365 | OK | probe.txt "notices" [Yappr updated to fixture, Upgrade notes]; "Enjoy!" in update::tests::result_consumed_once (seeded result file, not a real update)
P366 | OK | probe.txt "notice stream" labels 8 and 9, both bodies exact; update::tests::fixes2_notices
P367 | OK | probe.txt "skipped ... update skipped: busy" and absent from "notice stream"; fixes2_notices
P368 | OK | probe.txt "notices" title and body exact
P369 | OK | probe.txt "manual update" title and body exact
P370 | OK | probe.txt "manual update" Yappr 99.9.9 is ready, body exact
P371 | OK | probe.txt "manual update" Yappr 99.9.9 is out, body exact; update::fixes2_background (the guard the worker uses)
P372 | OK | probe.txt last --trace2: "You have 3c31c55." equals Settings "You have version 3c31c55"; update::tests::fixes2_current
P374 | NOT-SHOWN | (still pending, correctly) several toasts of the list never captured | the listed failure runs on disposable Windows
P378 | OK | integration::fixes2_levels, rotation_and_redaction (.1 and .2 kept, 1,000,000 bytes); probe.txt WARNING yappr.calendar line and "debug stderr"
P383 | OK | update::tests::fixes2_notices ("foo"), unconfigured, off, main_changes, releases_only
P386 | OK | packaging fixes2_release_404 (header, 404 gives null), releases_only (null is current), fork (origin ignored)
P389 | OK | update::tests::skip_bad (skipped with the reason, next version offered). It does not check the log; the log call is mod.rs:331
P390 | OK | update::tests::edited, diverged, feature, unconfigured, detached: full sentences equal to f8eef60; installed body in probe.txt
P391 | OK | update::tests::zip_link (reason, link, older release is current). Copies made by the native installer update themselves without git, by design
P396 | DIFFERS | crates/app/src/update/mod.rs (Worker, dispatch_helper) | (still pending, correctly) by design: no helper.py or plan.json; a native helper with plan-<pid>.json and other fields. The sha1[:10] folder now matches and is tested by fixes2_python_state
P400 | OK | SELF_CHECK 300 s used in try_new, update::tests::fixes2_timeout, schedule_defaults_and_overrides (120 s), hang, selfcheck_failure, starts_new
P402 | NOT-SHOWN | helper.log records the steps: fixes2_helper_log only calls save() and sees "install complete" lines. The new step lines (waiting for exit, self-check, switching, rolling back) are asserted nowhere and no helper.log from an update is in fixes2. last-update.json and append-only are shown | in update::tests::failure(), assert helper.log contains "switching version", "running self-check" and "rolling back" after apply()
P421 | OK | startup::fixes2_murmur_instance, update::schedule_defaults_and_overrides (MURMUR_UPDATE_*), isolated_provider_keys; every Python-era variable now goes through config::getenv. Only Rust-only test hooks and the window pipe pair are read directly
P427 | NOT-SHOWN | (still pending, correctly) no other destination during dictation and meeting; both body files match the logged sha256 and hold only text | process-level network trace
P431 | NOT-SHOWN | (still pending, correctly) whole-journey network use | same trace with a real GitHub check and model download
P453 | NOT-SHOWN | (still pending, correctly) idle memory | isolated benchmark
P454 | NOT-SHOWN | (still pending, correctly) flat meeting memory and CPU per 5 min | long fixture call on an idle PC
P455 | NOT-SHOWN | (still pending, correctly) redraw rates and width cache | isolated benchmark

Counts: OK 83, NOT-SHOWN 18, DIFFERS 3. Rows graded: 104. Not gradable: none.
Rows the inventory marks pass: 87 (OK 83, NOT-SHOWN 2, DIFFERS 2). The other 17 are already pending or blocked there.
