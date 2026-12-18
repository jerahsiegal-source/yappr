"""Process-tree sampling (memory + CPU) and machine-load records.

TreeMonitor follows one launched process and everything below it (the venv launcher, the real Python,
hotkey_host, a window process; or yappr.exe and any `yappr.exe --window` child). It samples working set
and private bytes of every member at `hz` (default 20 Hz) and re-discovers members once a second.
CPU time of members that exit is kept, so CPU seconds over an interval stay correct.
"""
from __future__ import annotations

import threading
import time

import psutil

import winsys


class TreeMonitor:
    def __init__(self, root_pid: int, hz: float = 20.0):
        self.root = root_pid
        snap = winsys.snapshot()
        self.root_created = snap[root_pid].created if root_pid in snap else None
        self.dt = 1.0 / hz
        self.lock = threading.Lock()
        self.members: dict[int, psutil.Process] = {}
        self.known: dict[int, tuple[str, int]] = {}  # pid -> (name, created) of every member ever seen
        self.cpu_last: dict[int, float] = {}
        self.cpu_dead = 0.0
        self.samples: list[tuple[float, int, int, float, int]] = []  # (perf_counter, ws, private, cpu_s, nproc)
        self._stop = threading.Event()
        self._refresh(snap)
        self.t = threading.Thread(target=self._run, name="tree-monitor", daemon=True)
        self.t.start()

    # ---- members
    def _refresh(self, snap=None) -> None:
        snap = snap or winsys.snapshot()
        pids = winsys.descendants(snap, self.root, self.root_created)
        with self.lock:
            for pid in pids:
                if pid not in self.members:
                    try:
                        self.members[pid] = psutil.Process(pid)
                        self.known[pid] = (snap[pid].name, snap[pid].created)
                    except psutil.Error:
                        pass

    def pids(self) -> dict[int, tuple[str, int]]:
        """Every member seen so far: pid -> (image name, creation time). Used to kill only our own."""
        with self.lock:
            return dict(self.known)

    def alive_names(self) -> list[str]:
        with self.lock:
            return sorted(self.known[p][0] for p in self.members)

    # ---- sampling
    def _sample(self) -> tuple[int, int, float, int]:
        ws = priv = 0
        with self.lock:
            items = list(self.members.items())
        for pid, p in items:
            try:
                m = p.memory_info()
                c = p.cpu_times()
                ws += m.rss
                priv += m.private
                self.cpu_last[pid] = c.user + c.system
            except psutil.Error:
                with self.lock:
                    self.members.pop(pid, None)
                self.cpu_dead += self.cpu_last.pop(pid, 0.0)
        return ws, priv, self.cpu_dead + sum(self.cpu_last.values()), len(items)

    def _run(self) -> None:
        next_refresh = time.perf_counter() + 1.0
        while not self._stop.is_set():
            t = time.perf_counter()
            ws, priv, cpu, n = self._sample()
            self.samples.append((t, ws, priv, cpu, n))
            if t >= next_refresh:
                try:
                    self._refresh()
                except Exception:
                    pass
                next_refresh = time.perf_counter() + 1.0
            self._stop.wait(max(0.0, self.dt - (time.perf_counter() - t)))

    def stop(self) -> None:
        self._stop.set()
        self.t.join(2)

    # ---- queries
    def now(self) -> dict:
        self._refresh()
        ws, priv, cpu, n = self._sample()
        return {"ws_mb": ws / 2**20, "private_mb": priv / 2**20, "cpu_s": cpu, "nproc": n}

    def cpu_s(self) -> float:
        return self._sample()[2]

    def window(self, t0: float, t1: float) -> list[tuple]:
        return [s for s in self.samples if t0 <= s[0] <= t1]

    def peak(self, t0: float, t1: float) -> dict:
        w = self.window(t0, t1)
        if not w:
            return {"peak_ws_mb": None, "peak_private_mb": None, "n_samples": 0, "rate_hz": None}
        dur = max(1e-9, w[-1][0] - w[0][0])
        return {"peak_ws_mb": round(max(s[1] for s in w) / 2**20, 1),
                "peak_private_mb": round(max(s[2] for s in w) / 2**20, 1),
                "n_samples": len(w), "rate_hz": round((len(w) - 1) / dur, 1) if len(w) > 1 else None,
                "cpu_s": round(w[-1][3] - w[0][3], 3)}

    def settle_snapshot(self, secs: float = 3.0) -> dict:
        """Median of the samples over the next `secs` seconds (idle snapshots)."""
        t0 = time.perf_counter()
        time.sleep(secs)
        w = self.window(t0, time.perf_counter())
        if not w:
            n = self.now()
            return {"ws_mb": round(n["ws_mb"], 1), "private_mb": round(n["private_mb"], 1), "nproc": n["nproc"]}
        ws = sorted(s[1] for s in w)[len(w) // 2]
        pv = sorted(s[2] for s in w)[len(w) // 2]
        return {"ws_mb": round(ws / 2**20, 1), "private_mb": round(pv / 2**20, 1), "nproc": w[-1][4],
                "processes": self.alive_names()}


def kill_tree(mon: TreeMonitor | None, root_pid: int | None = None) -> list[str]:
    """Kill only processes we launched: every member the monitor saw (plus anything now below the root),
    each checked against its recorded creation time so a reused pid is never touched."""
    known = dict(mon.pids()) if mon else {}
    snap = winsys.snapshot()
    if mon and root_pid:
        for pid in winsys.descendants(snap, root_pid, mon.root_created):
            known.setdefault(pid, (snap[pid].name, snap[pid].created))
    killed = []
    for pid, (name, created) in sorted(known.items(), key=lambda kv: -kv[1][1]):  # children first
        cur = snap.get(pid)
        if cur is None or cur.created != created:
            continue
        try:
            psutil.Process(pid).kill()
            killed.append(f"{name}:{pid}")
        except psutil.Error:
            pass
    return killed


# --------------------------------------------------------------------------- machine load

def machine_load(exclude: set[int] = frozenset(), secs: float = 1.0, top: int = 5) -> dict:
    """Total CPU% over `secs` and the `top` other processes by CPU (excluding `exclude` and this harness)."""
    import os

    exclude = set(exclude) | {os.getpid()}
    s0, i0 = winsys.snapshot(), winsys.system_times()
    time.sleep(secs)
    s1, i1 = winsys.snapshot(), winsys.system_times()
    idle = i1[0] - i0[0]
    total = (i1[1] - i0[1]) + (i1[2] - i0[2])
    busy_pct = 100.0 * (1 - idle / total) if total > 0 else None
    ncpu = winsys.cpu_count()
    rows = []
    for pid, p in s1.items():
        if pid in (0, 4) and p.name in ("System Idle Process", ""):
            continue
        if pid == 0 or pid in exclude:
            continue
        q = s0.get(pid)
        if q is None or q.created != p.created:
            continue
        d = p.cpu_s - q.cpu_s
        if d > 0:
            rows.append((d, p.name))
    rows.sort(reverse=True)
    # name only (no command lines, nothing from other apps' data)
    return {"total_cpu_pct": round(busy_pct, 1) if busy_pct is not None else None,
            "top": [{"name": n, "cpu_pct_of_machine": round(100 * d / secs / ncpu, 1)} for d, n in rows[:top]],
            "ts": time.time()}
