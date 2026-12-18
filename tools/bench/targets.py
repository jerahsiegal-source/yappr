"""Test windows the harness types into / reads from. Run as their own process:

    python targets.py paste <state.json>      a text box; records every text change as (wall time, chars, words)
    python targets.py read  <text file>       shows the text, selected, ready for Ctrl+Alt+X

The paste target never writes the text itself to disk, only its length and word count, so a transcript
of the test audio never ends up in a file.
"""
import json
import sys
import time
import tkinter as tk

PASTE_TITLE = "Yappr bench paste target"
READ_TITLE = "Yappr bench read target"


def paste(out: str) -> None:
    root = tk.Tk()
    root.title(PASTE_TITLE)
    root.geometry("640x260+160+160")
    t = tk.Text(root, wrap="word", font=("Segoe UI", 11))
    t.pack(fill="both", expand=True)
    state = {"events": [], "chars": 0, "words": 0}

    import os

    dirty = [False]

    def poll():
        try:
            txt = t.get("1.0", "end-1c")
            if len(txt) != state["chars"]:
                state["chars"], state["words"] = len(txt), len(txt.split())
                state["events"].append([time.time(), state["chars"], state["words"]])
                dirty[0] = True
            if dirty[0]:
                tmp = out + ".tmp"
                with open(tmp, "w") as f:
                    json.dump(state, f)
                os.replace(tmp, out)  # fails while the harness is reading it: retried next poll
                dirty[0] = False
        except OSError:
            pass
        finally:
            root.after(5, poll)  # never let one failed write stop the polling

    def grab():
        root.lift()
        root.attributes("-topmost", True)
        root.focus_force()
        t.focus_set()

    root.after(200, grab)
    root.after(5, poll)
    root.mainloop()


def read(path: str) -> None:
    text = open(path, encoding="utf-8").read()
    root = tk.Tk()
    root.title(READ_TITLE)
    root.geometry("640x300+180+180")
    t = tk.Text(root, wrap="word", font=("Segoe UI", 11), exportselection=True)
    t.pack(fill="both", expand=True)
    t.insert("1.0", text)

    def select():
        t.tag_add("sel", "1.0", "end-1c")
        t.mark_set("insert", "1.0")
        root.after(300, select)  # keep everything selected, whatever keys arrive

    def grab():
        root.lift()
        root.attributes("-topmost", True)
        root.focus_force()
        t.focus_set()

    t.bind("<Key>", lambda e: "break" if e.keysym not in ("c", "C", "Insert") else None)  # read-only, copy allowed
    root.after(200, grab)
    root.after(250, select)
    root.mainloop()


if __name__ == "__main__":
    {"paste": paste, "read": read}[sys.argv[1]](sys.argv[2])
