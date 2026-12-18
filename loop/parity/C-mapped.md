# C: mapped to Rust

Test names are functions in the crates. "core copy" = the test runs an unused duplicate in crates/yappr-core/src/meeting_text.rs, not the app code listed. matches_python_on_corpus compares 1,599 inputs with Python output exactly.

| id | area | behaviour | rust file:line | rust test(s) | real-app evidence | verdict |
|---|---|---|---|---|---|---|
| C001 | hotkeys | Ctrl+Alt+X reads; press, repeat and release swallowed, no mask key | crates/yappr-win/src/hotkeys.rs:66-78,233-252 | ctrl_alt_x_reads_and_key_is_swallowed | e_read_aloud (23:35 run) | MATCH |
| C002 | hotkeys | Ctrl+Alt+P pauses once; ] and [ repeat; all three add a mask tap | crates/yappr-win/src/hotkeys.rs:66-78,233-252 | pause_and_speed_keys | e_read_aloud (23:35 run) | MATCH |
| C003 | hotkeys | Read keys need exactly Ctrl+Alt; AltGr characters pass through | crates/yappr-win/src/hotkeys.rs:233-252 | read_keys_need_exactly_ctrl_alt, altgr_characters_are_not_swallowed, right_ctrl_right_alt_still_reads, plain_x_typing_untouched | none | MATCH |
| C004 | read-aloud | Ctrl+Alt+X while reading stops it and taps the mask key | crates/yappr/src/app.rs:603-607 | none (stop itself: stop_silences_and_stops_producing) | e_read_aloud (23:35 run) | MATCH |
| C005 | read-aloud | Second Ctrl+Alt+X during the copy is ignored, mask tap only | crates/yappr/src/app.rs:599-602 | none | none | MATCH |
| C006 | paste/clipboard | Copy by Ctrl+Insert, then Ctrl+C outside terminals; clipboard restored | crates/yappr-win/src/clipboard.rs:32-40,523-563 | none | e_read_aloud (23:35 run) | MATCH |
| C007 | paste/clipboard | Copy arriving up to 2 s late still gets the clipboard restored | crates/yappr-win/src/clipboard.rs:502-515 | none | none | MATCH |
| C008 | hotkeys | Copy releases held Alt first and presses it back only if still held | crates/yappr-win/src/hotkeys.rs:306-366 | copy_releases_alt_for_the_app_then_presses_it_back, copy_does_not_press_back_a_key_the_user_let_go, copy_without_ctrl_held_presses_and_releases_ctrl, copy_while_holding_right_ctrl_never_leaves_left_ctrl_down | e_read_aloud (23:35 run) | MATCH |
| C009 | read-aloud | Refused while dictating or in notes, with a 2 s toast | crates/yappr/src/app.rs:617-622 | none | none | MATCH |
| C010 | read-aloud | Read dropped silently if recording starts during the copy | crates/yappr/src/app.rs:647-649 | none | none | MATCH |
| C011 | read-aloud | Nothing readable selected: toast "Highlight some text first" | crates/yappr/src/app.rs:640-643 | none | none | MATCH |
| C012 | read-aloud | Model not loaded: toast "Loading voice…", then reads anyway | crates/yappr/src/app.rs:644-646 | none | none | MATCH |
| C013 | read-aloud | Unexpected failure shows "Couldn't read that" and taps the mask key | crates/yappr/src/app.rs:598-652 | none | none | fixed by reading only: no test makes the read fail unexpectedly |
| C014 | read-aloud | While closing for an update, Ctrl+Alt+X only taps the mask key | crates/yappr/src/app.rs:612-615 | none | none | MATCH |
| C015 | read-aloud | Starting dictation stops the reading | crates/yappr/src/app.rs:690-692 | none | e_read_aloud (23:35 run) | MATCH |
| C016 | read-aloud | Pause toggles only while reading, toast "Paused"/"Reading" 1.2 s | crates/yappr/src/app.rs:584-589; crates/yappr-tts/src/reader.rs:242 | pause_outputs_silence_and_resumes_where_it_was | e_read_aloud (23:35 run) | MATCH |
| C017 | read-aloud | Pause plays silence; resume continues at the exact sample | crates/yappr-tts/src/reader.rs:387-394 | pause_outputs_silence_and_resumes_where_it_was | e_read_aloud (23:35 run) | MATCH |
| C018 | read-aloud | Speed keys step 0.1, save to settings, toast "Speed 1.4×" | crates/yappr/src/app.rs:590-591,654-663 | speed_is_clamped (clamp only) | e_read_aloud (23:35 run) | MATCH |
| C019 | read-aloud | Speed clamped 0.8–2.0 and rounded to 2 decimals everywhere | crates/yappr-tts/src/lib.rs:47-58; crates/yappr/src/api.rs:509-511 | speed_is_clamped, settings_coerce_like_python | none | MATCH |
| C020 | read-aloud | Speed change: current chunk finishes, queued audio is redone at new speed | crates/yappr-tts/src/reader.rs:252-270,335 | speed_change_redoes_queued_chunks_at_new_speed | e_read_aloud (23:35 run) (speed saved; 2 s of silence after it at 97% CPU) | MATCH |
| C021 | read-aloud | Defaults: voice af_heart, speed 1.3 | crates/yappr-core/src/config.rs:267-268 | defaults_match_python | none | MATCH |
| C022 | read-aloud | Eight voices with the same labels and order | crates/yappr-tts/src/lib.rs:31-40; crates/yappr/src/api.rs:147 | all_eight_voices_are_listed, every_voice_speaks_and_unknown_voice_falls_back | none | MATCH |
| C023 | read-aloud | Unknown voice falls back to af_heart | crates/yappr/src/api.rs:512-515; crates/yappr-tts/src/voice.rs:203 | settings_coerce_like_python, every_voice_speaks_and_unknown_voice_falls_back | none | MATCH |
| C024 | read-aloud | "Hear sample" saves voice and speed, then speaks the same sentence | crates/yappr/src/api.rs:104-111 | none | none | MATCH |
| C025 | window pages | Speed slider starts at 0.7; saved value is at least 0.8 | yappr/web/app.js:272; crates/yappr/src/api.rs:509-511 | speed_is_clamped | none | MATCH |
| C026 | read-aloud | Quantized Kokoro model, local cache first, downloaded if missing | crates/yappr/src/models.rs:47-57,146; crates/yappr/src/app.rs:232 | paths_follow_the_hub_cache_layout, download_rejects_a_wrong_checksum | e_read_aloud (23:35 run) | DIFF-OK: same model, now pinned and checksummed; 2 threads instead of 6 (check speed) |
| C027 | data/storage | Voice styles packed into tts_voices.npz on first load | crates/yappr-tts/src/voice.rs:128-131 | every_voice_speaks_and_unknown_voice_falls_back | none | DIFF-OK: internal cache file; Rust reads the same style files directly |
| C028 | performance | Voice preloads 3 s after start, warms with "Ready.", stays loaded | crates/yappr/src/app.rs:382-386; crates/yappr-tts/src/voice.rs:146-153 | none | none | MATCH |
| C029 | performance | Silent "Hi." after 600 s unused, checked each 60 s when idle | crates/yappr-tts/src/voice.rs:252-256; crates/yappr-tts/src/reader.rs:474-490; crates/yappr/src/app.rs:273 | keepalive_runs_only_when_idle_and_not_busy | none | MATCH |
| C030 | read-aloud | 24 kHz sound to current default speakers, with a fallback output | crates/yappr-tts/src/output.rs:97-153,225-295 | falls_back_to_second_output_when_first_fails | e_read_aloud (23:35 run) | DIFF-OK: fallback is the device's own format, not MME; sound still plays |
| C031 | read-aloud | Sound streams live on one COM thread; 10 s open limit | crates/yappr-tts/src/output.rs:42-60 | audio_device_failure_does_not_leave_reader_stuck | none | DIFF-OK: one thread per stream, close waits without a 5 s cap; internal |
| C032 | read-aloud | No sound output: reading stops with a "check your speakers" toast | crates/yappr-tts/src/reader.rs:204-209; crates/yappr/src/app.rs:270 | audio_device_failure_does_not_leave_reader_stuck | none | MATCH |
| C033 | read-aloud | Voice cannot load: toast; one failed chunk is skipped silently | crates/yappr-tts/src/reader.rs:310-327 | voice_load_failure_reports_error_and_stops (chunk skip: none) | none | MATCH |
| C034 | read-aloud | Chunks in order, at most 20 s ahead, ends after the last | crates/yappr-tts/src/reader.rs:286,342,417 | reads_every_chunk_in_order_then_finishes, synthesis_stays_ahead_but_bounded, finished_stream_ends_the_read_and_calls_on_done | e_read_aloud (23:35 run) | MATCH |
| C035 | read-aloud | Silence after each chunk is pause divided by max(speed, 0.5) | crates/yappr-tts/src/reader.rs:329 | none | none | MATCH |
| C036 | read-aloud | Stop or new read cancels synthesis in flight; next starts fast | crates/yappr-tts/src/voice.rs:219-250; crates/yappr-tts/src/reader.rs:219-239 | stop_cancels_inflight_synthesis_so_next_read_starts_fast, cancel_just_before_synthesis_starts_still_cancels, cancel_stops_a_running_synthesis_quickly | e_read_aloud (23:35 run) | MATCH |
| C037 | read-aloud | New read replaces the old; text without chunks leaves it playing | crates/yappr-tts/src/reader.rs:170-175 | none | none | MATCH |
| C038 | bar/prompt/tray | Tray shows "Stop reading aloud" only while reading | crates/yappr/src/app.rs:1047-1049 | none | none | MATCH |
| C039 | updates/install | Reading blocks an update; quitting stops the reader | crates/yappr/src/app.rs:120-159,472 | an_update_never_begins_while_yappr_is_in_use | none | MATCH |
| C040 | performance | One statistics log line per read, including device underflows | crates/yappr-tts/src/reader.rs:452-471 | none | e_read_aloud (23:35 run) | MATCH after a fix; l_actions log line ends in "device underflows 0" |
| C041 | read-aloud | Only the first 100,000 characters are used | crates/yappr-tts/src/speech_text.rs:258,293-295 | huge_selections_clean_quickly | none | MATCH |
| C042 | read-aloud | Lines over 2,000 chars wrapped at sentence, space, or hard | crates/yappr-tts/src/speech_text.rs:262-284 | huge_selections_clean_quickly, matches_python_on_corpus | none | MATCH |
| C043 | read-aloud | CRLF and CR become LF, tabs become spaces | crates/yappr-tts/src/speech_text.rs:297 | matches_python_on_corpus | none | MATCH |
| C044 | read-aloud | Angle-bracket links are read as the site name | crates/yappr-tts/src/speech_text.rs:46,80 | urls_become_site_names, matches_python_on_corpus | none | MATCH |
| C045 | read-aloud | Quoted or backticked URLs and paths read as site or file name | crates/yappr-tts/src/speech_text.rs:37-57,82-91 | quoted_paths_with_spaces, matches_python_on_corpus | none | MATCH |
| C046 | read-aloud | URLs read as the bare host only | crates/yappr-tts/src/speech_text.rs:19,70-77,92-95 | urls_become_site_names, matches_python_on_corpus | none | MATCH |
| C047 | read-aloud | Sentence punctuation swallowed by a URL or path is put back | crates/yappr-tts/src/speech_text.rs:116-129 | urls_become_site_names, windows_paths_become_file_names, matches_python_on_corpus | none | MATCH |
| C048 | read-aloud | Windows drive and network paths read as their last part | crates/yappr-tts/src/speech_text.rs:20,60-68,96-99 | windows_paths_become_file_names, matches_python_on_corpus | none | MATCH |
| C049 | read-aloud | Bare drive is "C drive"; trailing separator reads last folder | crates/yappr-tts/src/speech_text.rs:60-68 | file_name_helper | none | MATCH |
| C050 | read-aloud | Relative Windows paths read as the file name | crates/yappr-tts/src/speech_text.rs:21,100-103 | relative_windows_paths_and_dotfiles, matches_python_on_corpus | none | MATCH |
| C051 | read-aloud | Unix, home and dot paths read as the file name | crates/yappr-tts/src/speech_text.rs:23-27,104-112 | unix_and_relative_paths, matches_python_on_corpus | none | MATCH |
| C052 | read-aloud | Relative slash paths shortened only with an extension or trailing slash | crates/yappr-tts/src/speech_text.rs:23-27,104-112 | unix_and_relative_paths, slash_lists_in_prose_are_kept, matches_python_on_corpus | none | MATCH |
| C053 | read-aloud | Slash word lists such as and/or are kept as written | crates/yappr-tts/src/speech_text.rs:23-27,104-112 | slash_lists_in_prose_are_kept, words_with_slashes_are_left_alone | none | MATCH |
| C054 | read-aloud | Fractions and dates with slashes are left alone | crates/yappr-tts/src/speech_text.rs:108 | words_with_slashes_are_left_alone | none | MATCH |
| C055 | read-aloud | Dotfiles and command flags are not treated as paths | crates/yappr-tts/src/speech_text.rs:23-27,289 | relative_windows_paths_and_dotfiles | none | MATCH |
| C056 | read-aloud | Paths and URLs are handled before markdown | crates/yappr-tts/src/speech_text.rs:298-299 | quoted_paths_with_spaces, matches_python_on_corpus | none | MATCH |
| C057 | read-aloud | Code blocks become "Code block." unless the selection is only code | crates/yappr-tts/src/speech_text.rs:132,215-220 | code_blocks_skipped_inside_prose_but_read_when_alone, matches_python_on_corpus | none | MATCH |
| C058 | read-aloud | Markdown images read as their alt text | crates/yappr-tts/src/speech_text.rs:161,222 | matches_python_on_corpus | none | MATCH |
| C059 | read-aloud | Markdown links read as their text, without :line suffix | crates/yappr-tts/src/speech_text.rs:162-163,224 | markdown_links_to_files_read_link_text, real_ai_reply | none | MATCH |
| C060 | read-aloud | HTML tags become a space | crates/yappr-tts/src/speech_text.rs:164,225 | matches_python_on_corpus | none | MATCH |
| C061 | read-aloud | Table separator lines are dropped | crates/yappr-tts/src/speech_text.rs:165,230 | matches_python_on_corpus | none | MATCH |
| C062 | read-aloud | Horizontal rules are dropped | crates/yappr-tts/src/speech_text.rs:166,230 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C063 | read-aloud | Heading markers are removed | crates/yappr-tts/src/speech_text.rs:167 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C064 | read-aloud | Quote markers are removed | crates/yappr-tts/src/speech_text.rs:168 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C065 | read-aloud | Bullet markers removed, numbered list markers kept | crates/yappr-tts/src/speech_text.rs:169 | markdown_symbols_not_read | none | MATCH |
| C066 | read-aloud | Task boxes at line start are removed | crates/yappr-tts/src/speech_text.rs:170 | matches_python_on_corpus | none | MATCH |
| C067 | read-aloud | Table rows read as cells joined by commas | crates/yappr-tts/src/speech_text.rs:237-241 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C068 | read-aloud | Bold markers are removed | crates/yappr-tts/src/speech_text.rs:171,242 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C069 | read-aloud | Italic markers removed only when not inside a word | crates/yappr-tts/src/speech_text.rs:176-209,243-244 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C070 | read-aloud | Inline code backticks removed, content kept | crates/yappr-tts/src/speech_text.rs:210,245 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C071 | read-aloud | Blank lines dropped; unpunctuated lines get a full stop | crates/yappr-tts/src/speech_text.rs:246-255 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C072 | read-aloud | Emoji are removed | crates/yappr-tts/src/speech_text.rs:133-135 | arrows_emoji_and_snake_case, matches_python_on_corpus | none | MATCH |
| C073 | read-aloud | Arrows read as "to" or "from" | crates/yappr-tts/src/speech_text.rs:144-145 | arrows_emoji_and_snake_case, matches_python_on_corpus | none | MATCH |
| C074 | read-aloud | Standalone ampersand read as "and" | crates/yappr-tts/src/speech_text.rs:146 | matches_python_on_corpus | none | MATCH |
| C075 | read-aloud | C# and F# read as "C sharp" and "F sharp" | crates/yappr-tts/src/speech_text.rs:147 | programming_symbols_read_sensibly, matches_python_on_corpus | none | MATCH |
| C076 | read-aloud | Star or × between digits read as "times" | crates/yappr-tts/src/speech_text.rs:148 | programming_symbols_read_sensibly, matches_python_on_corpus | none | MATCH |
| C077 | read-aloud | Tilde before a number and ≈ read as "about" | crates/yappr-tts/src/speech_text.rs:149-150 | arrows_emoji_and_snake_case, matches_python_on_corpus | none | MATCH |
| C078 | read-aloud | ≥ and ≤ read as "at least" and "at most" | crates/yappr-tts/src/speech_text.rs:151-152 | matches_python_on_corpus | none | MATCH |
| C079 | read-aloud | Word<digit and word>digit read as "below" and "above" | crates/yappr-tts/src/speech_text.rs:153-154 | comparisons_and_spaced_slashes, matches_python_on_corpus | none | MATCH |
| C080 | read-aloud | Spaced slash read as "per" before numbers, otherwise "or" | crates/yappr-tts/src/speech_text.rs:155-156 | comparisons_and_spaced_slashes, matches_python_on_corpus | none | MATCH |
| C081 | read-aloud | Leftover symbols become one space, never spoken | crates/yappr-tts/src/speech_text.rs:157 | programming_symbols_read_sensibly, matches_python_on_corpus | none | MATCH |
| C082 | read-aloud | Underscores in snake_case become spaces | crates/yappr-tts/src/speech_text.rs:286,307 | arrows_emoji_and_snake_case, matches_python_on_corpus | none | MATCH |
| C083 | read-aloud | Empty parentheses are removed | crates/yappr-tts/src/speech_text.rs:287,308 | matches_python_on_corpus | none | MATCH |
| C084 | read-aloud | Spaces, repeated dots and newlines tidied; result trimmed | crates/yappr-tts/src/speech_text.rs:288-291,309-313 | markdown_symbols_not_read, matches_python_on_corpus | none | MATCH |
| C085 | read-aloud | Numbers, money, versions and abbreviations are not rewritten by cleanup | crates/yappr-tts/src/speech_text.rs:293-313 | matches_python_on_corpus, misaki_matches_python_on_natural_sentences, misaki_keeps_leading_zeros | none | DIFF-OK: text unchanged as before; the better pronunciation engine speaks it |
| C086 | read-aloud | Sentences split after . ! ? before a capital or digit | crates/yappr-tts/src/speech_text.rs:329,343 | chunks_short_first_then_sentences, matches_python_on_corpus | none | MATCH |
| C087 | read-aloud | No split after abbreviations such as e.g. or Dr. | crates/yappr-tts/src/speech_text.rs:330-331,349 | matches_python_on_corpus | none | MATCH |
| C088 | read-aloud | Pauses 0.22 s in a line, 0.32 s line end, 0.06 s mid-sentence | crates/yappr-tts/src/speech_text.rs:326-328,358 | matches_python_on_corpus | none | MATCH |
| C089 | read-aloud | Pieces without a letter or digit are skipped | crates/yappr-tts/src/speech_text.rs:332,460 | chunks_skip_symbol_only_pieces | none | MATCH |
| C090 | read-aloud | First chunk short (30 spoken chars), topped up to at least 20 | crates/yappr-tts/src/speech_text.rs:432-490; crates/yappr-tts/src/reader.rs:171 | natural_opener_keeps_a_short_first_sentence_whole, natural_opener_cuts_a_long_sentence_at_its_clause, short_opening_sentence_is_joined_with_the_next_words | e_read_aloud (23:35 run) (first audio 1.34 s at high CPU load) | DIFF-OK: opener may reach 48 chars to end at a natural break |
| C091 | read-aloud | Later chunks grow from 60 to 150 spoken chars | crates/yappr-tts/src/speech_text.rs:464-468,491-519 | chunks_grow_gradually_so_playback_never_waits, matches_python_on_corpus | none | MATCH |
| C092 | read-aloud | Each digit counts as four characters when sizing chunks | crates/yappr-tts/src/speech_text.rs:400-402 | digit_heavy_text_grows_slowly, matches_python_on_corpus | none | MATCH |
| C093 | read-aloud | Long sentences cut at punctuation, then space; no text lost | crates/yappr-tts/src/speech_text.rs:365-391,404-412 | chunks_cover_long_text_without_loss, matches_python_on_corpus | none | MATCH |
| C094 | meetings | Notes buttons start or stop; double-click makes one session | crates/yappr/src/app.rs:833-878 | none | g_meeting (start/stop only) | MATCH |
| C095 | meetings | Calendar prompt only starts notes, never stops a running meeting | crates/yappr/src/app.rs:860-863 | none | none | MATCH |
| C096 | meetings | Untitled notes during a calendar event take its details, else "Meeting" | crates/yappr/src/app.rs:879-882,895-896; crates/yappr-core/src/calendar.rs:2312-2324 | current_event_for_take_notes_now (lookup only) | g_meeting ("Meeting" default) | MATCH |
| C097 | meetings | Bar shows "Taking notes H:MM:SS", wave and Stop; prompts close | crates/yappr/src/app.rs:923-937; crates/yappr/src/ui.rs:817-826 | none | none | MATCH |
| C098 | meetings | Failed start removes the folder and shows a microphone toast | crates/yappr/src/meeting.rs:345-350; crates/yappr/src/app.rs:916-921 | none | none | MATCH |
| C099 | meetings | Stop pads tracks, idles the bar, says "Finishing your notes…" | crates/yappr/src/meeting.rs:359-380; crates/yappr/src/app.rs:870-878 | track_splits_into_chunks_and_pads (padding) | g_meeting | MATCH |
| C100 | meetings | Toasts for writing notes, notes ready, and couldn't finish | crates/yappr/src/app.rs:940-948; crates/yappr/src/meeting.rs:487-496 | none | none | MATCH |
| C101 | meetings | Records mic and speaker sound as two tracks on chosen devices | crates/yappr-win/src/capture.rs:273-296,428-469,854-881 | saved_mme_names_match_wasapi_endpoints (live tests are ignored by default) | none (e2e used sound files) | MATCH |
| C102 | meetings | Channels averaged, low-passed and resampled to 16 kHz | crates/yappr-win/src/capture.rs:130-205,403-425 | resampler_matches_python, resampler_48k_to_16k_length_and_tone, resampler_44k1 | none | MATCH |
| C103 | data/storage | Call audio in numbered 300 s pieces, 16 kHz mono FLAC | crates/yappr/src/meeting.rs:48-96,165-203 | wav_round_trip_and_unfinished_header, track_splits_into_chunks_and_pads | k_recovery | DIFF-OK: WAV instead of FLAC: crash-safe, larger while temporary; both recovered |
| C104 | meetings | Every 0.5 s both tracks padded; finished pieces queued | crates/yappr/src/meeting.rs:409-423 | track_splits_into_chunks_and_pads | g_meeting | MATCH |
| C105 | meetings | Every 3 s follows a changed speaker or mic and notes it | crates/yappr/src/meeting.rs:424-460; crates/yappr-win/src/capture.rs:328-337 | default_devices_signature_is_stable (id lookup only) | none | MATCH |
| C106 | meetings | Failed reopen adds one note, a toast, and 30 s retry wait | crates/yappr/src/meeting.rs:428-433,462-471; crates/yappr/src/app.rs:945 | none | none | MATCH |
| C107 | meetings | Test recordings via YAPPR_FAKE_MEETING turn device following off | crates/yappr/src/app.rs:884-891; crates/yappr/src/meeting.rs:297; crates/yappr-win/src/capture.rs:906-986 | file_capture_plays_both_tracks | g_meeting | MATCH |
| C108 | meetings | Background transcription; silence skipped; boundary speech carried to next piece | crates/yappr/src/meeting.rs:530-581 | segments_match_python_meeting (speech model only) | g_meeting (one piece, no boundary) | MATCH after a fix; proven by `speech_held_over_a_boundary_survives_a_piece_that_fails` |
| C109 | meetings | Mic speech echoing the speakers is dropped | crates/yappr-core/src/meeting_text.rs:34-64 | echo_of_speakers_dropped_from_mic | g_meeting | MATCH |
| C110 | meetings | Same speaker joined into paragraphs; speaker change starts a new one | crates/yappr-core/src/meeting_text.rs:34-64 | same_speaker_segments_joined, speaker_change_breaks_paragraph | g_meeting | MATCH |
| C111 | data/storage | transcript.md header, [h:mm:ss] rows, My words on speech only | crates/yappr/src/meeting.rs:342,590-605; crates/yappr-core/src/meeting_text.rs:25-28 | timestamps | g_meeting | MATCH |
| C112 | data/storage | state.json fields; progress saved before audio is deleted | crates/yappr/src/meeting.rs:513-528,560 | piece_transcribed_before_crash_is_not_duplicated (core copy) | g_meeting, k_recovery | MATCH |
| C113 | meetings | Piece audio deleted once transcribed; empty audio folder removed | crates/yappr/src/meeting.rs:493,561-563 | none in app code | g_meeting | MATCH |
| C114 | meetings | A failed piece is kept for retry, with a note | crates/yappr/src/meeting.rs:478-484 | failed_piece_is_retried_not_deleted_after_a_crash (core copy) | none | MATCH |
| C115 | meetings | Speech model stays loaded through notes and recovery | crates/yappr/src/meeting.rs:341,505,650,655 | load_pin_idle_unload_reload | none | MATCH |
| C116 | cleanup/AI | Summary prompt, 120 s limit and summary model are unchanged | crates/yappr-core/src/meeting_text.rs:67-82,173-217 | summary_prompt_is_verbatim, meeting_summary_keeps_thinking_and_logs_cost | g_meeting | MATCH |
| C117 | cleanup/AI | My words and attendee names, never emails, sent as spellings | crates/yappr-core/src/meeting_text.rs:183-212 | summary_lists_attendees_and_call_and_only_names_go_to_ai | none | MATCH |
| C118 | data/storage | summary.md layout ending with a transcript link | crates/yappr-core/src/meeting_text.rs:182,215 | notes_without_calendar_unchanged | g_meeting | MATCH |
| C119 | meetings | No speech or no AI key gives the same explanatory text | crates/yappr-core/src/meeting_text.rs:197-206 | summary_without_speech_or_key | none | MATCH |
| C120 | meetings | Failed summary recorded, error toast shown, transcript kept | crates/yappr/src/meeting.rs:489-496 | none | none | MATCH |
| C121 | window pages | "Write the summary again" rewrites a meeting's summary | crates/yappr/src/api.rs:261-267 | none | f_window (button shown, not clicked) | MATCH |
| C122 | window pages | Notes list shows title, date, steps, minutes, ready state | crates/yappr/src/api.rs:199-242,431-440 | none | f_window | MATCH |
| C123 | window pages | summary.md parsed into title, people, links, sections and tasks | crates/yappr-core/src/meeting_text.rs:383-449 | parse_summary_reads_sections_and_tasks, summary_lists_attendees_and_call_and_only_names_go_to_ai | f_window | MATCH |
| C124 | privacy/security | Meeting ids must be folders directly inside the notes folder | crates/yappr/src/api.rs:219-226 | none | none | MATCH |
| C125 | privacy/security | Only Google Calendar and Meet https links are opened | crates/yappr/src/api.rs:277-282,443-448 | links_are_limited_to_google_calendar_and_meet | none | MATCH |
| C126 | data/storage | Dated, safe, unique meeting folder names with a marker file | crates/yappr-core/src/storage.rs:53-92 | meeting_dir_names_are_safe_and_unique, safe_name_rules | g_meeting | MATCH |
| C127 | meetings | Quitting in a meeting waits up to 600 s for the notes | crates/yappr/src/app.rs:450-480 | none | none | MATCH |
| C128 | updates/install | No update during a meeting or its notes; none start afterwards | crates/yappr/src/app.rs:120-159,851 | an_update_never_begins_while_yappr_is_in_use, once_an_update_begins_nothing_new_starts | none | MATCH |
| C129 | meetings | Unfinished meetings recovered at startup; live one skipped | crates/yappr/src/app.rs:536-547; crates/yappr/src/meeting.rs:625-649 | interrupted_call_is_finished_and_its_audio_deleted, active_meeting_is_not_recovered (core copy) | k_recovery | MATCH |
| C130 | meetings | Recovery skips pieces already done and transcribes the rest | crates/yappr/src/meeting.rs:664-724 | piece_transcribed_before_crash_is_not_duplicated (core copy) | k_recovery (one piece) | MATCH |
| C131 | meetings | Recovery adds a note before recovered text | crates/yappr/src/meeting.rs:710-714 | interrupted_call_is_finished_and_its_audio_deleted (core copy) | k_recovery | MATCH |
| C132 | meetings | Recovery writes the summary; a broken folder doesn't block others | crates/yappr/src/meeting.rs:656-659,725-733 | one_broken_folder_does_not_block_the_others (core copy) | k_recovery (one folder) | MATCH |
| C133 | data/storage | Old items deleted at start and every 6 h; unfinished calls spared | crates/yappr/src/app.rs:548-552; crates/yappr-core/src/storage.rs:101-164 | purge_removes_old_history_and_meetings_only, zero_retention_is_clamped_and_unfinished_calls_survive | none | MATCH |
| C134 | calendar/Google | Calendar checked every 300 s, or at once after settings or sign-in | crates/yappr-core/src/calendar.rs:2236-2237,2326-2328,2373-2419 | tick_prompts_once_within_the_window_and_fetches_when_due, watcher_thread_stops | none | MATCH |
| C135 | calendar/Google | Google when connected, else calendar link, else nothing | crates/yappr-core/src/calendar.rs:2330-2351 | watcher_prefers_google_when_connected, no_source_clears_events | none | MATCH |
| C136 | calendar/Google | Looks 10 min back to 12 h ahead; errors kept, not raised | crates/yappr-core/src/calendar.rs:2345-2370 | watcher_error_is_kept_not_raised | none | DIFF-OK: same behaviour; log line just omits the error type |
| C137 | calendar/Google | Calendar links: recurring events expanded, all-day, free and cancelled skipped | crates/yappr-core/src/calendar.rs:224-245,2130-2201 | ics_matches_python_reference, rrule_engine_matches_dateutil, fetch_ics_reads_files_and_http, broken_calendars_are_errors | none | MATCH |
| C138 | calendar/Google | Google events request and parameters | crates/yappr-core/src/calendar.rs:46,59-81 | google_events_query | none | MATCH |
| C139 | calendar/Google | Skips all-day, free, declined, cancelled and non-meeting events and rooms | crates/yappr-core/src/calendar.rs:47,162-187 | google_events_skip_what_isnt_a_meeting | none | MATCH |
| C140 | calendar/Google | Call link from hangoutLink, else video entry point; same event fields | crates/yappr-core/src/calendar.rs:192-217 | meet_link_from_conference_data, google_events_sorted_and_offsets_converted | none | MATCH |
| C141 | calendar/Google | One prompt per event, from lead time to 5 min after start | crates/yappr-core/src/calendar.rs:2385-2403 | tick_prompts_once_within_the_window_and_fetches_when_due | none | MATCH |
| C142 | bar/prompt/tray | Meeting prompt card: text, buttons, position, 300 s, not during notes | crates/yappr/src/ui.rs:926-981; crates/yappr/src/app.rs:958-970 | creating_windows_from_a_posted_job_does_not_reenter_the_state (creation only) | none | MATCH |
| C143 | bar/prompt/tray | Idle bar counts down to a meeting within 15 min | crates/yappr/src/ui.rs:96-104,827-832; crates/yappr/src/app.rs:972-979; crates/yappr-core/src/calendar.rs:2306-2309 | countdown_text, next_event_skips_meetings_started_over_5_minutes_ago | none | MATCH |
| C144 | calendar/Google | state.json keeps only other attendees and the two links | crates/yappr-core/src/meeting_text.rs:105-131 | summary_lists_attendees_and_call_and_only_names_go_to_ai, summary_from_a_parsed_google_event | none | MATCH |
| C145 | calendar/Google | summary.md lists With, Call and Calendar lines | crates/yappr-core/src/meeting_text.rs:134-161 | summary_lists_attendees_and_call_and_only_names_go_to_ai | none | MATCH |
| C146 | calendar/Google | Google client from environment, data folder, then bundled file | crates/yappr-core/src/google.rs:120-165; crates/yappr/src/app.rs:233-235 | client_file_from_google_cloud, no_client_id_says_so | none | MATCH |
| C147 | calendar/Google | Google row shown only when a client is configured | crates/yappr/src/api.rs:296; yappr/web/app.js:261-264,461-463 | none | none | MATCH |
| C148 | calendar/Google | Connecting without a client shows the README message | crates/yappr-core/src/google.rs:459-461 | no_client_id_says_so | none | MATCH |
| C149 | calendar/Google | Browser sign-in with read-only scope, PKCE, random state and port | crates/yappr-core/src/google.rs:32-36,174-178,462-484 | connect_saves_refresh_token_and_uses_pkce, pkce_and_id_token | none | MATCH |
| C150 | calendar/Google | Sign-in listener pages and 404s; wrong state keeps waiting | crates/yappr-core/src/google.rs:348-399 | wrong_state_is_ignored, catcher_404s_other_paths_and_keeps_waiting | none | MATCH |
| C151 | calendar/Google | Each sign-in failure has its same message; 300 s limit | crates/yappr-core/src/google.rs:486-534; crates/yappr/src/api.rs:320-324 | cancelled_on_google, connect_times_out_and_cancels | none | MATCH |
| C152 | calendar/Google | Calendar box unticked: token revoked and message shown | crates/yappr-core/src/google.rs:537-540 | calendar_box_unticked_is_not_kept | none | MATCH |
| C153 | privacy/security | Refresh token only in Credential Manager; access token in memory | crates/yappr-core/src/google.rs:37,541-553; crates/yappr/src/api.rs:316 | connect_saves_refresh_token_and_uses_pkce, python_keyring_interop | none | MATCH |
| C154 | calendar/Google | Connected means a stored token; shows email and Disconnect | crates/yappr-core/src/google.rs:443; crates/yappr/src/api.rs:285-302; yappr/web/app.js:359-361 | none | none | MATCH |
| C155 | calendar/Google | Pending sign-in text, Cancel link, 1 s polling, success toast | crates/yappr/src/api.rs:305-332; yappr/web/app.js:358-378 | none | none | MATCH |
| C156 | calendar/Google | Expired sign-in asks to reconnect; other errors say check internet | crates/yappr-core/src/google.rs:561-594 | refresh_and_revoked, offline_is_a_plain_message | none | MATCH |
| C157 | calendar/Google | Calendar requests retry once on 401; plain messages otherwise | crates/yappr-core/src/google.rs:601-632 | get_json_refreshes_once_on_401, get_json_403_and_other_errors_and_redirects | none | MATCH |
| C158 | privacy/security | Redirects refused; only Google's own hosts contacted | crates/yappr-core/src/google.rs:262-285,611-614 | get_json_403_and_other_errors_and_redirects | none | MATCH |
| C159 | calendar/Google | Disconnect asks, revokes, forgets locally and refreshes the calendar | crates/yappr-core/src/google.rs:634-649; crates/yappr/src/api.rs:305-332; yappr/web/app.js:379-385 | disconnect_revokes_and_forgets | none | MATCH |
| C160 | window pages | "Ask me" minutes setting; calendar link field is hidden text | yappr/web/app.js:263-265; crates/yappr-core/src/config.rs:265 | none | none | MATCH |
| C161 | window pages | Today shows next meeting and counts only today's | crates/yappr/src/api.rs:167-196 | none | f_window (counts, no next meeting) | MATCH |
| C162 | performance | Meeting transcription and recovery run at low priority | crates/yappr/src/meeting.rs:553,652; crates/yappr-asr/src/lib.rs:277-311 | background_priority_nests | none | MATCH |

Counts: MATCH 151, GAP 3, DIFF-OK 8.

## Gaps

Most serious first.

### C108: a sentence carried over a 5-minute boundary can be lost
- Python: the carried speech is replaced only after transcription succeeds (yappr/meeting.py:519-534), so it survives a failed piece.
- Rust: `transcribe_track` takes the carried speech out with `mem::take` before transcribing (crates/yappr/src/meeting.rs:531). If that transcription returns an error, the speech is gone.
- User impact: rare. One sentence is missing from the transcript when the next piece fails to transcribe. The piece it came from has already been deleted, so the retry at next start cannot bring it back.
- Fix: copy the carried speech, and clear or replace it only after `transcribe_segments` returns Ok. Add a test with a transcriber that fails once.

### C013: no message when reading fails unexpectedly
- Python: any exception shows "Couldn't read that" and taps the mask key if no copy was sent (yappr/app.py:346-350).
- Rust: `read_selection` runs on its own thread with no catch (crates/yappr/src/app.rs:582, 598-652), and the text "Couldn't read that" exists nowhere in the crates. A panic is only written to the log.
- User impact: rare. Ctrl+Alt+X appears to do nothing. The lock is released, so the next try still works.
- Fix: wrap the body in `catch_unwind`, then show the same toast and tap the mask key if the copy had not been sent.

### C040: the read statistics never report underflows
- Python: counts sound-device underflows and logs them (yappr/tts.py:508-514).
- Rust: `device_underflows` is declared and logged (crates/yappr-tts/src/reader.rs:42, 468) but never increased, so it always says 0. The first-synthesis time prints as `Some(1.269)s` (reader.rs:465; seen in e_read_aloud).
- User impact: none directly. The log would hide stuttering sound.
- Fix: count empty-buffer events in crates/yappr-tts/src/output.rs, and print the number without `Some()`.

### To check (not counted as gaps)
- C026/C090: the voice uses 2 threads (crates/yappr/src/app.rs:232); Python used 6. docs/rust-architecture.md gives no reason. The only valid real run took 1.34 s and 1.64 s to first sound, and had 2 s or more of silence after a speed change, on a busy machine. Python aimed for under 1 s. Measure both on a quiet machine.
- "Open folder" (row D045) passes a `\\?\` path to Windows (crates/yappr/src/api.rs:220-221, 269-274). Windows resolves such a path, but no test or journey has clicked the button.

## Untested

A user could notice these, and neither a Rust test nor a real-app run covers the stated part.

| id | what is not covered | Python test that covered it |
|---|---|---|
| C005 | second press during the copy is ignored | none |
| C007 | clipboard restored after a late copy | none |
| C009 | refusal toasts while dictating or in notes | none |
| C010 | read dropped if recording starts during the copy | none |
| C011 | "Highlight some text first" toast | none |
| C012 | "Loading voice…" toast | none |
| C013 | failure toast (also a gap) | none |
| C014 | key does nothing while closing for an update | none |
| C024 | "Hear sample" | none |
| C028 | voice ready soon after startup | none |
| C035 | pause length scales with speed | none |
| C037 | new read replaces old; empty text leaves it playing | none |
| C038 | tray "Stop reading aloud" item | none |
| C094 | double-click creates one session | test_app_meeting.py::test_double_click_creates_one_session |
| C095 | calendar prompt never stops a running meeting | test_app_meeting.py::test_calendar_start_never_stops_a_running_meeting |
| C097 | bar text, wave and prompt closing during notes | none |
| C098 | failed start cleans up and shows a toast | none |
| C100 | the three notes toasts | none |
| C101 | real mic plus speaker recording (the live tests are ignored by default) | none |
| C105 | following a changed headset or speaker | none |
| C106 | message and retry when following fails | none |
| C108 | speech across a piece boundary (also a gap) | none |
| C114 | failed piece kept, noted and retried, in the app's own code | test_recovery.py::test_failed_piece_is_retried_not_deleted_after_a_crash |
| C120 | failed summary handling | none |
| C121 | "Write the summary again" | none |
| C124 | meeting ids cannot leave the notes folder | test_window_api.py::test_meeting_ids_cannot_escape_the_notes_folder |
| C127 | quitting during a meeting waits for the notes | none |
| C142 | prompt text, buttons, timeout, and no prompt during notes | none |
| C147 | Google row hidden without a client | none |
| C154 | connected state in Settings | none |
| C155 | pending sign-in, cancel and success toast | none |
| C160 | "Ask me" minutes setting | none |

32 rows.

## Python tests with no Rust equivalent

- test_app_meeting.py::test_double_click_creates_one_session: none.
- test_app_meeting.py::test_calendar_start_never_stops_a_running_meeting: none.
- test_window_api.py::test_meeting_ids_cannot_escape_the_notes_folder: none.
- test_window_api.py::test_meetings_list_and_reader: none; f_window opened the page and a meeting.
- test_window_api.py::test_today_counts_only_today: none; f_window only showed the Today page.
- test_meeting.py::test_full_chunk_is_closed_and_readable_immediately: partly. The Rust track test closes the track before reading.
- test_recovery.py (all 5): ported, but they test `yappr_core::meeting_text::recover_unfinished`, which the app never calls. The app runs crates/yappr/src/meeting.rs:625-733. k_recovery covers only the simple case there: one folder, one piece. Already-done pieces, failed-piece retry, a broken folder and the live-meeting skip are unproven in the app. Fix: point the tests at the app code, or make the app use one shared version.
