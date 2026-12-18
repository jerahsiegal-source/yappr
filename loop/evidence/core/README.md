# Core verification

Branch `rust/t3-loop-core` started from `8c4e0b2` at approximately 21:05 Eastern on 2026-12-17. The Python modules and tests match `f8eef60` (`git diff --stat f8eef60 -- yappr tests` was empty). See revision.txt for the tested code revision. The evidence commit changes only this directory. Evidence lives under crates/core to respect the builder's write boundary. Windows host under concurrent build load, including 20 cargo and rustc processes at one sampling point. No benchmark claims. No approval requests, owner decisions, delegation, paid calls or live Google traffic. Runtime token and cost accounting unavailable here.

## Reproduce from workspace root in PowerShell

```powershell
$env:YAPPR_DATA_DIR = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$env:PYTHONPATH = Join-Path $env:YAPPR_DATA_DIR base
New-Item -ItemType Directory -Force $env:PYTHONPATH | Out-Null
git archive -o "$env:YAPPR_DATA_DIR/base.tar" f8eef60 yappr tests
tar -xf "$env:YAPPR_DATA_DIR/base.tar" -C $env:PYTHONPATH
$env:BASE_PYTHON = 'C:/Users/<user>/Documents/Projects/Voice-to-text/.venv/Scripts/python.exe'
cargo test -p yappr-core --locked
cargo test -p yappr-core --lib python_compat -- --ignored --nocapture
cargo clippy -p yappr-core -- -D warnings
cargo build --release -p yappr-core --locked
Push-Location $env:PYTHONPATH
& $env:BASE_PYTHON -m pytest --collect-only -q tests/test_storage.py tests/test_migration.py tests/test_cleanup.py tests/test_llm.py tests/test_learn.py tests/test_screen.py tests/test_google.py tests/test_recovery.py
Pop-Location
```

Each cargo log starts with its command and ends with the exit code. The normal run passed 29 grouped tests. Its one opt-in test passed separately. Python collection enumerates 178 cases. Counts below distinguish grouped port coverage from tests that still need the host app.

| Baseline module | Collected | Cases covered at core level | Rust tests |
|---|---:|---:|---|
| storage | 4 | 4 | storage.rs history, retention, safe_unique, zero_retention_and_recovery |
| migration | 7 | 7 | storage.rs migration and zero_retention_and_recovery, profile.rs isolated_provider_keys |
| cleanup | 13 | 13 | text.rs rules, guard, fallback, dictionary_reapplied, fast_path |
| llm | 23 | 23 | llm_tests.rs messages and openai, storage.rs legacy_provider, profile.rs isolated_provider_keys |
| learn | 60 | 52 pure | text.rs edits and undo, plus six settled-state scenarios in profile.rs |
| screen | 49 | 49 | text.rs screen_cases and hints |
| google | 17 | 14 | google_tests.rs and calendar.rs, plus metadata and link checks |
| recovery | 5 | 0 complete app journeys | storage.rs zero_retention_and_recovery checks folder discovery |
| Total | 178 | 162 | Additional partial coverage below |

The coverage count describes behavioral equivalents, including fixture loops. Python mock-specific assertions such as SDK option objects are replaced by observed request bodies, loopback HTTP timeouts, real throwaway WinVault entries, and synthetic settled edits. The compatibility test compares decoded JSON, including exact prompt strings. Python and Rust each write and read the same scratch profile, using a dedicated random service and removing its three accounts afterward. No Python runs in production.

## Remaining integration assertions

The application owns UI Automation, meeting processing, and browser actions. The following Python cases need those components for their full assertions.

* learn.py — test_watcher_learns_after_typing_settles_and_undo_works, test_half_typed_word_left_to_sit_is_replaced_by_the_finished_one, test_a_slip_then_a_fix_never_learns_from_its_own_result, test_a_learned_spelling_survives_the_sentence_being_deleted, test_undo_then_hand_added_entry_is_never_removed_by_a_later_edit, test_a_grammar_fix_first_doesnt_stop_a_name_fix_after_it. Session tests supply settled changes directly. test_watcher_off_switch and test_leaving_the_box_stops_watching_it require the platform loop.
* google.py — test_summary_lists_attendees_and_call_and_only_names_go_to_ai, test_notes_without_calendar_unchanged, test_open_link_only_opens_google_calendar_and_meet. Core tests exercise event_info, attendee_names, event_block, and allowed_link. Writing and parsing a summary, inspecting its final prompt, and launching a browser belong to the app.
* recovery.py — test_interrupted_call_is_finished_and_its_audio_deleted, test_active_meeting_is_not_recovered, test_piece_transcribed_before_crash_is_not_duplicated, test_one_broken_folder_does_not_block_the_others, test_failed_piece_is_retried_not_deleted_after_a_crash. Core tests cover discovery by marker, unfinished state and leftover FLAC. Transcription, chunk progress, active-call exclusion, cleanup and summary writing live in meeting.py's replacement.

## Integration decisions and limits

* Share one Store across threads. Call migrate_from_murmur before opening it, passing the destination and legacy Vault instances. Only tests inject disposable names. Settings drop unknown fields as Python does. Invalid typed values fall back per field.
* Pass settled edits to learn::Session with the same paste's mutable text and previous reading. Keep the session with its toast IDs. Use Cleaner with a dictionary and settings snapshot. LlmClient takes System::Parts for cacheable cleanup and System::Text for summaries.
* Call CalendarWatcher::tick every 15 seconds on a background thread. It fetches at five-minute intervals and returns prompts once per UID. A bundled Google client goes beside the executable under assets/google-client.json. Use event_info for local persistence and attendee_names for AI hints.
* OAuth and HTTP evidence uses loopback servers. No live provider, interactive browser, installed upgrade or end-to-end application verification was performed. ICS checks cover IANA zones across DST, exceptions, moved and cancelled occurrences, transparent and all-day events. Arbitrary embedded VTIMEZONE definitions, RANGE=THISANDFUTURE and unusual recurrence data remain outside verified coverage. The parser uses chrono-tz plus common Windows aliases and a bounded rrule expansion. Claude retries transient failures once with a fixed short delay. SDK-specific retry timing and all server error text remain unverified.
