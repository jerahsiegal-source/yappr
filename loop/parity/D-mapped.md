# Part D mapped to the Rust port

Judged by reading both versions on 2026-12-18; nothing was run here. Rust paths are under `crates/` unless they start with `yappr/web`, `install.ps1`, `tools`, `README.md` or `.github`. `yappr/web/*` is byte-identical to the Python version, so rows that live only there keep their text and behaviour. Evidence letters are journeys in `loop/evidence/e2e/`; `d7/` is `loop/evidence/d7/`.

| id | area | behaviour (<=18 words) | rust file:line | rust test(s) name or "none" | real-app evidence | verdict |
|---|---|---|---|---|---|---|
| D001 | window pages | Window runs as separate process, only while open, with pipe and key in environment | yappr/src/app.rs:1075 | none | f f_window.txt (log "window opened") | DIFF-OK: child is yappr.exe --window, not pythonw; same lifetime |
| D002 | window pages | Closing the window ends its process; app keeps running; quit/update ends it | yappr/src/window.rs:164; app.rs:1108 | none | none | MATCH |
| D003 | window pages | Single window: plain Open Yappr only focuses; a page request is stored and focused | yappr/src/app.rs:1077; yappr-win/src/system.rs:411 | none | none | MATCH |
| D004 | window pages | Open page polls take_page every 800 ms; returned once then cleared | yappr/src/api.rs:118; yappr/web/app.js:489 | none | none | MATCH |
| D005 | window pages | Stale page request dropped on new window; empty page means today | yappr/src/app.rs:1087 | none | none | MATCH |
| D006 | window pages | Title Yappr, 1040x700, min 760x540, cream background, private mode | yappr/src/window.rs:70,128 | none | f f_window.txt (opens; sizes not asserted) | MATCH |
| D007 | window pages | Welcome window on top, drops always-on-top after 1.5 s | yappr/src/window.rs:75,136 | none | h h_first_run.txt (opens; topmost not asserted) | MATCH |
| D008 | window pages | Yappr icon in title bar and taskbar, app id Yappr.Dictation | yappr/src/window.rs:61,69-82; platform.rs:12 | none | none | DIFF-OK: icon comes from the 64 px PNG instead of the .ico |
| D009 | window pages | Toast when the window can't start, 4 s | yappr/src/app.rs:1101 | none | none | MATCH |
| D010 | privacy/security | Page is one self-contained document with inlined CSS, JS and SVG | yappr/src/window.rs:41; assets.rs:13 | none | f f_window.txt (renders) | MATCH |
| D011 | privacy/security | Start page name must be alphabetic, else today | yappr/src/window.rs:42 | none | none | DIFF-OK: ASCII letters only; all page names are ASCII |
| D012 | privacy/security | WebView2 background traffic flags and reputation checking off | yappr/src/window.rs:26,188 | none | none | DIFF-OK: adds wry's own msWebOOUI, msPdfOOUI disables |
| D013 | privacy/security | No CSP meta; only charset and color-scheme | yappr/web/app.html:1-8 | none | f f_window.txt | MATCH |
| D014 | privacy/security | Random named pipe, 32-byte key, wrong key refused, private methods refused | yappr/src/pipe.rs:54,126,140 | pipe.rs round_trip_and_key_check | f f_window.txt | DIFF-OK: key sent directly, not HMAC challenge; local pipe, same refusal |
| D015 | window pages | Serialised bridge calls; errors reject the page promise; JSON answers | yappr/src/window.rs:33,87 | pipe.rs round_trip_and_key_check | f f_window.txt | MATCH |
| D016 | window pages | Page JS errors logged as "window page:" warning, 500 chars | yappr/src/api.rs:60; yappr/web/app.js:11 | none | none | MATCH |
| D017 | window pages | Page render failure shows message and Try again | yappr/web/app.js:44 | none | none | MATCH |
| D018 | window pages | Start routing: welcome or not onboarded gives overlay; else requested page | yappr/web/app.js:483; yappr/src/window.rs:33 | none | h h_first_run.txt; f f_window.txt | MATCH |
| D019 | window pages | First run opens welcome after 600 ms; test env opens other page | yappr/src/app.rs:387-399 | none | h h_first_run.txt | MATCH |
| D020 | data/storage/retention/migration | Onboarded means .onboarded or history.jsonl exists; finishing writes marker | yappr-core/src/config.rs:458-465 | none | h h_first_run.txt (marker only) | MATCH |
| D021 | window pages | Icon rail with four pages, active one marked, focus moves | yappr/web/app.html:10; app.js:44 | none | none | MATCH |
| D022 | window pages | Toast shown 2200 ms, restarted by a new one | yappr/web/app.js:18 | none | f f_window.txt ("Saved") | MATCH |
| D023 | window pages | Colours follow Windows light/dark | yappr/web/app.css:2-15,50 | none | none | MATCH |
| D024 | window pages | Visible focus, reduced motion, layout under 900 px | yappr/web/app.css:20,175-180 | none | none | MATCH |
| D025 | window pages | Day labels TODAY, YESTERDAY, else short date | yappr/web/app.js:26,168 | none | f f_window.txt ("TODAY") | MATCH |
| D026 | window pages | Today heading with long local date | yappr/web/app.js:87 | none | f f_window.txt | MATCH |
| D027 | window pages | Card "Taking notes now" with Stop notes while recording | yappr/web/app.js:71 | none | none | MATCH |
| D028 | window pages | Upcoming event card with start time and minutes, floor and min 0 | yappr/src/api.rs:185; yappr/web/app.js:73 | calendar.rs next_event_skips_meetings_started_over_5_minutes_ago (event choice only) | none | MATCH |
| D029 | window pages | No-event card text depends on calendar being connected | yappr/web/app.js:76; yappr/src/api.rs:159 | none | f f_window.txt | MATCH |
| D030 | meetings | Today button toggles the meeting, toasts, refreshes after 1.2 s | yappr/web/app.js:103; yappr/src/api.rs:73 | none | g g_meeting.txt | MATCH |
| D031 | window pages | Today's word, dictation and meeting counts; today only, 500/50 limits | yappr/src/api.rs:167-196 | none | f f_window.txt | MATCH |
| D032 | window pages | Timeline: 30 dictations plus meetings, newest time first | yappr/src/api.rs:179-184 | none | f f_window.txt | MATCH |
| D033 | window pages | Today empty state text | yappr/web/app.js:94 | none | none | MATCH |
| D034 | window pages | Set-up checklist with 3 steps and done marks | yappr/web/app.js:58-101 | none | none | MATCH |
| D035 | window pages | Hide this list writes .checklist-hidden for good | yappr/src/api.rs:119,157 | none | none | MATCH |
| D036 | window pages | Notes: Meetings/Dictations switch, remembered; first item selected | yappr/web/app.js:111-134 | none | f f_window.txt | MATCH |
| D037 | meetings | Meetings list from folders: title, date, time, steps, minutes, ready | yappr/src/api.rs:199-216,431; app.rs:950 | none | none | MATCH |
| D038 | window pages | Meeting rows with minutes, steps, "writing notes…", grouped by day | yappr/web/app.js:117 | none | none | MATCH |
| D039 | window pages | Empty notes texts and Take notes now button | yappr/web/app.js:123,139 | none | f f_window.txt | MATCH |
| D040 | meetings | Meeting reader: sections, checkboxes, "None." | yappr/web/app.js:144-155 | none | f f_window.txt (a meeting after g) | MATCH |
| D041 | meetings | parse_summary: title, when, with/call/calendar, tasks, bullets | yappr-core/src/meeting_text.rs:390 | meeting_text/tests.rs parse_summary_reads_sections_and_tasks; summary_lists_attendees_and_call_and_only_names_go_to_ai | f f_window.txt | MATCH |
| D042 | meetings | No summary yet: title from folder, "Notes are still being written…" | yappr/src/api.rs:233 | none | none | MATCH |
| D043 | meetings | Full transcript loads on first open | yappr/src/api.rs:244; yappr/web/app.js:154 | none | none | MATCH |
| D044 | meetings | Write the summary again, with result toast | yappr/src/api.rs:261; yappr/web/app.js:159 | none | none | MATCH |
| D045 | meetings | Open folder opens that meeting's folder in Explorer | yappr/src/api.rs:219,269; yappr-win/src/system.rs:382 | none | none | MATCH after a fix; proven by `meeting_ids_cannot_escape_the_notes_folder` |
| D046 | calendar/Google | Open in Google Calendar only for three https Google hosts | yappr/src/api.rs:277,443 | api.rs links_are_limited_to_google_calendar_and_meet | none | MATCH |
| D047 | privacy/security | Meeting ids can't leave the notes folder; "No such meeting" | yappr/src/api.rs:219 | none | none | MATCH |
| D048 | dictation | Dictations list: last 200, newest first, with ai/pasted flags | yappr/src/api.rs:248; yappr/web/app.js:119 | storage.rs history_roundtrip (reading only) | f f_window.txt | MATCH |
| D049 | dictation | Dictation reader meta line, raw text disclosure, empty state | yappr/web/app.js:166-171 | none | f f_window.txt (partial) | MATCH |
| D050 | paste/clipboard | Copy text copies and toasts "Copied" | yappr/web/app.js:172,176 | none | none | MATCH |
| D051 | window pages | No delete, edit or export in Notes and Today | yappr/web/app.js:110-179 | none | none | MATCH |
| D052 | spelling/learn/screen | My words page texts and placeholders | yappr/web/app.js:190-198 | none | f f_window.txt | MATCH |
| D053 | spelling/learn/screen | Add word replaces same word ignoring case, appends at end | yappr/src/api.rs:406 | none | f f_window.txt (add only) | MATCH |
| D054 | spelling/learn/screen | Remove word ignoring case; empty list text | yappr/src/api.rs:421; yappr/web/app.js:184 | none | f f_window.txt | MATCH |
| D055 | data/storage/retention/migration | Dictionary updated in one locked step; readable JSON via tmp file | yappr-core/src/config.rs:437-455 | config.rs dictionary_round_trip_and_cleanup | f f_window.txt | MATCH |
| D056 | window pages | Settings sections in order; scroll to a section | yappr/web/app.js:236,351 | none | f f_window.txt | MATCH |
| D057 | window pages | Settings save on change with Saved / Not saved | yappr/web/app.js:215,298 | none | f f_window.txt | MATCH |
| D058 | window pages | Empty or invalid number refused in the page | yappr/web/app.js:302 | none | f f_window.txt | MATCH |
| D059 | data/storage/retention/migration | Lowering retention asks first; Cancel restores | yappr/web/app.js:307 | none | none | MATCH |
| D060 | window pages | Only editable keys accepted; returns settings | yappr-core/src/config.rs:277; yappr/src/api.rs:453 | api.rs settings_coerce_like_python | f f_window.txt | MATCH |
| D061 | window pages | Validation messages; all or nothing | yappr/src/api.rs:452-517 | api.rs settings_reject_bad_values_and_change_nothing | f f_window.txt | MATCH |
| D062 | privacy/security | Base URL must be https unless localhost | yappr-core/src/llm.rs:102 | llm.rs base_url_must_be_https_unless_local; plain_http_base_url_never_sends_the_key | f f_window.txt | MATCH |
| D063 | window pages | Value coercion, speed clamp, unknown voice to af_heart | yappr/src/api.rs:467-514 | api.rs settings_coerce_like_python; yappr-tts lib.rs speed_is_clamped | none | MATCH |
| D064 | window pages | After a save: settings.json written, then speed, bar and AI applied | yappr/src/api.rs:344-369 | none | f f_window.txt | MATCH after a fix; proven by `settings_that_cannot_be_written_are_not_used` |
| D065 | cleanup/AI | Tidy with AI switch, default on, text | yappr/web/app.js:241; yappr-core/src/config.rs:254 | config.rs defaults_match_python | f f_window.txt | MATCH |
| D066 | cleanup/AI | Switching AI resets model and prices only if default | yappr/web/app.js:317; yappr-core/src/config.rs:60 | none | none | MATCH |
| D067 | privacy/security | Your key row, hints, saved state, Save | yappr/web/app.js:243,325 | none | none | MATCH |
| D068 | privacy/security | Key stored per provider in Credential Manager; never returned | yappr/src/api.rs:371,142; yappr-core/src/config.rs:476 | migration_tests.rs keys_are_stored_per_provider; secrets.rs roundtrip_and_collision_rule | none | MATCH |
| D069 | cleanup/AI | Test connection: Testing…, time taken and tidied sample | yappr/src/api.rs:380; yappr/web/app.js:332 | none | none | MATCH |
| D070 | cleanup/AI | Test uses typed or saved key, fixed sentence, 15 s, logged | yappr/src/api.rs:383-395 | none | none | MATCH |
| D071 | cleanup/AI | Connection errors in plain words, checked in order | yappr-core/src/llm.rs:495-529 | llm.rs connection_errors_are_plain | none | MATCH |
| D072 | cleanup/AI | More AI options rows | yappr/web/app.js:245-251 | none | none | MATCH |
| D073 | cleanup/AI | 30-day cost and monthly estimate | yappr-core/src/llm.rs:454; yappr/web/app.js:250 | llm.rs usage_summary_counts_recent_days_only | f f_window.txt | MATCH |
| D074 | spelling/learn/screen | Learn switch on, screen spellings off by default | yappr/web/app.js:254; yappr-core/src/config.rs:255 | config.rs defaults_match_python | none | MATCH |
| D075 | meetings | Notes folder box and native Browse picker | yappr/src/platform.rs:25; window.rs:112 | none | none | MATCH |
| D076 | calendar/Google | Google Calendar row and its states | yappr/web/app.js:261,358; yappr-core/src/google.rs:439 | google.rs client_file_from_google_cloud | none | MATCH |
| D077 | calendar/Google | Connect runs in background; page polls; error texts | yappr/src/api.rs:305; yappr/web/app.js:370 | google.rs connect_saves_refresh_token_and_uses_pkce; cancelled_on_google | none | MATCH |
| D078 | calendar/Google | Disconnect asks, revokes, clears email; Cancel during sign-in | yappr/src/api.rs:79,334; yappr/web/app.js:380 | google.rs disconnect_revokes_and_forgets; connect_times_out_and_cancels | none | MATCH |
| D079 | calendar/Google | google_status fields and error priority | yappr/src/api.rs:285-302 | none | none | MATCH |
| D080 | calendar/Google | iCal link row, in a disclosure when Google is available | yappr/web/app.js:262-264 | none | none | MATCH |
| D081 | calendar/Google | Ask me N min before; default 1 | yappr/web/app.js:265; yappr/src/app.rs:284 | calendar.rs tick_prompts_once_within_the_window_and_fetches_when_due | none | MATCH |
| D082 | data/storage/retention/migration | Retention days: min 1, default 90 | yappr/web/app.js:266; yappr-core/src/config.rs:263 | api.rs settings_reject_bad_values_and_change_nothing | f f_window.txt | MATCH |
| D083 | read-aloud | Read aloud: eight voices and speed slider | yappr/web/app.js:269-273,315; yappr-tts/src/lib.rs:30 | models.rs all_eight_voices_are_listed | none | MATCH |
| D084 | read-aloud | Hear sample saves voice and speed, then speaks the sentence | yappr/src/api.rs:104 | none | none | MATCH |
| D085 | window pages | Start with Windows writes or removes Run value Yappr | yappr-win/src/system.rs:235-259; yappr/src/api.rs:96 | system/tests.rs startup_toggle_writes_and_removes_run_value; startup_command_is_the_quoted_running_exe | none | DIFF-OK: command is the quoted yappr.exe path, not pythonw |
| D086 | data/storage/retention/migration | Murmur Run value or Startup shortcut becomes Yappr | yappr-win/src/system.rs:283-303; yappr/src/app.rs:1191 | system/tests.rs migrate_moves_the_murmur_run_value; migrate_replaces_the_murmur_startup_folder_shortcut; migrate_leaves_an_unrelated_shortcut_and_startup_off | none | MATCH |
| D087 | bar/prompt/tray | Show the bar switch acts at once | yappr/src/api.rs:364; ui.rs:585 | none | none | MATCH |
| D088 | updates/install | Auto-update switch and version text | yappr/web/app.js:279; yappr/src/updater.rs:139,156 | updater.rs built_from_source_only_notifies (label) | none | DIFF-OK: shows "0.2.0 (commit)" or "(built from source)" instead of git describe |
| D089 | updates/install | Check now in Settings; answer is a notification | yappr/src/api.rs:86; yappr/web/app.js:344 | none | none | MATCH |
| D090 | bar/prompt/tray | Bar position row and Move it back | yappr/src/ui.rs:601; api.rs:92,163 | none | none | MATCH |
| D091 | dictation | Microphone list: default plus MME names, sorted | yappr-win/src/capture.rs:300; yappr/web/app.js:282 | capture/tests.rs input_devices_match_python_sounddevice | none | MATCH |
| D092 | performance/resources | Free memory after N min idle; 0 keeps loaded | yappr/src/app.rs:352; yappr-asr/src/lib.rs:197 | yappr-asr lifecycle.rs load_pin_idle_unload_reload | none | MATCH |
| D093 | hotkeys | Shortcuts reference and Show the welcome again | yappr/web/app.js:286-294,349 | none | none | MATCH |
| D094 | window pages | No page keyboard shortcuts of its own; only normal Tab, Enter, Space | yappr/src/window.rs:124-133 | none | none | MATCH after a fix; l_actions: F5 doesn't reload the page |
| D095 | window pages | Welcome progress dots and "Step N of 3" | yappr/web/app.js:392-397 | none | h h_first_run.txt | MATCH |
| D096 | window pages | Welcome step 1 notices the first new dictation | yappr/web/app.js:398-420; yappr/src/api.rs:123 | none | h h_first_run.txt (text and skip only) | MATCH |
| D097 | window pages | Welcome step 2: choose AI, address, key, skip | yappr/web/app.js:421-439 | none | h h_first_run.txt (text and skip only) | MATCH |
| D098 | cleanup/AI | Check and save tests the key before storing it | yappr/web/app.js:440-455 | none | none | MATCH |
| D099 | window pages | Welcome step 3 and Start using Yappr | yappr/web/app.js:456-472; yappr/src/api.rs:114 | none | h h_first_run.txt | MATCH |
| D100 | window pages | Closing the welcome early shows it again next start | yappr/src/app.rs:387; yappr-core/src/config.rs:458 | none | none | MATCH |
| D101 | window pages | state() keys | yappr/src/api.rs:139-165 | none | f f_window.txt | MATCH |
| D102 | updates/install | Channel file: releases, main, off; else notify only | yappr/src/updater.rs:82 | updater.rs channel_file; off_never_checks | none | MATCH |
| D103 | updates/install | Timings 120 s, 4 h, 120 s idle, 20 s poll; env overrides | yappr/src/updater.rs:39-54 | none | d7/upgrade-from-python.txt (shortened by env) | MATCH |
| D104 | updates/install | First check after the initial wait, whatever the uptime | yappr/src/updater.rs:475-481 | updater.rs the_first_automatic_check_runs_soon_after_boot | d7/upgrade-from-python.txt | MATCH |
| D105 | updates/install | Warning logged when update addresses are overridden | yappr/src/updater.rs:470 | none | f f_window.txt; d7/upgrade-from-python.txt | DIFF-OK: YAPPR_UPDATE_EDGE_URL replaces the git URL variable |
| D106 | updates/install | Releases channel: latest release, v tag, notes | yappr/src/updater.rs:207,252,274 | updater.rs releases_channel_ignores_edge_until_a_release | d7/upgrade-from-python.txt | DIFF-OK: downloads a checksummed zip instead of fetching a git tag |
| D107 | updates/install | Main channel: label main sha7, notes from last 3 non-merge commits | yappr/src/updater.rs:262-274; .github/workflows/release.yml:87 | updater.rs main_channel_takes_edge | none | fixed in release.yml by reading only: runs on GitHub when main changes |
| D108 | updates/install | short_notes joins bullets, skips headings, 160 characters | yappr/src/updater.rs:183 | updater.rs notes_are_short | d7/upgrade-from-python.txt | DIFF-OK: also skips the edge release's "commit:" line |
| D109 | updates/install | A copy is never moved backwards | yappr/src/updater.rs:103,270,277; .github/workflows/release.yml:81 | updater.rs a_build_newer_than_the_latest_release_is_up_to_date (releases only) | none | fixed in release.yml by reading only: runs on GitHub when main changes |
| D110 | updates/install | A version that failed here is skipped; newer offered | yappr/src/updater.rs:233,283 | updater.rs a_version_that_failed_is_not_tried_again | none | MATCH |
| D111 | updates/install | Only an exact official copy installs itself; else told why | yappr/src/updater.rs:288-299 | updater.rs built_from_source_only_notifies | none | DIFF-OK: git reasons become "built from source"; official exe updates over edited docs |
| D112 | updates/install | Unchanged fork updates from the original repository | yappr/src/updater.rs:30,74 | none | none | DIFF-OK: no git remotes involved; exe always asks the original repo |
| D113 | updates/install | Channel off: no network at all | yappr/src/updater.rs:248 | updater.rs off_never_checks | none | MATCH |
| D114 | updates/install | Non-git copy compares version numbers, gets a link | yappr/src/updater.rs:96,103,259 | updater.rs version_numbers_compare_by_leading_digits; versions_compare_like_python | none | DIFF-OK: downloaded copies can now update themselves instead of only a link |
| D115 | data/storage/retention/migration | Update state per install folder, sha1 of path | yappr/src/updater.rs:89 | updater.rs state_dir_matches_python | d7/upgrade-from-python.txt | DIFF-OK: helper.exe, staged and backup replace helper.py |
| D116 | updates/install | Background check skipped if busy; manual waits up to 300 s | yappr/src/updater.rs:489-492 | updater.rs check_now_answers_even_while_a_background_check_runs | none | MATCH |
| D117 | updates/install | Check now works with auto-update off; "Updates are off" text | yappr/src/updater.rs:493,505 | updater.rs off_never_checks | none | MATCH |
| D118 | updates/install | Failed check: manual notification, background log only | yappr/src/updater.rs:497-503,517 | none | none | DIFF-OK: adds "Couldn't download the update" for a failed download |
| D119 | updates/install | Found by hand: "is ready"; by background: silent | yappr/src/updater.rs:511-530 | updater.rs check_now_answers_even_while_a_background_check_runs | none | MATCH |
| D120 | updates/install | "is out" with reason and link; background once per version | yappr/src/updater.rs:532-537 | updater.rs built_from_source_only_notifies (manual only) | none | MATCH |
| D121 | updates/install | "Yappr is up to date" with the version | yappr/src/updater.rs:539 | none | none | MATCH |
| D122 | updates/install | No install while busy; automatic needs 120 s idle, closed window | yappr/src/updater.rs:546-558; app.rs:125,488 | updater.rs an_update_never_begins_while_yappr_is_busy; app.rs an_update_never_begins_while_yappr_is_in_use | none | MATCH |
| D123 | updates/install | begin_update blocks new work or says try later; cancel releases | yappr/src/app.rs:132-158 | app.rs an_update_never_begins_while_yappr_is_in_use; once_an_update_begins_nothing_new_starts | none | MATCH |
| D124 | updates/install | Helper copied outside the folder, plan written, started detached; failure cancels | yappr/src/updater.rs:329,562; platform.rs:45 | updater.rs a_failed_hand_over_lets_yappr_carry_on | none | DIFF-OK: helper is a copy of yappr.exe; the hash flaw is D127 |
| D125 | updates/install | "Updating Yappr…" toast, window closes, exit after 1.5 s | yappr/src/app.rs:503 | none | none | MATCH |
| D126 | updates/install | Helper waits 180 s for the app to close, else stops | yappr/src/update_helper.rs:67,192 | none | none | MATCH |
| D127 | updates/install | Folder changed since the check, or Yappr restarted: left alone | yappr/src/update_helper.rs:196-205; updater.rs:340 | update_helper.rs helper_never_touches_an_install_whose_exe_changed_after_the_check; helper_leaves_a_yappr_started_meanwhile_running | none | MATCH after a fix; proven by `the_plan_names_the_exe_the_check_saw_not_the_one_there_hours_later` |
| D128 | updates/install | If moving forward fails with nothing changed, folder is left alone | yappr/src/update_helper.rs:86-110,206 | update_helper.rs helper_installs_and_starts_the_new_version (success only) | none | MATCH after a fix; proven by `helper_puts_moved_files_back_when_a_later_one_cannot_be_moved` |
| D129 | updates/install | Dependencies installed only when they changed | none (one exe, no packages) | none | none | DIFF-OK: yappr.exe has no separate Python packages to install |
| D130 | updates/install | Self-check before switching over, 300 s limit | yappr/src/main.rs:25; update_helper.rs:112 | update_helper.rs helper_goes_back_when_the_new_version_fails_its_self_check | none | DIFF-OK: checks assets and data folder; compiled exe has no imports |
| D131 | updates/install | New version must report healthy in 120 s; hung one ended | yappr/src/update_helper.rs:137-170 | update_helper.rs helper_ends_a_new_version_that_hangs_and_goes_back; helper_goes_back_when_the_new_version_closes_right_after_starting | none | DIFF-OK: ends only yappr.exe, since no launcher-child pair exists now |
| D132 | updates/install | healthy marker about 3 s after start; nonce removed | yappr/src/updater.rs:358; app.rs:403-413 | updater.rs started_by_a_helper_leaves_a_marker_the_python_bridge_can_still_see | d7/upgrade-from-python.txt | DIFF-OK: also writes running-nonce for the upgrade bridge |
| D133 | updates/install | Rollback restores old version, remembers bad one, reports truthfully | yappr/src/update_helper.rs:100,180,232 | update_helper.rs helper_goes_back_when_the_new_version_fails_its_self_check; helper_goes_back_when_the_new_version_closes_right_after_starting | none | MATCH after a fix; proven by `helper_keeps_every_file_when_the_first_one_cannot_be_moved` |
| D134 | updates/install | Yappr started during install: no second copy, still success | yappr/src/update_helper.rs:138,160 | update_helper.rs helper_keeps_a_yappr_started_during_the_install | none | MATCH |
| D135 | updates/install | last-update.json and helper.log format | yappr/src/update_helper.rs:57,172 | update_helper.rs helper_installs_and_starts_the_new_version | none | DIFF-OK: versions or edge ids instead of SHAs; time ends in Z |
| D136 | updates/install | Result read once; updated, failed or repair notification | yappr/src/app.rs:412-448; install.ps1:56 | updater.rs python_helper_result_counts_for_this_version | d7/upgrade-from-python.txt (success only) | MATCH after a fix; proven by `helper_keeps_every_file_when_the_first_one_cannot_be_moved` |
| D137 | bar/prompt/tray | Notifications from the tray, or a 4 s bar toast without one | yappr/src/ui.rs:653-659; app.rs:513 | none | d7/upgrade-from-python.txt (log line only) | fixed by reading only: no test runs without a tray |
| D138 | bar/prompt/tray | Tray menu: updates, meeting notes, settings, default Open Yappr | yappr/src/app.rs:1029-1061 | none | none | MATCH |
| D139 | privacy/security | Update integrity checks | yappr/src/updater.rs:216,314; install.ps1:66-77 | models.rs download_rejects_a_wrong_checksum | d7/upgrade-from-python.txt | DIFF-OK: stronger: SHA-256 checked before install; still unsigned |
| D140 | updates/install | Single-instance lock name, suffix for custom data folder | yappr-win/src/system.rs:88-128 | system/tests.rs instance_names; mutex_excludes_a_second_instance; single_instance_interoperates_with_python | j j_single_instance.txt | MATCH |
| D141 | updates/install | Installer options, intro text, numbered steps | install.ps1:14-24 | none | none | DIFF-OK: 3 steps instead of 4, new -FromZip, reworded intro |
| D142 | updates/install | Finds Python 3.10-3.13 or says what to install | none | none | none | DIFF-OK: Python is no longer needed |
| D143 | updates/install | Creates .venv, removes old murmur package | install.ps1:83 | none | none | DIFF-OK: no .venv; installer says the old one can go |
| D144 | updates/install | Channel file decision, dev folders off, kept when omitted | install.ps1:27-43 | none | none | MATCH |
| D145 | updates/install | New clone starts from the latest release | install.ps1:59-81 | none | none | DIFF-OK: downloads the latest release's exe; git checkout not moved |
| D146 | updates/install | Installs Yappr, says so, prints Updates channel | install.ps1:46-82 | none | none | DIFF-OK: unpacks the release zip; "Downloaded Yappr" text; repair issue is D136 |
| D147 | updates/install | Downloads speech model and voice | install.ps1:87-90; yappr/src/main.rs:53 | models.rs paths_follow_the_hub_cache_layout | none | DIFF-OK: one step with progress; no warm-up; shared failure text |
| D148 | updates/install | Start Menu shortcut; old Murmur one removed | install.ps1:93-106 | none | d7/upgrade-from-python.txt (bridge repoint only) | DIFF-OK: shortcut targets yappr.exe with its own icon |
| D149 | updates/install | "All set.", hints, starts Yappr unless -NoStart | install.ps1:107-114 | none | none | MATCH |
| D150 | updates/install | Installer never sets start-with-Windows, no uninstall, no registry | install.ps1:1-114 | none | none | MATCH |
| D151 | updates/install | CI tests on pull requests and main | .github/workflows/tests.yml:6,29,36 | none | none | DIFF-OK: cargo tests, clippy and bridge pytest instead of old pytest |
| D152 | updates/install | Release only after tag on main and tests pass | .github/workflows/release.yml:27-80 | none | none | DIFF-OK: attaches the Windows zip and checksum; edge pre-release added |
| D153 | updates/install | Release check: tag, versions, changelog notes | tools/release_check.py:18-36 | none | none | DIFF-OK: also checks Cargo.toml; "Bump them all" |
| D154 | privacy/security | Secret scan of full git history | .github/workflows/secret-scan.yml:21 | none | none | MATCH |
| D155 | updates/install | Changelog bullets become the update notification | tools/release_check.py:30; yappr/src/updater.rs:183 | updater.rs releases_channel_ignores_edge_until_a_release | d7/upgrade-from-python.txt | MATCH |
| D156 | updates/install | README update promises | README.md:68-76 | none | none | DIFF-OK: text now describes the zip; broken cases are D128, D133 |

Counts: MATCH 113, DIFF-OK 33, GAP 10.

## Gaps

Most serious first. D128 and D133 share one cause. The order in the other entries is by user impact.

### D128, D133: a file that can't be moved makes the update delete the install, including yappr.exe (critical)
- Python: moves the git checkout. If git refuses and nothing moved, it leaves the folder alone, starts Yappr again and does not mark the version bad (`yappr/update_helper.py:207-217`). Rollback only undoes its own move and reports `rolled_back` truthfully (`yappr/update_helper.py:241-262`).
- Rust: `switch` (`crates/yappr/src/update_helper.rs:86-98`) moves files one at a time and stops at the first error. `restore` (`:100-110`) then goes through **all** planned files: it deletes the one in the install folder, and puts a copy back only if `backup/` has one. Files that were never moved have no backup, so the originals are deleted. `ok` stays true, so the result says `rolled_back: true`. The version is also added to bad-versions.json (`:206-208,233`).
- When it happens:
  1. The install folder is on a different drive from `%LOCALAPPDATA%`, where the backup lives. `std::fs::rename` can't move between drives, so the very first file fails, every time.
  2. Any file before `yappr.exe` in the list (CHANGELOG, install.ps1, lexicons, LICENSE, README and so on; NTFS lists names alphabetically) is held open by another program.
- User impact: after an automatic update Yappr is gone. There is no exe to start, the shortcut and start-with-Windows entry are dead, and no message appears. Settings and notes are safe. Found by reading the code; not run.
- Fix: keep the list of files actually moved or newly placed and restore only those; never delete a file that has no backup unless the update itself created it. Put the backup inside the install folder (same drive), or copy instead of rename. If everything was put back after a failed switch, use `leave_alone` and don't mark the version bad. Return false when anything is missing. Add tests for a locked file in the middle of the list and for a failed first move.

### D136: "Please run install.ps1 again to repair it" does not repair (medium)
- Python: rerunning the installer reinstalls the code's packages (`install.ps1:31-76`); the message is at `yappr/app.py:175-177`.
- Rust: the same message (`crates/yappr/src/app.rs:444`), but `install.ps1:56-57` sees any `yappr.exe` and prints "Yappr is here already" without downloading. If a rollback was incomplete, that exe is the broken new version.
- User impact: the one instruction given after a failed rollback does nothing. (If yappr.exe is missing altogether, the installer does download it.)
- Fix: run `yappr.exe --selfcheck` in the installer and download again if it fails, or add `-Repair` and name it in the message.

### D045: Open folder passes a `\\?\` path to Windows (medium, likely but not run in the app)
- Python: `os.startfile` on the normal resolved path (`yappr/api.py:203-208,240-244`).
- Rust: `dir()` returns `std::fs::canonicalize`, which has the `\\?\C:\...` form (`crates/yappr/src/api.rs:219-226`), and `open_path` hands it to ShellExecute unchanged (`crates/yappr-win/src/system.rs:382`). A shell call on this PC, `SHParseDisplayName`, refuses that form for an existing folder (0x80070057) and accepts the normal form. The real open was not tried, because it would put a window on the shared desktop.
- User impact: Open folder on a meeting probably does nothing or shows an Explorer error. `app.js:164` doesn't catch the error, so the page says nothing.
- Fix: strip the prefix (as `updater::plain_path` and `system::strip_verbatim` do) in `dir()` or `open_path`, and click the button once in an e2e run.

### D094: browser shortcuts and the right-click menu are on, zoom is off (medium)
- Python: pywebview turns browser shortcut keys and the default context menu off outside debug mode and leaves zoom on (`yappr/window.py:132`, started without debug; pywebview `edgechromium.py:287-296`).
- Rust: `crates/yappr/src/window.rs:124-133` sets none of these, and wry 0.58.2 defaults are shortcuts on, context menu on, zoom off.
- User impact: F5, Ctrl+R or right-click → Refresh reloads a page that was loaded from a string, which may leave the window blank (not run). Ctrl+P opens a print dialog. Ctrl + mouse wheel no longer enlarges the text.
- Fix: add `.with_browser_accelerator_keys(false)`, `.with_default_context_menus(false)` and `.with_hotkeys_zoom(true)`.

### D137: update messages disappear when there is no tray icon (low)
- Python: shows the title on the bar for 4 s if there is no tray or the notification fails (`yappr/app.py:249-258`).
- Rust: `Ui::notify` returns silently when the icon wasn't added (`crates/yappr/src/ui.rs:653-659`), although its comment says it returns false. `App::notify` (`crates/yappr/src/app.rs:513`) has no fallback.
- User impact: Check now answers and "updated to" messages can vanish without trace.
- Fix: when `tray_added` is false or Shell_NotifyIconW fails, call `toast(title, 4.0, None)`.

### D109: the main channel can move a copy backwards (low)
- Python: a target that is the current commit or an ancestor of it is up to date (`yappr/updater.py:180-181`).
- Rust: on `main`, any edge commit that differs from this build counts as an update (`crates/yappr/src/updater.rs:270-274`). `release.yml:81-90` republishes edge with no concurrency guard, so rerunning an old workflow run, or two runs finishing out of order, publishes an older build.
- User impact: copies on the main channel install the older build. The releases channel is fine.
- Fix: put a build time or commit count in the edge notes and the exe and refuse anything not newer. Add a `concurrency` group, and publish only if the commit is still the head of main.

### D127: the "folder changed since the check" guard is taken too late (low)
- Python: the plan carries the commit seen at the check (`yappr/updater.py:187,229`).
- Rust: `old_sha256` is computed at hand-over, not at the check (`crates/yappr/src/updater.rs:340`), despite the comment at `:327`. An exe swapped during the hours an update may wait is accepted as the planned one. The Rust test builds its own plan, so it misses this.
- User impact: someone who puts another build in the folder while an update waits gets it overwritten.
- Fix: store the hash in `Check` when the update is found and use that in the plan.

### D064: "Saved" is shown even if settings.json could not be written (low)
- Python: a failed write raises, so the page does not show "Saved" (`yappr/api.py:350`).
- Rust: logs the error and still returns `ok: true` (`crates/yappr/src/api.rs:359-366`).
- User impact: with a full disk or a locked file, the page says Saved and the change is lost at the next start.
- Fix: return `{ok: false, error: ...}` when the write fails, and keep the old settings in memory.

### D107: main-channel update notes show only the last commit (low)
- Python: up to 3 non-merge commit subjects between the two versions (`yappr/updater.py:184-186`).
- Rust: whatever is in the edge notes, which is only the last commit's subject (`.github/workflows/release.yml:87`). With a merge commit that would be "Merge pull request ...".
- User impact: copies on the main channel see fewer, or meaningless, notes after an update.
- Fix: write `git log --no-merges --format='- %s' -n 3` into the notes, with enough history fetched in the `publish` job.

## Untested

47 rows a user could notice with neither a Rust test nor real-app evidence. Most are page text that did not change.

- D002: Closing the window ends its process; app keeps running; quit/update ends it. Python test: none
- D003: Single window: plain Open Yappr only focuses; a page request is stored and focused. Python test: tests/test_window_api.py::test_open_yappr_doesnt_move_an_open_window
- D004: Open page polls take_page every 800 ms; returned once then cleared. Python test: tests/test_window_api.py::test_page_requests_reach_an_open_window
- D005: Stale page request dropped on new window; empty page means today. Python test: none
- D008: Yappr icon in title bar and taskbar, app id Yappr.Dictation. Python test: none
- D009: Toast when the window can't start, 4 s. Python test: none
- D017: Page render failure shows message and Try again. Python test: none
- D021: Icon rail with four pages, active one marked, focus moves. Python test: none
- D023: Colours follow Windows light/dark. Python test: none
- D024: Visible focus, reduced motion, layout under 900 px. Python test: none
- D027: Card "Taking notes now" with Stop notes while recording. Python test: none
- D033: Today empty state text. Python test: none
- D034: Set-up checklist with 3 steps and done marks. Python test: none
- D035: Hide this list writes .checklist-hidden for good. Python test: tests/test_window_api.py::test_first_run_flags
- D037: Meetings list from folders: title, date, time, steps, minutes, ready. Python test: tests/test_window_api.py::test_meetings_list_and_reader
- D038: Meeting rows with minutes, steps, "writing notes…", grouped by day. Python test: none
- D042: No summary yet: title from folder, "Notes are still being written…". Python test: none
- D043: Full transcript loads on first open. Python test: tests/test_window_api.py::test_meetings_list_and_reader
- D044: Write the summary again, with result toast. Python test: none
- D045: Open folder opens that meeting's folder in Explorer. Python test: none
- D050: Copy text copies and toasts "Copied". Python test: none
- D059: Lowering retention asks first; Cancel restores. Python test: none
- D066: Switching AI resets model and prices only if default. Python test: none
- D067: Your key row, hints, saved state, Save. Python test: none
- D069: Test connection: Testing…, time taken and tidied sample. Python test: none
- D070: Test uses typed or saved key, fixed sentence, 15 s, logged. Python test: none
- D072: More AI options rows. Python test: none
- D075: Notes folder box and native Browse picker. Python test: none
- D079: google_status fields and error priority. Python test: none
- D080: iCal link row, in a disclosure when Google is available. Python test: none
- D084: Hear sample saves voice and speed, then speaks the sentence. Python test: none
- D087: Show the bar switch acts at once. Python test: none
- D089: Check now in Settings; answer is a notification. Python test: none
- D090: Bar position row and Move it back. Python test: none
- D093: Shortcuts reference and Show the welcome again. Python test: none
- D094: No page keyboard shortcuts of its own; only normal Tab, Enter, Space. Python test: none
- D098: Check and save tests the key before storing it. Python test: none
- D100: Closing the welcome early shows it again next start. Python test: tests/test_window_api.py::test_people_who_already_dictated_skip_the_welcome
- D118: Failed check: manual notification, background log only. Python test: none
- D121: "Yappr is up to date" with the version. Python test: none
- D125: "Updating Yappr…" toast, window closes, exit after 1.5 s. Python test: none
- D138: Tray menu: updates, meeting notes, settings, default Open Yappr. Python test: tests/test_updater.py::test_tray_has_check_for_updates_now
- D141: Installer options, intro text, numbered steps. Python test: none
- D144: Channel file decision, dev folders off, kept when omitted. Python test: none
- D145: New clone starts from the latest release. Python test: none
- D146: Installs Yappr, says so, prints Updates channel. Python test: none
- D149: "All set.", hints, starts Yappr unless -NoStart. Python test: none

Rows with partial coverage that still leave a hole:

- The real Rust-to-Rust update has never run: the helper tests use a stand-in exe on one drive, with every file movable, and `updater.rs` tests replace `start_helper`. The d7 run covers only Python to Rust.
- No evidence of a full `install.ps1` run was found.
- The d7 log proves "Yappr updated to" was sent, not that Windows displayed it. No evidence covers the "couldn't update" message.
- D096: no real-app run dictates into the welcome's practice box; the journey presses Skip.
- D120: the once-per-version rule for background "is out" messages has no test.

### Python tests cited by these rows with no equivalent Rust test

- test_window_api.py::test_open_yappr_doesnt_move_an_open_window (D003)
- test_window_api.py::test_page_requests_reach_an_open_window (D004)
- test_window_api.py::test_page_is_self_contained (D010, D013)
- test_window_api.py::test_page_name_is_sanitised (D011)
- test_window_api.py::test_every_answer_the_page_reads_is_json (D015, D048, D101); journey f covers most of it
- test_window_api.py::test_first_run_flags (D020, D035, D099, D101); journey h covers the welcome marker only
- test_window_api.py::test_people_who_already_dictated_skip_the_welcome (D020, D100)
- test_window_api.py::test_today_counts_only_today (D031, D032)
- test_window_api.py::test_meetings_list_and_reader (D037, D043)
- test_window_api.py::test_meeting_ids_cannot_escape_the_notes_folder (D047); a security rule, so worth porting first
- test_window_api.py::test_words (D053 to D055); journey f covers add and remove, not replacing a word typed in another case
- test_window_api.py::test_save_settings_applies_and_coerces (D064); coercion is ported, applying and writing is not
- test_window_api.py::test_spelling_switches_default_and_save (D074); defaults are ported, saving is not
- test_updater.py::test_tray_has_check_for_updates_now (D138)
- test_updater.py::test_the_real_selfcheck_loads_every_module (D130); tools/package.ps1 runs the real self-check instead
- test_updater.py::test_a_commit_or_branch_switch_after_the_check_is_left_alone (D124, D127); only the helper half is ported, see the D127 gap
- test_updater.py::test_modified_copies_are_only_told (D111, D120); ported only as "built from source"

No longer applicable (git or Python packages): test_a_fork_without_changes_updates_from_the_original, test_zip_download_gets_a_link, test_helper_moves_a_detached_release_checkout, test_going_forward_is_only_ever_a_fast_forward, test_helper_never_undoes_a_commit_made_after_the_check, test_helper_installs_dependencies_when_they_change, test_helper_skips_dependencies_when_they_did_not_change, test_helper_goes_back_when_dependencies_fail_to_install.

## Easy-to-miss notes

| note | Rust | result |
|---|---|---|
| Speed slider starts at 0.7 but saves 0.8 | yappr/web/app.js:272; yappr/src/api.rs:509 | kept |
| Retention: page and app refuse below 1 with different texts; only lowering asks | yappr/web/app.js:303-311; yappr/src/api.rs:505 | kept |
| One bad value changes nothing | yappr/src/api.rs:345-346 | kept |
| Settings switch resets only a default model; welcome always resets | yappr/web/app.js:322,436 | kept |
| An open window counts as not idle | yappr/src/app.rs:488-491 | kept |
| First check does not compare with time since boot | yappr/src/updater.rs:476 | kept |
| Background "is out" once per version; manual flag stays on | yappr/src/updater.rs:527,532 | kept |
| Skipped and rolled back are different results | yappr/src/update_helper.rs:206,222,232 | not kept for a failed file move: D128, D133 |
| The old, known-good code does the swap | yappr/src/updater.rs:332 | kept |
| Update nonce is never inherited | yappr/src/updater.rs:360; app.rs:1094 | kept |
| take_page answers once; plain Open Yappr changes nothing | yappr/src/api.rs:118; app.rs:1079,1087 | kept |
| Existing history counts as onboarded | yappr-core/src/config.rs:458 | kept |
| Minutes from the last timestamp, at least 1; every checkbox counts as a step | yappr/src/api.rs:201,431 | kept |
| Today limits 500, 50 and 30; sorted by time text | yappr/src/api.rs:169,178,179,184 | kept |
| Welcome step 1 compares the newest history time | yappr/web/app.js:409-417 | kept |
| Link hosts and direct-child meeting folders | yappr/src/api.rs:222,443 | kept |
