"""Wait until no other test copy of Yappr is running on this PC, and notice one that starts meanwhile.

Two copies fight over the same keys: the one started last sees a key first and may swallow it, so a run next to
another copy proves nothing. The installed Yappr of this PC's user doesn't count (it starts first, so it sees keys last).
Only process names, program paths and "-m yappr" are looked at. Nothing is ever stopped."""
import sys
import threading
import time
from pathlib import Path

import psutil

sys.path.append(str(Path(__file__).resolve().parent / "bench"))
import winsys  # noqa: E402

INSTALLED = str(Path.home() / "AppData" / "Local" / "Programs" / "Yappr").lower()


def others(mine: set[int]) -> set[int]:
    """Process ids of test copies of Yappr that aren't in `mine` or started by one of them."""
    info = {pid: (p.name.lower(), p.ppid) for pid, p in winsys.snapshot().items()}  # psutil can hang on a stuck process

    def ask(pid: int, what: str):
        try:
            return getattr(psutil.Process(pid), what)()
        except psutil.Error:
            return None

    def chain(pid: int) -> list[int]:
        up: list[int] = []
        while pid in info and pid not in up:
            up.append(pid)
            pid = info[pid][1]
        return up

    found = set()
    for pid, (name, _) in info.items():
        if name not in ("yappr.exe", "python.exe", "pythonw.exe"):
            continue
        up = chain(pid)
        if any(x in mine for x in up):
            continue
        if name != "yappr.exe":
            args = ask(pid, "cmdline") or []
            if not any(a == "-m" and b == "yappr" for a, b in zip(args, args[1:])):
                continue
        if any((ask(x, "exe") or "").lower().startswith(INSTALLED) for x in up if info[x][0] in ("yappr.exe", "python.exe", "pythonw.exe")):
            continue
        found.add(pid)
    return found


def wait(mine: set[int], timeout: float = 3600, calm_s: float = 20) -> float:
    """Wait until nobody else's copy has been running for `calm_s`. Returns the seconds waited."""
    t0 = time.time()
    clear = None
    while time.time() - t0 < timeout:
        if others(mine):
            clear = None
        elif clear is None:
            clear = time.time()
        elif time.time() - clear >= calm_s:
            return time.time() - t0
        time.sleep(2)
    raise TimeoutError("another test copy of Yappr kept running")


class Watch:
    """`met` becomes True if another copy shows up before stop()."""

    def __init__(self, mine):
        self.met = False
        self._stop = threading.Event()
        self._t = threading.Thread(target=self._run, args=(mine,), daemon=True)
        self._t.start()

    def _run(self, mine):
        while not self._stop.wait(5):
            if others(mine() if callable(mine) else mine):
                self.met = True
                return

    def stop(self) -> bool:
        self._stop.set()
        self._t.join(10)
        return self.met
