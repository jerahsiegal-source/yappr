"""Read-aloud test target: a Tk text box holding the given text, all of it selected, focused.

    python read_target.py <title> <text file>
"""
import sys
import tkinter as tk

title, path = sys.argv[1], sys.argv[2]
root = tk.Tk()
root.title(title)
root.geometry("700x300+220+220")
t = tk.Text(root, wrap="word", font=("Segoe UI", 11), exportselection=True)
t.pack(fill="both", expand=True)
t.insert("1.0", open(path, encoding="utf-8").read())


def grab():
    root.lift()
    root.attributes("-topmost", True)
    root.focus_force()
    t.focus_set()
    select()


def select():
    t.focus_set()  # the window can be in front without its text box having the focus
    t.tag_remove("sel", "1.0", "end")
    t.tag_add("sel", "1.0", "end-1c")


# the test asks for a fresh selection by writing "select" to <text file>.cmd
def poll():
    import os
    cmd = path + ".cmd"
    if os.path.exists(cmd):
        try:
            os.remove(cmd)
        except OSError:
            pass
        select()
    root.after(100, poll)


root.after(200, grab)
root.after(300, poll)
root.mainloop()
