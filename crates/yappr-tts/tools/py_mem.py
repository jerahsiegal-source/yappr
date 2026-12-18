"""Baseline RAM of the Python read-aloud engine, measured like `tts_tool mem`: process working set and
private commit at start, with the voice ready, and after synthesizing a long reply at 1.3x.

    PYTHONPATH=<worktree> python crates/yappr-tts/tools/py_mem.py
"""
import ctypes
import json
import tempfile
from ctypes import wintypes
from pathlib import Path


class PMC(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD), ("PeakWorkingSetSize", ctypes.c_size_t),
                ("WorkingSetSize", ctypes.c_size_t), ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPagedPoolUsage", ctypes.c_size_t), ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                ("QuotaNonPagedPoolUsage", ctypes.c_size_t), ("PagefileUsage", ctypes.c_size_t),
                ("PeakPagefileUsage", ctypes.c_size_t), ("PrivateUsage", ctypes.c_size_t)]


def mem():
    c = PMC()
    c.cb = ctypes.sizeof(PMC)
    k = ctypes.WinDLL("kernel32")
    k.GetCurrentProcess.restype = wintypes.HANDLE
    p = ctypes.WinDLL("psapi")
    p.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
    p.GetProcessMemoryInfo(k.GetCurrentProcess(), ctypes.byref(c), c.cb)
    return c.WorkingSetSize / 1048576, c.PrivateUsage / 1048576


def main():
    ws0, pv0 = mem()
    from yappr import tts
    from yappr.speech_text import chunks
    v = tts.Voice(Path(tempfile.mkdtemp()))
    v.ensure_loaded()
    ws1, pv1 = mem()
    text = " ".join(f"Sentence number {i} is an ordinary sentence of normal length for a reply, with a few clauses."
                    for i in range(40))
    for ch in chunks(text):
        v.synth(ch.text, "af_heart", 1.3)
    ws2, pv2 = mem()
    print(json.dumps({"g2p": "python", "start_ws_mb": round(ws0, 1), "start_private_mb": round(pv0, 1),
                      "ready_ws_mb": round(ws1, 1), "ready_private_mb": round(pv1, 1),
                      "after_read_ws_mb": round(ws2, 1), "after_read_private_mb": round(pv2, 1)}))


if __name__ == "__main__":
    main()
