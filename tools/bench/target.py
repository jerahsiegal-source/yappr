"""Dedicated synthetic editor. Only report change times, lengths and hashes."""
import hashlib
import json
import sys
import time
import tkinter as tk
from pathlib import Path

folder = Path(sys.argv[1])
root = tk.Tk()
root.title(folder.name)
root.geometry("460x220+80+80")
box = tk.Text(root, wrap="word")
box.pack(fill="both", expand=True)
if sys.argv[2] == "read":
    box.insert("1.0", (folder/"passage.txt").read_text(encoding="utf8"))
    box.tag_add("sel","1.0","end-1c")
box.edit_modified(False)


def change(_):
    if not box.edit_modified():
        return
    stamp = time.perf_counter()
    value = box.get("1.0", "end-1c")
    with (folder/"changes").open("a") as f:
        print(json.dumps([stamp, len(value), hashlib.sha256(value.encode()).hexdigest()]), file=f)
    box.edit_modified(False)


box.bind("<<Modified>>", change)
root.attributes("-topmost", True)
root.after(150, box.focus_force)
root.mainloop()
