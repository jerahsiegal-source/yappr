"""Check learning-from-fixes against a real app, without dictating.

    python tools/try_learn.py "<window title part>" <out.png> [said] [typed]

Focuses the window, pastes a made-up sentence the way Yappr does, then plays the user: selects the word
`said` (default Brian) in the text box and types `typed` (default Bryan) letter by letter. Yappr's real
Learner watches through UI Automation, with a throwaway dictionary. Prints what was learned and the
toast, and saves a screenshot of just that window. Never presses Enter, so nothing is sent.
"""
import ctypes
import os
import subprocess
import sys
import tempfile
import time
from ctypes import wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
os.environ["YAPPR_DATA_DIR"] = tempfile.mkdtemp(prefix="yappr-learn-")

from PIL import ImageGrab  # noqa: E402

from yappr import uia  # noqa: E402
from yappr.config import Store  # noqa: E402
from yappr.learn import Learner  # noqa: E402
from yappr.paste import INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, paste_text  # noqa: E402

user32 = ctypes.WinDLL("user32")
user32.GetForegroundWindow.restype = wintypes.HWND
KEYEVENTF_UNICODE = 4
SENTENCE = "Thanks Brian, I'll send the deck over before Friday."


def type_text(s: str, gap: float = 0.12) -> None:
    for ch in s:
        for up in (False, True):
            i = INPUT(type=INPUT_KEYBOARD)
            i.u.ki = KEYBDINPUT(wVk=0, wScan=ord(ch), dwFlags=KEYEVENTF_UNICODE | (KEYEVENTF_KEYUP if up else 0),
                                time=0, dwExtraInfo=0)
            user32.SendInput(1, ctypes.byref(i), ctypes.sizeof(INPUT))
        time.sleep(gap)


def select_word(word: str) -> bool:
    el = uia.focused()
    p = el.GetCurrentPattern(uia.TEXT_PATTERN)
    if not p:
        return False
    tp = p.QueryInterface(uia._U.IUIAutomationTextPattern)
    r = tp.DocumentRange.FindText(word, True, False)  # last occurrence: the one just pasted
    if not r:
        return False
    r.Select()
    return True


def main():
    title, out = sys.argv[1], sys.argv[2]
    said = sys.argv[3] if len(sys.argv) > 3 else "Brian"
    typed = sys.argv[4] if len(sys.argv) > 4 else "Bryan"
    subprocess.run([sys.executable, str(Path(__file__).parent / "focus_window.py"), title], check=False)
    time.sleep(0.8)
    hwnd = user32.GetForegroundWindow()
    store = Store()
    toasts = []
    learner = Learner(store, lambda msg, undo: toasts.append((msg, undo)))
    sentence = SENTENCE.replace("Brian", said)
    paste_text(" " + sentence, restore_after=0.5)
    learner.watch(sentence)
    time.sleep(1.2)
    if not select_word(said):
        print("RESULT: couldn't select the word through UI Automation (harness limit)")
    type_text(typed)
    for _ in range(40):
        if toasts:
            break
        time.sleep(0.25)
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    ImageGrab.grab((rect.left, rect.top, rect.right, rect.bottom), all_screens=True).save(out)
    print("dictionary:", store.dictionary)
    print("toast:", [m for m, _ in toasts])
    if toasts:
        toasts[0][1]()
        print("after Undo:", store.dictionary)
    learner.stop()


if __name__ == "__main__":
    main()
