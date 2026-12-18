"""Which check in the running app (tools/e2e_rust/run.py) proves which parity row. Refuses a check that doesn't exist."""
import re, sys
from pathlib import Path
from rows import rows, empty
sys.stdout.reconfigure(encoding="utf-8")
RUN = (Path(__file__).resolve().parents[2] / "tools/e2e_rust/run.py").read_text(encoding="utf-8")
L, M, N, O, P = "l_actions", "m_app", "n_context", "o_states", "p_update"
APP = {
 "A033": (O, "a microphone that won't open says so"), "A037": (O, "the bar's Stop ends a hands-free dictation"),
 "A042": (M, "it says how to paste it"), "A069": (M, "reading is refused during notes"), "A070": (M, "nothing highlighted says so"),
 "A099": (O, "the bar's Stop ends a hands-free dictation"), "A100": (O, "the bar's own menu"), "A104": (O, "the bar's Stop ends a hands-free dictation"),
 "A107": (N, "Undo takes the word back"), "A110": (M, "tray hides and shows the bar, and it is saved"), "A111": (N, "Undo takes the word back"),
 "A114": (M, "tray menu items"), "A115": (N, "the tray's Settings and Meeting notes move an open window; Open Yappr doesn't"),
 "A117": (N, "the tray's Settings and Meeting notes move an open window; Open Yappr doesn't"), "A120": (O, "notes that can't start say so"),
 "A122": (O, "a summary that fails says so"), "A125": (M, "quitting finishes the notes first"),
 "B010": (M, "silence says Didn't catch that and leaves no history"), "B035": (O, "switching AI takes that service's model and prices when they were the defaults"),
 "B038": (L, "Test connection"), "B068": (N, "Undo takes the word back"), "B074": (M, "the screen isn't read by default"),
 "B084": (O, "spelling switches are saved"), "B104": (M, "silence says Didn't catch that and leaves no history"),
 "B107": (M, "startup deletes dictations past their keep time"), "B111": (M, "usage history is kept"),
 "B133": (O, "a key is saved, never shown to the page, the log or a file"),
 "C009": (O, "reading is refused while dictating"), "C011": (M, "nothing highlighted says so"), "C012": (O, "reading before the voice is loaded says so, then reads"),
 "C024": (L, "Hear sample plays, and keeps the voice and speed"), "C038": (O, "the tray offers Stop reading aloud only while reading"),
 "C098": (O, "notes that can't start say so"), "C120": (O, "and keeps the transcript"), "C127": (M, "quitting finishes the notes first"),
 "C160": (N, "the prompt comes at the chosen time"), "C095": (N, "Take notes starts notes named after the event"),
 "D002": (L, "closing the window ends its processes, Yappr stays"), "D003": (N, "still one window"),
 "D004": (N, "the tray's Settings and Meeting notes move an open window; Open Yappr doesn't"), "D034": (L, "set-up list shown"),
 "D035": (L, "set-up list hidden for good"), "D037": (L, "meetings list and reader"), "D038": (L, "today lists the meeting"),
 "D042": (O, "notes being taken show as being written"), "D043": (L, "full transcript opens"), "D044": (L, "write the summary again"),
 "D045": (L, "Open folder opens the meeting's folder"), "D050": (L, "dictation reader, and Copy text copies"),
 "D059": (L, "lowering retention asks first; Cancel restores"), "D066": (L, "switching AI keeps a model the user chose"),
 "D067": (O, "a key is saved, never shown to the page, the log or a file"), "D069": (L, "Test connection"), "D070": (L, "Test connection"),
 "D084": (L, "Hear sample plays, and keeps the voice and speed"), "D087": (L, "Show the bar acts at once"), "D089": (L, "Check now answers"),
 "D093": (L, "Show the welcome again"), "D121": (L, "Check now answers"), "D138": (M, "tray menu items"),
 "D125": (P, "installs itself once idle"), "A127": (P, "installs itself once idle"), "A128": (P, "installs itself once idle"),
 "D144": (P, "channel off: Check now says updates are off"),
}
R = "r_edges"
APP |= {
 "A015": (R, "holding Alt+Shift+Z pastes once for each repeat"), "A050": (R, "nothing is pasted while Alt or Shift is still held"),
 "A051": (R, "also when the clipboard was busy"), "A062": (R, "and the clipboard comes back after all of them"),
 "A064": (R, "reading in a terminal never interrupts the program"), "A065": (R, "a copy that arrives late is undone"),
 "A072": (R, "a voice that can't load says so, and Yappr keeps running"), "A106": (R, "the bar's timer and wave move while notes are taken"),
 "B050": (R, "the window's browser runs with its background traffic off"), "B134": (N, "nothing read from the screen is saved"),
 "B073": (N, "what's in the box stays out of the log"), "C005": (R, "a second press while copying is ignored"), "C007": (R, "a copy that arrives late is undone"),
 "C010": (R, "dictation started during the copy wins: nothing is read"), "C028": (R, "the voice loads by itself about 3 s after the start"),
 "C097": (R, "the bar's timer and wave move while notes are taken"), "C100": (R, "Stop notes says it's writing them, then that they're ready"),
 "C124": (R, "a meeting id can't reach outside the notes folder"), "D047": (R, "a meeting id can't reach outside the notes folder"),
 "C147": (R, "without a Google sign-in set up, only the calendar link is offered"), "C154": (R, "signing in: waiting with Cancel"),
 "C155": (R, "signing in: waiting with Cancel"), "D079": (R, "disconnected again, with the reason"), "D080": (R, "with a Google client ID: Connect"),
 "D009": (R, "a window that can't open says so"), "D016": (R, "an error in the page goes to the log, cut at 500 characters"),
 "D017": (R, "a page that fails says so, and Try again works"), "D021": (R, "the rail's four pages mark themselves and take the focus"),
 "D023": (R, "the colours follow Windows' light or dark setting"), "D024": (R, "a narrow window stacks the page in one column"),
 "D027": (R, "Today shows notes being taken, with Stop"), "D033": (R, "an empty day says how to start"),
 "D051": (R, "Today and Notes have nothing to delete, edit or export"), "D072": (R, "More AI options: address, models, prices and cost"),
 "D075": (R, "Browse: the folder you pick is saved"), "D090": (R, "Move it back puts the bar at the bottom centre"),
 "D094": (R, "Tab moves through the page with a visible focus ring"), "D098": (R, "the welcome tests a key before keeping it"),
 "D100": (O, "the welcome opens (start"), "C014": (P, "reading asked for while it closes for the update does nothing"),
}
TESTS = {  # no way to make it happen in the app: a test of the same code
 "A056": "text_that_cannot_be_put_on_the_clipboard_gives_the_old_clipboard_back",
 "C035": "silence_after_a_chunk_follows_the_speed",
 "C037": "a_new_read_replaces_the_old_one_and_empty_text_leaves_it_playing",
 "A039": "a_slow_screen_is_given_up_on_in_time", "B077": "a_slow_screen_is_given_up_on_in_time",
 "B048": "a_key_store_that_fails_means_no_key", "B055": "a_new_dictation_stops_watching_the_last_paste",
 "C106": "a_device_that_cannot_be_reopened_is_noted_once_and_said_each_time", "D126": "helper_waits_for_yappr_to_close_but_not_for_ever",
}
CI = {"B053": "secret-scan.yml", "D154": "secret-scan.yml", "B132": "clean-install.yml", "D149": "clean-install.yml", "D150": "clean-install.yml"}
bad = [v for v in APP.values() if v[1] not in RUN]
if bad:
    sys.exit(f"no such check: {bad}")
if __name__ == "__main__":
    for r in rows():
        if empty(r[5]) and empty(r[4]) and r[0] not in APP and r[0] not in TESTS and r[0] not in CI and "DIFF-OK" not in r[6] and "proven by" not in r[6]:
            print(r[0], r[2], "||", r[3])
