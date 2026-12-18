"""Python baseline for examples/asr_bench.rs: same fixtures, same Transcriber settings (int8, 4 threads).

usage (repo root, baseline venv):  set PYTHONPATH=. & set HF_HUB_OFFLINE=1
    python crates/yappr-asr/tools/python_bench.py [runs [threads]]
"""
import ctypes
import sys
import time
from ctypes import wintypes
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from python_reference import long5, read  # noqa: E402

from yappr.stt import Transcriber  # noqa: E402


class PMC(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
        (n, ctypes.c_size_t)
        for n in ("PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage",
                  "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage",
                  "PrivateUsage")
    ]


def memory_mb():
    c = PMC()
    c.cb = ctypes.sizeof(PMC)
    k32 = ctypes.WinDLL("kernel32")
    k32.GetCurrentProcess.restype = wintypes.HANDLE
    gpmi = ctypes.WinDLL("psapi").GetProcessMemoryInfo
    gpmi.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
    gpmi(k32.GetCurrentProcess(), ctypes.byref(c), c.cb)
    return c.WorkingSetSize / 2**20, c.PrivateUsage / 2**20, c.PeakWorkingSetSize / 2**20


CPU = []


def timed(f):
    t, c = time.perf_counter(), time.process_time()
    f()
    CPU.append(time.process_time() - c)
    return time.perf_counter() - t


def cpu_med():
    v = float(np.median(CPU))
    CPU.clear()
    return v


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 5
    threads = int(sys.argv[2]) if len(sys.argv) > 2 else 4
    data = Path(__file__).parent.parent / "tests" / "data"
    fx = {k: read(data / f"{k}.wav") for k in ("short", "dictation", "meeting")}
    l5 = long5(fx)
    ws0, pb0, _ = memory_mb()
    tr = Transcriber("nemo-parakeet-tdt-0.6b-v2", "int8", threads, 10)
    t = time.perf_counter()
    tr.ensure_loaded()
    load = time.perf_counter() - t
    ws, pb, _ = memory_mb()
    s3 = float(np.median([timed(lambda: tr.transcribe(fx["short"])) for _ in range(runs)]))
    c3 = cpu_med()
    s12 = float(np.median([timed(lambda: tr.transcribe(fx["dictation"])) for _ in range(runs)]))
    c12 = cpu_med()
    wsa, pba, _ = memory_mb()
    seg = float(np.median([timed(lambda: tr.transcribe_segments(l5)) for _ in range(max(1, min(runs, 3)))]))
    cseg = cpu_med()
    wse, pbe, peak = memory_mb()
    print(f"PY load_s={load:.2f} short_s={s3:.3f} dictation_s={s12:.3f} long5_segments_s={seg:.2f} "
          f"cpu_short_s={c3:.2f} cpu_dictation_s={c12:.2f} cpu_long5_s={cseg:.1f} "
          f"ws_start_mb={ws0:.0f} private_start_mb={pb0:.0f} ws_loaded_mb={ws:.0f} private_loaded_mb={pb:.0f} "
          f"ws_after_dictation_mb={wsa:.0f} private_after_dictation_mb={pba:.0f} "
          f"ws_after_segments_mb={wse:.0f} private_after_segments_mb={pbe:.0f} peak_ws_mb={peak:.0f}")


if __name__ == "__main__":
    main()
