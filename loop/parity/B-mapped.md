# Part B mapped to the Rust port

Judged by reading both versions on 2026-12-18; nothing was run. Rust paths are under `crates/`, except `yappr/web`, `tools` and `.githooks`, which are at the repo root. Line numbers are from the working tree while other files in `crates/yappr/src` were being edited, so they may shift. `yappr/web/*` is byte-identical to the Python version. The system prompt and the everyday-word, name and stop-word lists were compared by script and are identical.

Evidence names are files in `loop/evidence/e2e/` (a-k) or `loop/evidence/d7/`.

Counts: 114 MATCH, 17 DIFF-OK, 4 GAP. Untested: 17.

| id | area | behaviour (<=18 words) | rust file:line | rust test(s) name or "none" | real-app evidence | verdict |
|---|---|---|---|---|---|---|
| B001 | cleanup/AI | Rule pass always first: fillers, repeats, dictionary, tidy; plain "er" kept | yappr-core/src/cleanup.rs:18,58 | cleanup.rs fillers_and_stutters_removed; parity_tests.rs text_rules_match_python | none | MATCH |
| B002 | cleanup/AI | Repeated words collapse, except eleven kept doubled | yappr-core/src/cleanup.rs:20,21 | cleanup.rs grammatical_repeats_kept; parity_tests.rs text_rules_match_python | none | MATCH |
| B003 | cleanup/AI | tidy(): spacing, punctuation runs, leading marks, capitals after sentence ends | yappr-core/src/cleanup.rs:48 | cleanup.rs short_text_skips_llm; parity_tests.rs text_rules_match_python | none | MATCH |
| B004 | spelling/learn/screen | Dictionary aliases, longest first, whole words, any case; then stored casing | yappr-core/src/cleanup.rs:34 | cleanup.rs dictionary_aliases_and_casing; dictionary_respects_word_boundaries; parity_tests.rs text_rules_match_python | none | DIFF-OK: replacement is literal; Python would read backslashes in a word as escapes |
| B005 | cleanup/AI | AI skipped when switched off, no client, or no key/URL/model | yappr-core/src/cleanup.rs:323; yappr-core/src/llm.rs:196,348 | llm.rs no_key_means_unavailable; cleanup.rs cleanup_uses_screen_spelling_with_and_without_ai | none | MATCH |
| B006 | cleanup/AI | AI skipped under 4 rule-cleaned words | yappr-core/src/cleanup.rs:323 | cleanup.rs short_text_skips_llm | none | MATCH |
| B007 | cleanup/AI | AI skipped for clean, finished dictation of 16 words or fewer without triggers | yappr-core/src/cleanup.rs:121-132 | cleanup.rs short_clean_dictation_skips_llm_but_anything_to_fix_does_not; parity_tests.rs text_rules_match_python | none | MATCH |
| B008 | cleanup/AI | Dictation without end punctuation always goes to the AI | yappr-core/src/cleanup.rs:132 | cleanup.rs short_clean_dictation_skips_llm_but_anything_to_fix_does_not; parity_tests.rs text_rules_match_python | none | MATCH |
| B009 | cleanup/AI | Triggers judged on raw text; word gate and guard on cleaned text | yappr-core/src/cleanup.rs:323 | cleanup.rs short_clean_dictation_skips_llm_but_anything_to_fix_does_not | none | MATCH |
| B010 | cleanup/AI | Filler-only dictation gives "Didn't catch that", pastes nothing | yappr-core/src/cleanup.rs:323; yappr/src/app.rs:809,822 | none | none | MATCH |
| B011 | cleanup/AI | AI request: prompt parts, transcript tags, kind, timeout, max(256, words x 2.5) tokens | yappr-core/src/cleanup.rs:141,156,323 | cleanup.rs llm_used_and_dictionary_reapplied | a a_hold_dictate.txt | MATCH |
| B012 | cleanup/AI | Fixed system prompt with 6 rules and 9 examples | yappr-core/src/cleanup.rs:68 | cleanup.rs system_prompt_is_verbatim | none | MATCH |
| B013 | cleanup/AI | On-screen hint text, only when a screen term was used | yappr-core/src/cleanup.rs:141 | cleanup.rs system_prompt_is_verbatim; unrelated_screen_changes_nothing_not_even_the_ai_prompt; screen.rs only_the_spellings_used_go_to_the_ai | none | MATCH |
| B014 | cleanup/AI | Any AI failure logs a warning and pastes rules text; no cleanup retry | yappr-core/src/cleanup.rs:323 | cleanup.rs llm_failure_falls_back_to_rules; llm.rs refusal_raises_so_dictation_falls_back_to_rules | none | MATCH |
| B015 | cleanup/AI | Strip fences, dictation/transcript tags and one outer quote pair | yappr-core/src/cleanup.rs:266-269 | cleanup.rs system_prompt_is_verbatim; parity_tests.rs text_rules_match_python | none | MATCH |
| B016 | cleanup/AI | Guard rejects when source or output has no words | yappr-core/src/cleanup.rs:213 | parity_tests.rs text_rules_match_python | none | MATCH |
| B017 | cleanup/AI | Guard novelty limits: 8 content words over 35%, 4 over 50% | yappr-core/src/cleanup.rs:196-213 | cleanup.rs outputs_that_act_on_the_dictation_are_rejected; parity_tests.rs text_rules_match_python | none | MATCH |
| B018 | cleanup/AI | Guard length bounds and 0.45/0.3/0.15 floors; short sources +6 words | yappr-core/src/cleanup.rs:213 | cleanup.rs length_guard; real_cleanups_pass_the_guard; parity_tests.rs text_rules_match_python | none | MATCH |
| B019 | cleanup/AI | Guard rejects assistant openers unless the speaker said them | yappr-core/src/cleanup.rs:161,213 | cleanup.rs llm_answering_instead_of_cleaning_is_rejected; real_cleanups_pass_the_guard; parity_tests.rs text_rules_match_python | none | MATCH |
| B020 | cleanup/AI | Guard rejects lists unless two different ordinals were spoken | yappr-core/src/cleanup.rs:167-174 | cleanup.rs checklist_from_llm_falls_back_to_the_spoken_words; outputs_that_act_on_the_dictation_are_rejected; parity_tests.rs text_rules_match_python | none | MATCH |
| B021 | cleanup/AI | Guard rejects headings, bold, fences, checkboxes not in the source | yappr-core/src/cleanup.rs:168 | cleanup.rs outputs_that_act_on_the_dictation_are_rejected; real_cleanups_pass_the_guard; parity_tests.rs text_rules_match_python | none | MATCH |
| B022 | cleanup/AI | Guard rejects dropped spoken requests unless corrected in that or a later sentence | yappr-core/src/cleanup.rs:183-190,213 | cleanup.rs outputs_that_act_on_the_dictation_are_rejected; real_cleanups_pass_the_guard; parity_tests.rs text_rules_match_python | none | MATCH |
| B023 | cleanup/AI | Dictionary then screen spellings re-applied after the AI | yappr-core/src/cleanup.rs:323 | cleanup.rs llm_used_and_dictionary_reapplied; cleanup_uses_screen_spelling_with_and_without_ai | a a_hold_dictate.txt (method llm) | MATCH |
| B024 | cleanup/AI | Dictionary words in a separate part after the fixed prompt | yappr-core/src/cleanup.rs:141 | cleanup.rs llm_used_and_dictionary_reapplied | none | MATCH |
| B025 | cleanup/AI | Providers, addresses and transport; unknown provider uses the OpenAI-compatible client | yappr-core/src/llm.rs:158,261,445; yappr-core/src/config.rs:64 | llm.rs factory_picks_provider | a a_hold_dictate.txt (OpenAI-compatible, local) | MATCH after a fix; proven by `factory_picks_provider` |
| B026 | cleanup/AI | OpenAI-compatible request body and headers | yappr-core/src/llm.rs:200 | llm.rs openai_compatible_joins_prompt_parts | a a_hold_dictate.txt | MATCH |
| B027 | cleanup/AI | OpenAI-compatible reply parsing, usage numbers, error texts cut to 300/200 | yappr-core/src/llm.rs:232-256 | llm.rs openai_compatible_joins_prompt_parts; connection_errors_are_plain | a a_hold_dictate.txt | MATCH |
| B028 | cleanup/AI | Claude body: thinking off and low effort for dictation/test, no temperature | yappr-core/src/llm.rs:290 | llm.rs dictation_request_is_fast_and_text_only; meeting_summary_keeps_thinking_and_logs_cost | none | MATCH |
| B029 | cleanup/AI | Claude 1-hour prompt cache on the first part only | yappr-core/src/llm.rs:290 | llm.rs fixed_prompt_is_cached_and_cache_cost_logged | none | MATCH |
| B030 | cleanup/AI | Claude retried once on 429/5xx/connection; OpenAI-compatible never | yappr-core/src/llm.rs:343,352 | llm.rs claude_errors_are_worded_like_python_and_retried_once | none | MATCH |
| B031 | cleanup/AI | Claude error wording for key, rate limit, status, connection, refusal | yappr-core/src/llm.rs:333,352 | llm.rs claude_errors_are_worded_like_python_and_retried_once; refusal_raises_so_dictation_falls_back_to_rules | none | MATCH |
| B032 | cleanup/AI | Claude text blocks joined, thinking ignored, stripped | yappr-core/src/llm.rs:352 | llm.rs dictation_request_is_fast_and_text_only | none | MATCH |
| B033 | cleanup/AI | No key raises "no API key configured" before any network | yappr-core/src/llm.rs:200,352 | llm.rs no_key_means_unavailable | none | MATCH |
| B034 | cleanup/AI | Default model and prices per provider | yappr-core/src/config.rs:60 | llm.rs new_install_defaults_to_claude_haiku | none | MATCH |
| B035 | cleanup/AI | Switching service swaps model and prices only from the old defaults | yappr/web/app.js:317 | none | none | MATCH |
| B036 | cleanup/AI | Timeouts: dictation 4 s, test 15 s, summary 120 s | yappr-core/src/config.rs:244; yappr/src/api.rs:374; yappr-core/src/meeting_text.rs:210 | none | none | DIFF-OK: limits the whole call, not each socket read; never waits longer |
| B037 | cleanup/AI | Summaries use the summary model, 120 s, thinking kept, 16000 tokens | yappr-core/src/meeting_text.rs:169,210; yappr-core/src/llm.rs:290 | llm.rs meeting_summary_keeps_thinking_and_logs_cost | g g_meeting.txt (one call) | MATCH |
| B038 | cleanup/AI | Test connection: address check, box or saved key, sample sentence, "Connected" text | yappr/src/api.rs:374 | none | none | MATCH |
| B039 | cleanup/AI | Test-connection failures shown as plain sentences | yappr-core/src/llm.rs:200,495 | llm.rs connection_errors_are_plain | none | MATCH after a fix; proven by `connection_errors_are_plain` |
| B040 | privacy/security | Base URL https only, http just for this PC | yappr-core/src/llm.rs:102 | llm.rs base_url_must_be_https_unless_local; plain_http_base_url_never_sends_the_key | f f_window.txt | MATCH |
| B041 | privacy/security | Redirects never followed with the key | yappr-core/src/llm.rs:158,232 | llm.rs redirects_are_not_followed_with_the_key | none | DIFF-OK: Claude redirects refused as well; Python's SDK would follow them |
| B042 | data/storage/retention/migration | usage.jsonl line per successful AI call, cache fields only when non-zero | yappr-core/src/llm.rs:136 | llm.rs fixed_prompt_is_cached_and_cache_cost_logged; meeting_summary_keeps_thinking_and_logs_cost | none | MATCH |
| B043 | cleanup/AI | Cost formula with 0.1x cache read and 2x cache write | yappr-core/src/llm.rs:130 | llm.rs fixed_prompt_is_cached_and_cache_cost_logged | none | MATCH |
| B044 | cleanup/AI | "What it's cost": 30-day totals and projected month | yappr-core/src/llm.rs:454; yappr/web/app.js:249 | llm.rs usage_summary_counts_recent_days_only | f f_window.txt (zero usage) | MATCH |
| B045 | privacy/security | Keys in Credential Manager under Yappr, per provider | yappr-win/src/secrets.rs:132; yappr-core/src/config.rs:27 | migration_tests.rs keys_are_stored_per_provider; secrets.rs python_keyring_interop; roundtrip_and_collision_rule | none | MATCH |
| B046 | privacy/security | Empty key deletes; window strips spaces; unknown service refused; client rebuilt | yappr/src/api.rs:365; yappr-core/src/config.rs:475 | migration_tests.rs keys_are_stored_per_provider (store part only) | none | MATCH |
| B047 | privacy/security | Env key per provider, MURMUR fallback, beats stored key | yappr-core/src/config.rs:35,468 | migration_tests.rs env_key_override_only_applies_to_its_own_provider; old_env_var_names_still_work | a a_hold_dictate.txt (YAPPR_API_KEY) | MATCH |
| B048 | privacy/security | Credential store failure means no key, rules cleanup used | yappr-core/src/config.rs:468 | none | none | MATCH |
| B049 | privacy/security | Only text, dictionary and at most 12 matched screen terms go out | yappr-core/src/cleanup.rs:323; yappr-core/src/screen.rs:35,285 | screen.rs only_the_spellings_used_go_to_the_ai | none | MATCH |
| B050 | privacy/security | Settings window browser flags and reputation checks off | yappr/src/window.rs:26,192 | none | none | MATCH |
| B051 | privacy/security | Random named pipe with random key; private methods refused | yappr/src/pipe.rs:54,126 | pipe.rs round_trip_and_key_check | f f_window.txt | DIFF-OK: window sends the key itself, not an HMAC challenge; same protection |
| B052 | privacy/security | Google read-only scopes, token in Credential Manager, attendee names only to AI | yappr-core/src/google.rs:35-37; meeting_text.rs:179 | google.rs connect_saves_refresh_token_and_uses_pkce; meeting_text/tests.rs summary_lists_attendees_and_call_and_only_names_go_to_ai | none | MATCH |
| B053 | privacy/security | Repo secret scan in pre-commit and CI | tools/scan_history.py:13 (identical); .githooks/pre-commit | none | none | MATCH |
| B054 | spelling/learn/screen | Learning watches only after a successful paste, if on and not blank | yappr-core/src/learn.rs:347; yappr/src/app.rs:844 | learn.rs watcher_off_switch | none | MATCH |
| B055 | spelling/learn/screen | A new dictation stops watching the last paste first | yappr/src/app.rs:717; yappr-core/src/learn.rs:342 | none | none | MATCH |
| B056 | spelling/learn/screen | Wait 0.35 s, read box by UI Automation, never passwords; log if unseen | yappr-core/src/learn.rs:372; yappr-win/src/uia.rs:220 | learn.rs paste_not_in_box_teaches_nothing; uia/tests.rs a_password_box_is_never_read; text_pattern_first_then_value | d d_back_to_back.txt (the "can't see" log line) | MATCH |
| B057 | spelling/learn/screen | Poll 0.6 s for 20 s, then 1.5 s, to 120 s; settle 3 s | yappr-core/src/learn.rs:304,372 | learn.rs watcher_learns_after_typing_settles_and_undo_works; half_typed_word_left_to_sit_is_replaced_by_the_finished_one | none | MATCH |
| B058 | spelling/learn/screen | Leaving the box stops watching; settled text still judged | yappr-core/src/learn.rs:372 | learn.rs leaving_the_box_stops_watching_it | none | MATCH |
| B059 | spelling/learn/screen | Paste located by token match covering at least 60% | yappr-core/src/learn.rs:79 | learn.rs paste_not_in_box_teaches_nothing; difflib.rs matches_python_on_random_cases | none | MATCH |
| B060 | spelling/learn/screen | Only 1-2 small pure replacements inside the paste count | yappr-core/src/learn.rs:186 | learn.rs other_edits_teach_nothing; fixing_my_own_typo_outside_the_paste_teaches_nothing; parity_tests.rs text_rules_match_python | none | MATCH |
| B061 | spelling/learn/screen | New spelling must look like a name | yappr-core/src/learn.rs:138 | learn.rs respellings_are_learned; other_edits_teach_nothing; parity_tests.rs text_rules_match_python | none | MATCH |
| B062 | spelling/learn/screen | Case-only changes need inner or double capitals, not everyday words | yappr-core/src/learn.rs:138 | learn.rs respellings_are_learned; other_edits_teach_nothing; parity_tests.rs text_rules_match_python | none | MATCH |
| B063 | spelling/learn/screen | Apostrophes, everyday swaps and inflections teach nothing | yappr-core/src/learn.rs:115-138 | learn.rs other_edits_teach_nothing; parity_tests.rs text_rules_match_python | none | MATCH |
| B064 | spelling/learn/screen | Similarity thresholds 0.65, 0.6, or 0.5 with same first letter | yappr-core/src/learn.rs:138 | learn.rs respellings_are_learned; other_edits_teach_nothing; parity_tests.rs text_rules_match_python | none | MATCH |
| B065 | spelling/learn/screen | Sentence-start rule for the first token and after . ! ? | yappr-core/src/learn.rs:28,186 | learn.rs respellings_are_learned; parity_tests.rs text_rules_match_python | none | MATCH |
| B066 | spelling/learn/screen | Learning adds an entry; everyday words and common names never become aliases | yappr-core/src/learn.rs:223 | learn.rs learned_spelling_is_used_next_time; a_name_that_is_an_everyday_word_never_rewrites_that_word | none | MATCH |
| B067 | spelling/learn/screen | New spelling removed from the old spelling's aliases; Undo restores | yappr-core/src/learn.rs:223 | learn.rs undo_puts_back_what_it_took_from_a_hand_added_entry; old_spelling_entry_cannot_undo_the_new_one | none | MATCH |
| B068 | spelling/learn/screen | "Added X to dictionary" 6 s with Undo; notification if bar hidden | yappr/src/app.rs:541 | none | none | MATCH |
| B069 | spelling/learn/screen | Undo removes only what learning added, at most once | yappr-core/src/learn.rs:223,421 | learn.rs undo_removes_the_entry_completely; undo_then_hand_added_entry_is_never_removed_by_a_later_edit | none | MATCH |
| B070 | spelling/learn/screen | Re-fixing a just-learned word replaces the earlier learn | yappr-core/src/learn.rs:421 | learn.rs half_typed_word_left_to_sit_is_replaced_by_the_finished_one; a_slip_then_a_fix_never_learns_from_its_own_result | none | MATCH |
| B071 | spelling/learn/screen | Half-typed words re-judged later; other edits re-base the watch | yappr-core/src/learn.rs:472,489 | learn.rs a_grammar_fix_first_doesnt_stop_a_name_fix_after_it; a_learned_spelling_survives_the_sentence_being_deleted | none | MATCH |
| B072 | spelling/learn/screen | Two fixes in one edit judged separately | yappr-core/src/learn.rs:186 | learn.rs two_fixes_at_once_learn_only_the_name | none | MATCH |
| B073 | spelling/learn/screen | Learning stores only the entry; box text never logged | yappr-core/src/learn.rs:421 | none | none | MATCH |
| B074 | spelling/learn/screen | Screen spellings off by default; window read before the mic opens | yappr/src/app.rs:717-719; yappr-core/src/config.rs:244 | none | none | MATCH |
| B075 | spelling/learn/screen | Window reading: documents only, no tabs or passwords, 1.5 s, 300,000 characters | yappr-win/src/uia.rs:31-36,249 | uia/tests.rs only_the_page_is_read_not_tabs_address_bar_or_passwords; a_browser_without_its_page_tree_yet_gives_nothing_not_the_frame; duplicates_and_limit | none | MATCH |
| B076 | spelling/learn/screen | Keeps 50 emails and 400 capitalised uncommon words, in memory | yappr-core/src/screen.rs:33,46,54 | screen.rs terms_are_names_emails_and_brands_not_everyday_words; parity_tests.rs text_rules_match_python | none | MATCH |
| B077 | spelling/learn/screen | Waits at most 0.25 s for the screen, then goes without | yappr/src/app.rs:34,797; yappr-core/src/screen.rs:334,346 | none (screen.rs reader_runs_in_background_and_survives_errors covers failures only) | none | MATCH |
| B078 | spelling/learn/screen | Capitalised name replaced by the single screen term sounding alike | yappr-core/src/screen.rs:123 | screen.rs uses_screen_spelling; never_forces_a_wrong_match; parity_tests.rs text_rules_match_python | none | MATCH |
| B079 | spelling/learn/screen | spelling_key rules | yappr-core/src/screen.rs:85,117 | screen.rs spelling_keys; parity_tests.rs text_rules_match_python | none | MATCH |
| B080 | spelling/learn/screen | Written emails fixed to the one matching on-screen address | yappr-core/src/screen.rs:180,196 | screen.rs uses_screen_spelling; never_forces_a_wrong_match; parity_tests.rs text_rules_match_python | none | MATCH |
| B081 | spelling/learn/screen | Spoken emails become the on-screen address | yappr-core/src/screen.rs:139-196 | screen.rs uses_screen_spelling; never_forces_a_wrong_match; parity_tests.rs text_rules_match_python | none | MATCH |
| B082 | spelling/learn/screen | Emails, web addresses and lowercase words never respelled | yappr-core/src/screen.rs:30,285 | screen.rs never_forces_a_wrong_match; parity_tests.rs text_rules_match_python | none | MATCH |
| B083 | spelling/learn/screen | Works with and without AI; only used terms, at most 12, sent | yappr-core/src/screen.rs:35,285; yappr-core/src/cleanup.rs:323 | cleanup.rs cleanup_uses_screen_spelling_with_and_without_ai; unrelated_screen_changes_nothing_not_even_the_ai_prompt; screen.rs only_the_spellings_used_go_to_the_ai | none | MATCH |
| B084 | window pages | Settings > Spelling texts | yappr/web/app.js:254 | none | none | MATCH |
| B085 | data/storage/retention/migration | Settings defaults: AI and spelling | yappr-core/src/config.rs:244 | llm.rs new_install_defaults_to_claude_haiku; config.rs defaults_match_python (not every value) | none | MATCH |
| B086 | data/storage/retention/migration | Settings defaults: speech engine and microphone | yappr-core/src/config.rs:244 | config.rs defaults_match_python (field count only) | none | MATCH |
| B087 | data/storage/retention/migration | Settings defaults: meetings, calendar, voice, bar, update | yappr-core/src/config.rs:84,244 | config.rs defaults_match_python; migration_tests.rs fresh_install_without_murmur | none | MATCH |
| B088 | data/storage/retention/migration | settings.json holds every field, indented, replaced atomically | yappr-core/src/config.rs:419 | config.rs loads_python_file_and_ignores_unknown_and_bad_types | f f_window.txt; d7/upgrade-from-python.txt | DIFF-OK: accents written literally instead of \u escapes; both versions read either |
| B089 | data/storage/retention/migration | Missing or corrupt settings give defaults; unknown keys ignored | yappr-core/src/config.rs:287,375 | config.rs loads_python_file_and_ignores_unknown_and_bad_types | d7/upgrade-from-python.txt | DIFF-OK: a wrong-typed value falls back to its default instead of crashing later |
| B090 | data/storage/retention/migration | Settings from before Claude support keep OpenAI | yappr-core/src/config.rs:287 | llm.rs settings_saved_before_claude_support_keep_openai | none | MATCH |
| B091 | window pages | Window may only change the listed keys; others dropped | yappr-core/src/config.rs:277; yappr/src/api.rs:456 | api.rs settings_coerce_like_python | none | MATCH |
| B092 | window pages | Validation order; one bad value saves nothing | yappr/src/api.rs:338,456 | api.rs settings_reject_bad_values_and_change_nothing | f f_window.txt | MATCH |
| B093 | window pages | Coercion of booleans, numbers, strings, with three error texts | yappr/src/api.rs:456,534 | api.rs settings_coerce_like_python; settings_reject_bad_values_and_change_nothing | f f_window.txt | MATCH |
| B094 | data/storage/retention/migration | Retention under 1 day refused; confirm before shortening | yappr/src/api.rs:456; yappr/web/app.js:307 | api.rs settings_reject_bad_values_and_change_nothing | none | MATCH |
| B095 | window pages | Read speed clamped 0.8-2.0; unknown voice becomes af_heart | yappr/src/api.rs:514-518; yappr-tts/src/lib.rs:50 | api.rs settings_coerce_like_python | none | MATCH |
| B096 | window pages | Empty or bad number boxes never save, with message | yappr/web/app.js:302 | none | f f_window.txt | MATCH |
| B097 | window pages | After saving: file written, speed, bar, AI client, mic, calendar updated | yappr/src/api.rs:338,524; yappr/src/app.rs:370 | api.rs settings_that_cannot_be_written_are_not_used | f f_window.txt (file and "Saved" only) | DIFF-OK: a failed write shows an error text and restores old values |
| B098 | data/storage/retention/migration | Data folder from env, else local app data | yappr-core/src/config.rs:74 | migration_tests.rs old_env_var_names_still_work | every e2e journey (YAPPR_DATA_DIR) | MATCH |
| B099 | data/storage/retention/migration | Data folder file names and log rotation | yappr/src/logging.rs:9; yappr-core/src/config.rs:368,371 | logging.rs rotates_at_one_megabyte | d7/upgrade-from-python.txt | DIFF-OK: same names, plus espeak-ng and tts_voices.npz |
| B100 | data/storage/retention/migration | dictionary.json shape, accents literal, atomic, trimmed on load | yappr-core/src/config.rs:385,447 | config.rs dictionary_round_trip_and_cleanup | d7/upgrade-from-python.txt | DIFF-OK: one bad entry is skipped; Python emptied the whole list |
| B101 | data/storage/retention/migration | All dictionary changes share one locked read-change-write | yappr-core/src/config.rs:439 | learn.rs undo_then_hand_added_entry_is_never_removed_by_a_later_edit | none | MATCH |
| B102 | spelling/learn/screen | My words add and remove: trimmed, comma split, case-insensitive | yappr/src/api.rs:400,415 | none | f f_window.txt (add and remove) | MATCH |
| B103 | data/storage/retention/migration | history.jsonl line after each paste attempt, even failed | yappr/src/app.rs:827-837; yappr-core/src/storage.rs:29 | storage.rs history_roundtrip | a a_hold_dictate.txt | MATCH |
| B104 | data/storage/retention/migration | Empty dictation writes no history; learning starts after a good paste | yappr/src/app.rs:797-844 | none | none | MATCH |
| B105 | data/storage/retention/migration | read_history: last N, newest first, bad lines skipped | yappr-core/src/storage.rs:43 | storage.rs history_roundtrip | none | MATCH |
| B106 | data/storage/retention/migration | Welcome skipped if .onboarded or history exists; finishing writes marker | yappr-core/src/config.rs:458,462 | none | h h_first_run.txt (marker half only) | MATCH |
| B107 | data/storage/retention/migration | Purge at startup after recovery, then every 6 hours | yappr/src/app.rs:559-576 | none | none | MATCH |
| B108 | data/storage/retention/migration | Purge history older than retention, minimum 1 day, bad lines kept | yappr-core/src/storage.rs:106 | storage.rs purge_removes_old_history_and_meetings_only; zero_retention_is_clamped_and_unfinished_calls_survive | none | MATCH |
| B109 | data/storage/retention/migration | Purge only marked meeting folders, by marker time | yappr-core/src/storage.rs:24,106 | storage.rs purge_removes_old_history_and_meetings_only; murmur_meeting_folders_still_recognised | none | MATCH |
| B110 | data/storage/retention/migration | Unfinished meetings get 30 extra days | yappr-core/src/storage.rs:106,176 | storage.rs zero_retention_is_clamped_and_unfinished_calls_survive | none | MATCH |
| B111 | data/storage/retention/migration | Usage and log files never purged by retention | yappr-core/src/storage.rs:106 | none | none | MATCH |
| B112 | data/storage/retention/migration | Meeting folder naming, clash numbers, marker time | yappr-core/src/storage.rs:53,79 | storage.rs meeting_dir_names_are_safe_and_unique; safe_name_rules; parity_tests.rs text_rules_match_python | g g_meeting.txt | MATCH |
| B113 | data/storage/retention/migration | Migration before store and single-instance check; once; off with data-folder env | yappr/src/app.rs:1192-1196; yappr-core/src/config.rs:134 | migration_tests.rs runs_once_and_never_overwrites_yappr_data | none | MATCH |
| B114 | data/storage/retention/migration | Murmur files copied, never moved, only if no Yappr settings | yappr-core/src/config.rs:118,148 | migration_tests.rs copies_settings_history_and_keys_without_touching_murmur; runs_once_and_never_overwrites_yappr_data | none | MATCH after a fix; proven by `a_murmur_file_that_cannot_be_copied_is_tried_again_next_time` |
| B115 | data/storage/retention/migration | Old Murmur notes folder pinned unless customised | yappr-core/src/config.rs:163 | config.rs murmur_migration_copies_once_and_pins_meetings; migration_tests.rs custom_meetings_folder_kept | none | MATCH |
| B116 | data/storage/retention/migration | Murmur API keys copied only when Yappr has none | yappr-core/src/config.rs:180 | migration_tests.rs existing_yappr_key_wins; copies_settings_history_and_keys_without_touching_murmur | none | DIFF-OK: log shows the error text per key instead of its class |
| B117 | data/storage/retention/migration | Migration marker always written; actions and failures logged | yappr-core/src/config.rs:201; yappr/src/app.rs:1200 | migration_tests.rs fresh_install_without_murmur | none | MATCH after a fix; proven by `a_murmur_file_that_cannot_be_copied_is_tried_again_next_time` |
| B118 | data/storage/retention/migration | Start-with-Windows entry moved from Murmur to Yappr | yappr-win/src/system.rs:267,287; yappr/src/app.rs:1207 | system/tests.rs migrate_moves_the_murmur_run_value; migrate_replaces_the_murmur_startup_folder_shortcut; migrate_leaves_an_unrelated_shortcut_and_startup_off | none | DIFF-OK: entry starts yappr.exe instead of pythonw -m yappr |
| B119 | data/storage/retention/migration | MURMUR_ names used when YAPPR_ is empty or unset | yappr-core/src/config.rs:43 | migration_tests.rs old_env_var_names_still_work | none | MATCH |
| B120 | data/storage/retention/migration | Test data folder gives its own mutex and no migration | yappr-win/src/system.rs:92; yappr/src/app.rs:1193 | system/tests.rs instance_names; single_instance_interoperates_with_python | j j_single_instance.txt | MATCH |
| B121 | privacy/security | API key env overrides | yappr-core/src/config.rs:35,468 | migration_tests.rs env_key_override_only_applies_to_its_own_provider | a a_hold_dictate.txt (YAPPR_API_KEY) | MATCH |
| B122 | performance/resources | YAPPR_DEBUG also logs to stderr | yappr/src/logging.rs:53 | none | none | DIFF-OK: windowed exe has no console; shown only when stderr is redirected |
| B123 | window pages | YAPPR_TEST_OPEN_WINDOW opens that page after 600 ms | yappr/src/app.rs:416 | none | f f_window.txt | MATCH |
| B124 | meetings | YAPPR_FAKE_MEETING and its speed replace call devices | yappr/src/app.rs:900; yappr-win/src/capture.rs:904 | capture/tests.rs file_capture_plays_both_tracks | g g_meeting.txt | MATCH |
| B125 | dictation | YAPPR_FAKE_MIC feeds a WAV | yappr-win/src/capture.rs:727 | capture/tests.rs fake_mic_plays_the_file_in_real_time_then_silence | a a_hold_dictate.txt | DIFF-OK: also accepts the MURMUR_ name; test-only switch |
| B126 | hotkeys | YAPPR_TEST_CHORD changes the dictation keys | yappr-win/src/hotkeys.rs:453 | hotkeys/tests.rs test_chord_ctrl_alt_and_product_chord_ignored; bad_chord_rejected | a a_hold_dictate.txt | DIFF-OK: also accepts the MURMUR_ name; test-only switch |
| B127 | calendar/Google | Google client ID from env, then file, then bundled | yappr-core/src/google.rs:120 | google.rs client_file_from_google_cloud; no_client_id_says_so | none | MATCH |
| B128 | updates/install | Update source and timing overrides, "not GitHub" log line | yappr/src/updater.rs:39-79,477 | updater.rs the_first_automatic_check_runs_soon_after_boot | d7/upgrade-from-python.txt | DIFF-OK: git source variable superseded by YAPPR_UPDATE_EDGE_URL; timings unchanged |
| B129 | updates/install | Update nonce removed after reading; helper waits 120 s for health | yappr/src/updater.rs:365; update_helper.rs:28,186 | updater.rs started_by_a_helper_leaves_a_marker_the_python_bridge_can_still_see; update_helper.rs helper_installs_and_starts_the_new_version | d7/upgrade-from-python.txt | MATCH |
| B130 | window pages | Window pipe, key, test-folder and browser-argument variables | yappr/src/app.rs:1108; yappr/src/window.rs:26,62,147 | none | f f_window.txt | DIFF-OK: browser arguments passed to WebView2 directly, not by environment variable |
| B131 | performance/resources | BLAS thread limits set on import | n/a | none | none | DIFF-OK: Python/NumPy-only memory setting; the Rust app has no BLAS |
| B132 | data/storage/retention/migration | LOCALAPPDATA and APPDATA used for base folders | yappr-core/src/config.rs:70; yappr-win/src/system.rs:262 | none | none | MATCH |
| B133 | privacy/security | Key never logged or sent to the page; has_key only | yappr/src/api.rs:139; yappr/web/app.js:243 | none | none | MATCH |
| B134 | privacy/security | Screen and box text kept in memory only | yappr-core/src/screen.rs:39,326; yappr-core/src/learn.rs:372 | none | none | MATCH |
| B135 | cleanup/AI | AI helper row text | yappr/web/app.js:241 | none | f f_window.txt | MATCH |

## Gaps

Most serious first.

### B025: Windows proxy and certificates are ignored
- **Python:** the OpenAI-compatible service is called through `urllib` (`yappr/llm.py:52`), which uses the Windows proxy setting and the Windows certificate store. The Claude SDK's HTTP client also follows the Windows proxy.
- **Rust:** `agent()` (`crates/yappr-core/src/llm.rs:158`) uses ureq's defaults: built-in public root certificates only, and a proxy only from environment variables. `Cargo.toml:23` turns on just `rustls` and `json`.
- **User impact:** AI cleanup stops working after the upgrade on a PC with a system proxy, with HTTPS inspection, or with a private certificate on the user's own AI server. Dictation quietly falls back to simple rules, and meeting notes get no summary. The same defaults are used in `google.rs:263`, `calendar.rs:227`, `updater.rs:200` and `models.rs:99`, so sign-in, calendar, updates and downloads are exposed too.
- **Fix:** turn on ureq's `platform-verifier` and `win-system-proxy` features, set `RootCerts::PlatformVerifier` in one shared agent builder, and use it in all five places. Confirm with a local HTTPS server whose certificate is only in the Windows store.

### B039: wrong advice when the AI address can't be found
- **Python:** offline or with a misspelled address, `urllib` says "getaddrinfo failed", and `plain_error` (`yappr/api.py:105-106`) answers "Couldn't reach the AI service. Check your internet connection and the service address."
- **Rust:** `crates/yappr-core/src/llm.rs:228` passes on ureq's own text. On Windows a failed lookup should read "io: No such host is known. (os error 11001)", which matches nothing in `plain_error` (`llm.rs:495`), so the user sees "Couldn't connect to the AI service. Check the key and try again." ureq's other wording, "host not found", matches "not found" and blames the address or model name. Read from ureq's source, not run.
- **User impact:** Test connection for an OpenAI-compatible service tells people to check their key when the internet or the address is the problem. Claude is not affected.
- **Fix:** where the error is `HostNotFound`, or an I/O error with code 11001-11004, return text containing "getaddrinfo failed". Add a case to `connection_errors_are_plain` using `https://localhost.invalid/v1`.

### B114: a Murmur file that fails to copy is skipped silently
- **Python:** a copy error stops the migration before the marker is written (`yappr/config.py:89-98`), so the next start tries again.
- **Rust:** `crates/yappr-core/src/config.rs:156-159` ignores the error, carries on, and writes the marker at line 201.
- **User impact:** rare. Someone upgrading from Murmur while a file is locked could start for good without their old history, dictionary or settings. The Murmur files are still there, so nothing is destroyed.
- **Fix:** on a copy error, return it before writing the marker and remove the half-copied file. Copy `settings.json` last, because once it exists nothing more is copied (Python has this weakness too).

### B117: a failed migration is never logged
- **Python:** logs "migration failed: ..." (`yappr/app.py:702-707`) and leaves no marker.
- **Rust:** `crates/yappr-core/src/config.rs:156-159,201` records nothing for a failed item, and drops errors from writing the notes-folder setting or the marker. `crates/yappr/src/app.rs:1200` can only log what succeeded.
- **User impact:** the same rare case as B114, with nothing in the log to explain it.
- **Fix:** return a `Result` from `migrate_from_murmur` and log "migration failed: ..." in `app.rs`. One change fixes B114 and B117.

### Fixed while this was being written
- **B097:** `save_settings` used to answer "ok" when `settings.json` couldn't be written. The working tree now returns "Couldn't save your settings. Is the disk full?" and restores the old values (`api.rs:338,524`), with the test `settings_that_cannot_be_written_are_not_used`. Both were uncommitted when read.

## Untested

17 rows a user could notice with neither a Rust test nor real-app evidence:

- **B010**: saying only "um" shows "Didn't catch that". No Python test either.
- **B035**: switching service swaps the model and prices. Page code, identical to Python. No Python test either.
- **B036**: dictation falls back after 4 s; the test button waits 15 s, summaries 120 s. The cited Python test (`test_llm.py::test_dictation_request_is_fast_and_text_only`) checks the request shape, not the waits.
- **B038**: "Connected. Replied in N s" and the sample line. No Python test either.
- **B048**: a failing Credential Manager leaves rules cleanup working. No Python test either.
- **B050**: the settings window makes no background connections. Python had only the by-hand `tools/netwatch_window.py`.
- **B055**: a second dictation stops learning from the first. Python test: `test_window_api.py::test_the_window_is_read_only_when_screen_context_is_on`.
- **B068**: toast with Undo, or a notification when the bar is hidden. Python test: `test_window_api.py::test_a_learned_word_is_always_announced`.
- **B073**: box text never reaches the log or disk. No Python test either.
- **B074**: screen reading is off by default and runs only when on. Python tests: `test_window_api.py::test_spelling_switches_default_and_save` and `test_the_window_is_read_only_when_screen_context_is_on`.
- **B077**: a slow screen read holds up the paste at most 0.25 s. No Python test either.
- **B084**: texts on the Spelling page. Page file identical to Python; the f_window dump stops before them. No Python test either.
- **B104**: a silent dictation leaves no history line. No Python test either.
- **B107**: the purge really runs at startup and every 6 hours. k_recovery shows recovery only. No Python test either.
- **B111**: usage history survives the purge. No Python test either.
- **B133**: the saved key is never sent to the page. No Python test either.
- **B134**: screen text is never saved. No Python test either.

Not counted, because a user wouldn't notice: B053 (repo scan), B122 (debug switch), B131 (Python only), B132 (folder variables).

### Partly tested (not counted above)
- **B046**: "Unknown AI service", trimming the key and rebuilding the client have no test.
- **B085-B087**: `defaults_match_python` checks four values and the number of fields. The other defaults were compared by reading.
- **B094**: the "Anything older is deleted for good" question before shortening retention has no evidence. The refusal below 1 day is tested.
- **B097**: nothing shows that a changed model, mic or bar setting takes effect without a restart.
- **B102**: replacing an entry that differs only in capitals is not tested.
- **B106**: "history exists, so skip the welcome" is not tested. Finishing the welcome is.
- **B108-B110**: the purge logic is tested; B107 covers whether it is started.

### Python tests with no equivalent Rust test
All in `tests/test_window_api.py`:
- `test_the_window_is_read_only_when_screen_context_is_on` (B055, B074)
- `test_spelling_switches_default_and_save` (B074, B085)
- `test_a_learned_word_is_always_announced` (B068)
- `test_people_who_already_dictated_skip_the_welcome` (B106)
- `test_first_run_flags` (B106; the welcome half is covered by h_first_run)
- `test_words` (B102; add and remove are covered by f_window)

Partly covered: `test_save_settings_applies_and_coerces` (B088, B097). The conversions are in `settings_coerce_like_python` and the file write is in f_window, but "settings reloaded once" is not covered.

Every test cited from `test_cleanup.py`, `test_llm.py`, `test_learn.py`, `test_screen.py`, `test_storage.py`, `test_migration.py`, `test_startup.py` and `test_uia.py` has a Rust test for the same behaviour.

## Easy to miss: checked

All 16 notes in `B.md` hold in Rust, with two intended differences:
- Settings loading now checks types: a wrong-typed value becomes its default (B089).
- `YAPPR_FAKE_MIC` and `YAPPR_TEST_CHORD` also accept the `MURMUR_` name (B125, B126). `YAPPR_UPDATE_HEALTHY_WAIT_S` and `YAPPR_UPDATE_NONCE` still don't.

The note that the marker is written even when nothing was copied also holds, and it is why B114 can't recover.
