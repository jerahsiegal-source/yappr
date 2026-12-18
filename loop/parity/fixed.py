"""Mark the gaps the code review found as fixed, each with the test or journey that proves it. Refuses a test name that doesn't exist."""
import re, subprocess, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FIXED = {
 "A012": "a_mask_is_sent_at_once_while_a_handler_is_busy", "A034": "stopping_while_a_phrase_is_handed_over_does_not_hang",
 "A044": "a_crash_in_one_job_does_not_end_the_worker", "A126": "an_update_never_begins_while_yappr_is_in_use",
 "A133": "a_murmur_file_that_cannot_be_copied_is_tried_again_next_time", "B025": "factory_picks_provider",
 "B039": "connection_errors_are_plain", "B114": "a_murmur_file_that_cannot_be_copied_is_tried_again_next_time",
 "B117": "a_murmur_file_that_cannot_be_copied_is_tried_again_next_time", "D045": "meeting_ids_cannot_escape_the_notes_folder",
 "D064": "settings_that_cannot_be_written_are_not_used", "D127": "the_plan_names_the_exe_the_check_saw_not_the_one_there_hours_later",
}
FIXED |= {
 "C108": "speech_held_over_a_boundary_survives_a_piece_that_fails", "D128": "helper_puts_moved_files_back_when_a_later_one_cannot_be_moved",
 "D133": "helper_keeps_every_file_when_the_first_one_cannot_be_moved", "D136": "helper_keeps_every_file_when_the_first_one_cannot_be_moved",
}
# fixed, with the proof in the running app, or an honest note that there is none yet
NOTES = {
 "A077": "DIFF-OK after a fix: uses the default microphone, like Python's fallback, and now says so; `another_microphone_than_the_chosen_one_is_noticed` (the toast itself not seen in the app)",
 "C013": "fixed by reading only: no test makes the read fail unexpectedly",
 "C040": "MATCH after a fix; l_actions log line ends in \"device underflows 0\"",
 "D094": "MATCH after a fix; l_actions: F5 doesn't reload the page",
 "D107": "fixed in release.yml by reading only: runs on GitHub when main changes",
 "D109": "fixed in release.yml by reading only: runs on GitHub when main changes",
 "D137": "fixed by reading only: no test runs without a tray",
}
src = "\n".join(p.read_text(encoding="utf-8") for p in (ROOT / "crates").rglob("*.rs"))
missing = [t for t in FIXED.values() if f"fn {t}(" not in src]
if missing:
    sys.exit(f"no such test: {missing}")
for f in HERE.glob("[A-D]-mapped.md"):
    out = []
    for l in f.read_text(encoding="utf-8").splitlines():
        m = re.match(r"\| ([A-D]\d{3}) \|", l)
        if m and m[1] in FIXED and l.endswith("| GAP |"):
            l = l[: -len("| GAP |")] + f"| MATCH after a fix; proven by `{FIXED[m[1]]}` |"
        if m and m[1] in NOTES and l.endswith("| GAP |"):
            l = l[: -len("| GAP |")] + f"| {NOTES[m[1]]} |"
        out.append(l)
    f.write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
