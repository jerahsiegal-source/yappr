"""How long one key press takes to get through Windows right now, in ms: every program listening to the keyboard (Yappr's
hook, but also any other app's) handles it first, so a stuck one slows every key. Taps an unassigned key; types nothing.

    python key_delay.py [seconds] [every s]"""
import ctypes
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import winkeys  # noqa: E402


def tap_ms(vk: int = 0xE8) -> float:
    t0 = time.perf_counter()
    for up in (0, winkeys.KEYEVENTF_KEYUP):
        i = winkeys.INPUT(type=winkeys.INPUT_KEYBOARD)
        i.u.ki = winkeys.KEYBDINPUT(wVk=vk, wScan=0, dwFlags=up, time=0, dwExtraInfo=0)
        ctypes.windll.user32.SendInput(1, ctypes.byref(i), ctypes.sizeof(winkeys.INPUT))
    return (time.perf_counter() - t0) * 1000


if __name__ == "__main__":
    secs, every = float(sys.argv[1]) if len(sys.argv) > 1 else 20, float(sys.argv[2]) if len(sys.argv) > 2 else 0.25
    v, end = [], time.time() + secs
    while time.time() < end:
        v.append(tap_ms()); time.sleep(every)
    v.sort()
    print(f"{len(v)} taps: median {v[len(v) // 2]:.1f} ms, p95 {v[int(len(v) * .95)]:.1f} ms, slowest {v[-1]:.0f} ms, over 200 ms: {sum(x > 200 for x in v)}")
