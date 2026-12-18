# fixes2: make every parity row true and shown

Read loop/briefs/common.md and loop/briefs/fixes1.md (its "Running on this PC" rules apply here, including YAPPR_TEST_VAULT in every script) first. Then loop/evidence/audit/round1.md and loop/evidence/review/round1-gemini.md.

Why: an audit of every passing inventory row found 17 rows where the app differs from Python and 73 where nobody has shown the behaviour. The owner accepts only an app with no missing feature. Finding and fixing real differences matters more than the count. The inventory row is the specification: fix the Rust, do not reword the row.

## Part A: fix these differences (Python at f8eef60 is the reference)
Reproduce each in a failing test first. If one does not reproduce, say so with proof instead of changing code.
- P013, P015: pieces are cut from 15 s and forced at 60 s, as Python's recorder is configured for dictation. A dictation of 15 s or less is transcribed once, whole.
- P084: always undo a late copy, also when a hidden window owns the clipboard. Never undo a copy the user made themselves.
- P095 (if fixes1 left anything), P114 (no internet or wrong address must give the "Couldn't reach the AI service..." text for the errors `ureq` really returns: DNS, refused, timeout, TLS), P224, P276.
- P372: the notice names the running build, the same text as Settings. P390, P391: Python's sentences word for word. "Cargo is unavailable" may stay, phrased in the same style.
- P389, P402: keep and log the reason for a skipped version; helper.log appends each step and never loses an earlier failure. P400: 5 minutes.
- P378: lines carry their real level (INFO, WARNING, ERROR) and a source name; YAPPR_DEBUG works as before. No dictated text in any log line.
- P421: every YAPPR_* variable the row covers also accepts the MURMUR_* name, through the existing helper. MURMUR_DATA_DIR gives the same separate instance as YAPPR_DATA_DIR.
- P396: name the updater state folder as Python did (sha1 of the lower-cased install folder, first 10 hex digits), so a new compiler cannot change it. Carry over an existing folder with the current name. The first start after the Python upgrade must show "Yappr updated to ..." once.
- Gemini F2 second part: when speakers cannot open, only "Couldn't play sound..." shows. F7: FLAC test with a length that is not a multiple of the frame. F8: enabling start-with-Windows works when the Run key is missing. F11: no lock held during Google's revoke request.
- If transcribing the last meeting piece fails, the meeting still finishes: state.json records the error and the notes keep what there is.
- Calendar: skipped unreadable events are only written with `eprintln!` (crates/core/src/calendar_watch.rs `skipped()`), which goes nowhere in the windowless app. Log one line per refresh with the number skipped to yappr.log, without titles, links or addresses. P213: show one prompt in the installed app from a feed that uses "W. Europe Standard Time" and contains one broken event.
- P095: the new warning says only "provider error". Python's log let a user tell a bad key from a timeout. Log the category and HTTP status (401, 429, 5xx, timeout, DNS, refused, TLS), still without dictated text, prompts, replies or keys.
- "Write the summary again" (crates/app/src/api.rs) must release its `finishing` count even if the work panics; otherwise quitting waits 10 minutes. Check the other `finishing` and `pending` counters for the same gap.
- Read loop/evidence/fixes1/README.md: its table names rows its evidence supports. Check each claim against the artifact and regrade those rows too.
- P208: the "Finishing meeting notes..." message stays for the whole wait.
- `paste::tests::roundtrip` must not be able to write to the real profile. Check the other tests for the same thing.

## Part B: show the 73 pending rows
The audit gives the smallest proof for each and groups them. Build few, long sessions instead of many app starts: dictation, bar and microphone; read-aloud; fixture meeting; calendar from a test .ics; window with an empty profile; window with seeded notes and history; updates with message bodies recorded; one network and disk capture over dictation, reading, meeting, calendar and update check. Rows the audit lists as small unit tests get a focused test that fails when the behaviour is broken.
Also try the older pending rows P072, P083, P140, P278, P289, P354, P364, P374 (see app5/open.txt), if they can be shown without changing the owner's Windows settings. Do not change the system theme or the default audio device.
- Record notification title and body through the app's own notification path in test mode. Do not log bodies in normal use.
- Rows that need a real person, device or account (P009 and P263 with a second input, live Google, clean Windows, real headset) stay pending or blocked with the exact step a person must do.

## Finish
Full workspace tests, the bridge tests, clippy, package, install, import check. Update parity-inventory.md: `pass: <artifact or test that shows it>` only for what the evidence shows, naming the exact line or file. Evidence and a short README in loop/evidence/fixes2/. Commit as you go so a stopped run loses nothing.
Report: branch, commit, counts, each difference fixed, anything that did not reproduce, every row still not passing with the reason.
