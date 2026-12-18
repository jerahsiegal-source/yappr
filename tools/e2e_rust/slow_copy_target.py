"""A window that answers the copy keys late, like a slow app: the copy arrives <delay> ms after the first one.

    python slow_copy_target.py <title> <delay ms> <text>
"""
import sys
import tkinter as tk

title, delay, text = sys.argv[1], int(sys.argv[2]), sys.argv[3]
root = tk.Tk()
root.title(title)
root.geometry("500x200+260+260")
waiting = False


def copied(_):
    global waiting
    if not waiting:
        waiting = True
        root.after(delay, put)
    return "break"


def put():
    global waiting
    waiting = False
    root.clipboard_clear()
    root.clipboard_append(text)
    root.update()


for k in ("<Control-Insert>", "<Control-c>", "<Control-C>"):
    root.bind(k, copied)
root.after(200, lambda: (root.lift(), root.attributes("-topmost", True), root.focus_force()))
root.mainloop()
