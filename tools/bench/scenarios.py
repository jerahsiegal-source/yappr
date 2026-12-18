"""The measurements. Each function drives one running instance and emits raw sample rows.

Every row: {"app", "round", "session", "metric", "value", "unit", ...extra}. Rows with "warmup": true or
"error" are kept in the raw file but left out of the medians.
"""
from __future__ import annotations

import json
import subprocess
import sys
import time
from pathlib import Path

import psutil

import apps
import audio_probe
import procmon
import winsys
from targets import PASTE_TITLE, READ_TITLE

HERE = Path(__file__).resolve().parent
PY = sys.executable  # the harness's own Python runs the test windows and the CPU benchmark

SHORT_TEXT = ("Yappr benchmark. This short paragraph is read aloud to time how quickly the first "
              "sound comes out of the speakers.")
LONG_TEXT = " ".join([
    "The harbour town woke slowly that morning, with fog lying low over the water and the gulls arguing on the pier.",
    "Fishing boats came in one by one, their engines muttering, and the people on the quay began to sort the catch into crates of ice.",
    "A baker at the corner opened her shutters and the smell of fresh bread drifted down the narrow street towards the market square.",
    "By nine o'clock the fog had lifted, and the hills behind the town showed green and gold in the early autumn light.",
    "Children ran past the fountain on their way to school, and an old man fed the pigeons from a paper bag, as he did every day.",
    "In the library, a clerk sorted the returned books and stamped the new arrivals, humming a tune she could not quite remember.",
    "Down at the boatyard, two carpenters argued gently about the best way to fit a new plank to the hull of a small sailing boat.",
    "The ferry sounded its horn twice, and a line of cars rolled slowly aboard, bound for the island across the bay.",
    "At noon the church bell rang, and the whole town seemed to pause for a moment before carrying on with its quiet business.",
    "In the afternoon the wind picked up from the west, and the sails in the harbour filled and leaned as the boats went out again.",
    "Evening brought a soft orange light over the rooftops, and the smell of cooking drifted from open kitchen windows.",
    "When night fell, the lighthouse began its slow sweep across the dark water, and the town settled down to sleep.",
])


class Ctx:
    """Shared state for one app in one round."""

    def __init__(self, args, app: apps.AppSpec, rnd: int, out, fake_llm, loopback, test_dir: Path, run_dir: Path):
        self.a, self.app, self.round, self.out = args, app, rnd, out
        self.llm, self.lb, self.test, self.run_dir = fake_llm, loopback, test_dir, run_dir
        self.session = ""
        self.load: dict = {}
        self.presses: list[tuple[float, float]] = []  # (press, paste) spans of the dictations we drove

    def emit(self, metric: str, value, unit: str = "", **extra) -> dict:
        row = {"app": self.app.label, "round": self.round, "session": self.session, "metric": metric,
               "value": None if value is None else (round(value, 4) if isinstance(value, float) else value),
               "unit": unit, "ts": time.time(), **self.load, **extra}
        self.out(row)
        return row

    def note(self, **kw) -> None:
        self.out({"app": self.app.label, "round": self.round, "session": self.session, "kind": "note", "ts": time.time(), **kw})

    # ---- machine load around each measurement
    def gate(self, phase: str, exclude: set[int]) -> None:
        """Record machine load; if it's above --busy-pct wait (up to --load-wait s) for it to drop."""
        foreign = apps.foreign_app_processes(exclude)
        t_end = time.time() + self.a.load_wait
        while True:
            ld = procmon.machine_load(exclude)
            if ld["total_cpu_pct"] is None or ld["total_cpu_pct"] <= self.a.busy_pct or time.time() >= t_end:
                break
            time.sleep(5)
        self.out({"app": self.app.label, "round": self.round, "session": self.session, "kind": "load",
                  "phase": phase, "when": "before", "foreign_app_procs": foreign, **ld})
        self.load = {"phase": phase, "load_before_pct": ld["total_cpu_pct"], "foreign_app_procs_before": foreign,
                     "contended": bool(self.a.contended),
                     "load_flag": bool(ld["total_cpu_pct"] is not None and ld["total_cpu_pct"] > self.a.busy_pct)}

    def gate_after(self, phase: str, exclude: set[int]) -> None:
        ld = procmon.machine_load(exclude)
        foreign = apps.foreign_app_processes(exclude)
        self.out({"app": self.app.label, "round": self.round, "session": self.session, "kind": "load",
                  "phase": phase, "when": "after", "foreign_app_procs": foreign, **ld})
        self.load["foreign_app_procs_after"] = foreign
        if ld["total_cpu_pct"] is not None and ld["total_cpu_pct"] > self.a.busy_pct:
            self.load["load_flag"] = True
        self.load["load_after_pct"] = ld["total_cpu_pct"]


def same_image_elsewhere(app: apps.AppSpec, ours: set[int]) -> int:
    """How many processes we didn't start have the same image name (pythonw.exe / yappr.exe). Name only:
    a hint that the interpreter or exe files are already in the OS file cache."""
    name = "pythonw.exe" if app.kind == "python" else app.path.name.lower()
    return sum(1 for pid, p in winsys.snapshot().items() if pid not in ours and p.name.lower() == name)


# --------------------------------------------------------------------------- startup + idle

def launch(ctx: Ctx, prof: apps.Profile, extra_env: dict, which: str) -> apps.Instance | None:
    ctx.gate(f"{which}-start", set())
    elsewhere = same_image_elsewhere(ctx.app, set())
    inst = apps.Instance(ctx.app, prof, extra_env, ctx.a.hz)
    t = inst.wait_started(ctx.a.start_timeout)
    exclude = set(inst.mon.pids())
    ctx.gate_after(f"{which}-start", exclude)
    if t is None:
        ctx.emit(f"{which}_start_s", None, "s", error="no 'Yappr started' line", alive=inst.alive())
        inst.stop()
        return None
    ctx.emit(f"{which}_start_s", t, "s", same_image_running_elsewhere=elsewhere,
             fresh_data_dir=(which == "cold"), launches_before_in_this_run=ctx.a._launches.get(ctx.app.label, 0))
    ctx.a._launches[ctx.app.label] = ctx.a._launches.get(ctx.app.label, 0) + 1
    return inst


def wait_voice_ready(ctx: Ctx, inst: apps.Instance) -> None:
    """Python preloads the voice 3 s after start. Wait for that line, then until --idle-after s after start."""
    r = inst.log.wait_for(apps.RX["voice"], ctx.a.voice_timeout, since=inst.t_launch)
    if r:
        ctx.emit("voice_load_s", float(r[1].group(1)), "s", source="log")
    else:
        ctx.emit("voice_load_s", None, "s", error="no 'voice model loaded' line")
    rest = inst.t_started + ctx.a.idle_after - time.perf_counter()
    if rest > 0:
        time.sleep(rest)


def foreign_activity(ctx: Ctx, inst: apps.Instance) -> int:
    """Hotkey starts / dictations in OUR log that we didn't drive (another app on the Alt+Shift chord)."""
    hits = inst.log.find(r"hotkey start\b|" + apps.RX["dictation"], since=inst.t_launch)
    return sum(1 for t, _ in hits if not any(a - 0.5 <= t <= b + 1.0 for a, b in ctx.presses))


def idle_snapshot(ctx: Ctx, inst: apps.Instance, name: str) -> None:
    s = inst.mon.settle_snapshot(3.0)
    foreign = foreign_activity(ctx, inst)  # e.g. a foreign press loaded the speech model: not a clean state
    v = {"foreign_hotkey_activity": foreign, "origin_unverified": foreign > 0}
    ctx.emit(f"mem_{name}_ws_mb", s["ws_mb"], "MB", nproc=s["nproc"], processes=s.get("processes"), **v)
    ctx.emit(f"mem_{name}_private_mb", s["private_mb"], "MB", nproc=s["nproc"], **v)


def idle_cpu(ctx: Ctx, inst: apps.Instance, secs: float) -> None:
    c0, t0 = inst.mon.cpu_s(), time.perf_counter()
    time.sleep(secs)
    c1, t1 = inst.mon.cpu_s(), time.perf_counter()
    pct_core = 100 * (c1 - c0) / (t1 - t0)
    foreign = foreign_activity(ctx, inst)
    v = {"foreign_hotkey_activity": foreign, "origin_unverified": foreign > 0}
    ctx.emit("cpu_idle_pct_core", pct_core, "% of one core", secs=round(t1 - t0, 1), **v)
    ctx.emit("cpu_idle_pct_machine", pct_core / winsys.cpu_count(), "% of machine", secs=round(t1 - t0, 1), **v)


# --------------------------------------------------------------------------- dictation

class PasteTarget:
    def __init__(self, run_dir: Path):
        self.state = run_dir / f"paste_state_{time.time_ns()}.json"
        self.p = subprocess.Popen([PY, str(HERE / "targets.py"), "paste", str(self.state)])
        self.hwnd = 0
        for _ in range(200):
            time.sleep(0.05)
            self.hwnd = winsys.find_window(PASTE_TITLE, self.p.pid)
            if self.hwnd:
                break
        time.sleep(0.3)

    def read(self) -> dict:
        try:
            return json.loads(self.state.read_text())
        except Exception:
            return {"events": [], "chars": 0, "words": 0}

    def close(self) -> None:
        self.p.kill()
        try:
            self.state.unlink()
        except OSError:
            pass


def dictate(ctx: Ctx, inst: apps.Instance, tgt: PasteTarget, clip: str, wav: Path, n: int, first_of_instance: bool) -> dict | None:
    import soundfile as sf

    secs = sf.info(str(wav)).duration
    inst.prof.set_mic(wav)
    if not winsys.focus(tgt.hwnd):
        ctx.emit(f"dictation_{clip}_external_s", None, "s", error="paste target never got focus", run=n)
        return None
    before = tgt.read()
    chars0 = before["chars"]
    CTRL, SHIFT = winsys.VK["lalt"], winsys.VK["lshift"]  # the test chord, Alt+Shift: Ctrl+Alt+X must stay free to read
    t_press = time.perf_counter()
    winsys.key(CTRL)
    time.sleep(0.05)
    winsys.key(SHIFT)
    time.sleep(secs + 0.3)
    fg_ok = winsys.foreground() == tgt.hwnd
    winsys.key(SHIFT, True)
    t_rel_wall, t_rel = time.time(), time.perf_counter()
    winsys.key(CTRL, True)
    # wait for the paste and the log line
    first_change = None
    deadline = time.perf_counter() + ctx.a.paste_timeout + secs
    line = None
    while time.perf_counter() < deadline:
        st = tgt.read()
        if first_change is None:
            ev = [e for e in st["events"] if e[0] >= t_rel_wall - 0.05 and e[1] > chars0]
            if ev:
                first_change = ev[0][0]
        hits = inst.log.find(apps.RX["dictation"], since=t_rel - 0.05)
        if hits:
            line = hits[0][1]
            if first_change is None and time.perf_counter() - hits[0][0] > 3.0:
                break  # the app logs after pasting: 3 s later with nothing in our box, it didn't paste here
        if first_change is not None and line is not None:
            break
        time.sleep(0.02)
    t_done = time.perf_counter()
    fg_hwnd = winsys.foreground()
    fg_after = fg_hwnd == tgt.hwnd  # False: something took focus; the app then won't paste
    fg_owner = None
    if not fg_after and fg_hwnd:  # who has it: image name only (never a window title), and whether it's ours
        pid = winsys.window_pid(fg_hwnd)
        snap = winsys.snapshot()
        fg_owner = (snap[pid].name if pid in snap else "?") + (" (our app)" if pid in inst.mon.pids() else "")
    time.sleep(0.6)
    after = tgt.read()
    stt_load = inst.log.find(apps.RX["stt_loaded"], since=t_press, until=t_done + 0.1)
    peak = inst.mon.peak(t_press, t_done + 0.5)
    cpu_rel = inst.mon.window(t_rel, t_done + 0.5)
    # Did this result come from OUR instance and OUR key press? Another app on the same Alt+Shift chord
    # (another experiment's test instance) could paste into our window, or make ours record.
    held = secs + 0.35
    audio_s = float(line.group(1)) if line is not None else None
    paste_events = [e for e in after["events"] if e[0] >= t_rel_wall - 0.05 and e[1] > chars0]
    starts = inst.log.find(r"hotkey start\b", since=t_press - 0.5, until=t_done + 0.1)
    ctx.presses.append((t_press, t_done))
    # the fake mic is paced by sleeps, so on a loaded PC it delivers a little less audio than we held for
    verified = (line is not None and first_change is not None
                and held - max(1.0, 0.1 * held) <= audio_s <= held + 1.0 and len(paste_events) >= 1)
    extra = {"run": n, "clip": clip, "clip_s": round(secs, 2), "words_pasted": after["words"] - before["words"],
             "target_kept_focus": fg_ok, "target_focused_after": fg_after, "focus_taken_by": fg_owner, "stt_model_loaded_during": bool(stt_load),
             "warmup": bool(stt_load) or first_of_instance,
             "origin_unverified": not verified, "our_log_line": line is not None, "our_target_pasted": first_change is not None,
             "logged_audio_s_vs_held": None if audio_s is None else round(audio_s - held, 2),
             "paste_events": len(paste_events), "hotkey_starts_logged": len(starts)}
    if first_change is None:
        ctx.emit(f"dictation_{clip}_external_s", None, "s", error="nothing pasted" + ("" if fg_after else " (focus moved away from the target)"), **extra)
    else:
        ctx.emit(f"dictation_{clip}_external_s", first_change - t_rel_wall, "s", **extra)
    if line is not None:
        ctx.emit(f"dictation_{clip}_internal_ready_s", float(line.group(2)), "s", stt_s=float(line.group(3)),
                 audio_s=float(line.group(1)), method=line.group(4), **extra)
    else:
        ctx.emit(f"dictation_{clip}_internal_ready_s", None, "s", error="no 'dictation ... ready in' line", **extra)
    ctx.emit(f"mem_peak_dictation_{clip}_ws_mb", peak["peak_ws_mb"], "MB", rate_hz=peak["rate_hz"], **extra)
    ctx.emit(f"mem_peak_dictation_{clip}_private_mb", peak["peak_private_mb"], "MB", **extra)
    ctx.emit(f"cpu_s_dictation_{clip}", peak.get("cpu_s"), "CPU s (press to paste+0.5s)", **extra)
    if len(cpu_rel) > 1:
        ctx.emit(f"cpu_s_after_release_{clip}", cpu_rel[-1][3] - cpu_rel[0][3], "CPU s (release to paste+0.5s)", **extra)
    return {"t_press": t_press, "t_done": t_done, "verified": verified}


def run_bench(secs: float) -> subprocess.Popen:
    return subprocess.Popen([PY, str(HERE / "cpubench.py"), str(secs)], stdout=subprocess.PIPE, text=True)


def bench_units(p: subprocess.Popen) -> list[tuple[float, float]]:
    out, _ = p.communicate(timeout=600)
    try:
        return [tuple(x) for x in json.loads(out)]
    except Exception:
        return []


def mean_unit(units, t0: float, t1: float) -> tuple[float | None, int]:
    d = [e - s for s, e in units if s >= t0 and e <= t1]
    return (sum(d) / len(d), len(d)) if d else (None, 0)


def foreground_dictation(ctx: Ctx, inst: apps.Instance, tgt: PasteTarget, wav: Path, idle_mean: float | None) -> None:
    """CPU-bound benchmark in another process while a long dictation records and is transcribed."""
    import soundfile as sf

    secs = sf.info(str(wav)).duration
    b = run_bench(secs + 25)
    time.sleep(0.5)
    r = dictate(ctx, inst, tgt, "fg30", wav, 0, False)
    units = bench_units(b)
    if r is None or idle_mean is None or not r["verified"]:
        ctx.emit("foreground_slowdown_dictation_pct", None, "%", error="no verified dictation or no idle baseline")
        return
    m, n = mean_unit(units, r["t_press"], r["t_done"])
    ctx.emit("foreground_slowdown_dictation_pct", None if m is None else 100 * (m / idle_mean - 1), "%",
             unit_s_idle=round(idle_mean, 4), unit_s_during=None if m is None else round(m, 4), units=n)


def foreground_idle(ctx: Ctx, secs: float = 8.0) -> float | None:
    b = run_bench(secs)
    units = bench_units(b)
    if not units:
        return None
    m, n = mean_unit(units, units[0][0], units[-1][1])
    ctx.emit("foreground_bench_unit_idle_s", m, "s", units=n)
    return m


# --------------------------------------------------------------------------- read aloud

def read_aloud(ctx: Ctx, inst: apps.Instance, which: str, text: str) -> None:
    X, P, CTRL, ALT = winsys.VK["x"], winsys.VK["p"], winsys.VK["lctrl"], winsys.VK["lalt"]
    path = ctx.run_dir / f"read_{which}.txt"
    path.write_text(text, encoding="utf-8")
    tp = subprocess.Popen([PY, str(HERE / "targets.py"), "read", str(path)])
    hwnd = 0
    for _ in range(200):
        time.sleep(0.05)
        hwnd = winsys.find_window(READ_TITLE, tp.pid)
        if hwnd:
            break
    time.sleep(0.6)
    lb = ctx.lb
    try:
        if not hwnd or not winsys.focus(hwnd):
            ctx.emit(f"read_{which}_first_audio_log_s", None, "s", error="read target never got focus")
            return
        time.sleep(0.4)
        now = time.perf_counter()
        quiet = (audio_probe.first_sound(lb.window(now - 0.7, now), now) is None) if lb else None
        t0 = time.perf_counter()
        winsys.chord(CTRL, ALT, X)
        extra = {"chars": len(text), "quiet_before": quiet, "loopback": bool(lb)}
        # OUR instance copied OUR window's text: "read: N chars selected" in our own log, N = our text
        sel = inst.log.wait_for(r"read: (\d+) chars selected", 12, since=t0)
        n_sel = int(sel[1].group(1)) if sel else None
        extra.update(our_log_selected_chars=n_sel,
                     origin_unverified=not (n_sel is not None and abs(n_sel - len(text)) <= 3))
        if which == "short":
            r = inst.log.wait_for(apps.RX["read"], 45, since=t0)
            t_end = time.perf_counter()
        else:
            # long text: wait for sound, then pause / resume / stop
            first = None
            t_wait = t0 + 20
            while time.perf_counter() < t_wait:
                if lb and audio_probe.first_sound(lb.window(t0, time.perf_counter()), t0) is not None:
                    first = True
                    break
                if not lb and inst.log.find(r"read: \d+ chars selected", since=t0):
                    time.sleep(4)
                    first = True
                    break
                time.sleep(0.05)
            time.sleep(2.5)
            if first and ctx.a.read_pause:
                tpz = time.perf_counter()
                playing = audio_probe.sound_at(lb.window(tpz - 1, tpz), tpz) if lb else None
                winsys.chord(CTRL, ALT, P)
                time.sleep(2.2)
                if lb:
                    w = lb.window(tpz, time.perf_counter())
                    pz = audio_probe.silence_onset(w, tpz, 0.8)
                    ctx.emit("read_pause_latency_s", pz, "s", playing_before=playing, **extra)
                trs = time.perf_counter()
                winsys.chord(CTRL, ALT, P)
                time.sleep(2.0)
                if lb:
                    ctx.emit("read_resume_latency_s", audio_probe.first_sound(lb.window(trs, time.perf_counter()), trs),
                             "s", **extra)
            ts = time.perf_counter()
            playing = audio_probe.sound_at(lb.window(ts - 1, ts), ts) if lb else None
            winsys.chord(CTRL, ALT, X)
            time.sleep(2.5)
            if lb:
                end = time.perf_counter()
                w = lb.window(ts, end)
                ctx.emit("read_stop_latency_s", audio_probe.silence_onset(w, ts, 0.8, until=end), "s", playing_before=playing,
                         silent_after=audio_probe.first_sound(lb.window(ts + 1.0, time.perf_counter()), ts) is None, **extra)
            r = inst.log.wait_for(apps.RX["read"], 10, since=t0)
            t_end = time.perf_counter()
        if r:
            m = r[1]
            ctx.emit(f"read_{which}_first_audio_log_s", float(m.group(5)), "s", how=m.group(1), chunks=int(m.group(4)),
                     speed=float(m.group(2)), **extra)
        else:
            ctx.emit(f"read_{which}_first_audio_log_s", None, "s", error="no 'read ... first audio' line", **extra)
        if lb:
            ctx.emit(f"read_{which}_first_sound_loopback_s", audio_probe.first_sound(lb.window(t0, t_end), t0), "s", **extra)
        pk = inst.mon.peak(t0, t_end)
        ctx.emit(f"mem_peak_read_{which}_ws_mb", pk["peak_ws_mb"], "MB", rate_hz=pk["rate_hz"])
        ctx.emit(f"mem_peak_read_{which}_private_mb", pk["peak_private_mb"], "MB")
        ctx.emit(f"cpu_s_read_{which}", pk.get("cpu_s"), "CPU s")
    finally:
        tp.kill()
        time.sleep(0.5)


# --------------------------------------------------------------------------- meeting

def find_bar(inst: apps.Instance) -> int:
    pids = set(inst.mon.pids())
    best = 0
    for h in winsys.windows_of(pids):
        l, t, r, b = winsys.rect(h)
        s = winsys.dpi_scale(h)
        if 25 * s <= b - t <= 80 * s and 120 * s <= r - l <= 900 * s:
            if not best or (b - t) < (winsys.rect(best)[3] - winsys.rect(best)[1]):
                best = h
    return best


def click_bar_button(inst: apps.Instance, allow_real: bool) -> str:
    """Click the bar's right-hand button (Notes / Stop). Posted messages first (Rust handles those);
    a real click only if allowed and only after checking our bar is the window under the point."""
    h = find_bar(inst)
    if not h:
        return "no-bar"
    s = winsys.dpi_scale(h)
    w, hh = winsys.client_size(h)
    x, y = int(w - 24 * s), int(hh - 22 * s)
    winsys.post_click(h, x, y)
    return "posted"


def real_click(inst: apps.Instance) -> str:
    import ctypes
    from ctypes import wintypes

    h = find_bar(inst)
    if not h:
        return "no-bar"
    s = winsys.dpi_scale(h)
    l, t, r, b = winsys.rect(h)
    x, y = int(r - 24 * s), int(b - 22 * s)
    u = winsys.user32
    old = wintypes.POINT()
    u.GetCursorPos(ctypes.byref(old))
    u.SetCursorPos(x, y)
    time.sleep(0.05)
    under = u.WindowFromPoint(wintypes.POINT(x, y))
    top = u.GetAncestor(under, 2) if under else 0  # GA_ROOT
    if not under or winsys.window_pid(top or under) not in set(inst.mon.pids()):
        u.SetCursorPos(old.x, old.y)
        return "refused: not our window under the point"
    u.mouse_event(0x0002, 0, 0, 0, 0)  # left down
    time.sleep(0.06)
    u.mouse_event(0x0004, 0, 0, 0, 0)  # left up
    time.sleep(0.05)
    u.SetCursorPos(old.x, old.y)
    return "real"


def _meeting_dirs(prof: apps.Profile) -> list[Path]:
    return sorted(p for p in prof.meetings.iterdir() if p.is_dir()) if prof.meetings.exists() else []


def _press_notes(ctx: Ctx, inst: apps.Instance, want_new_dir: bool, before: list[Path]) -> tuple[str, Path | None]:
    """Click Notes (start) and confirm a meeting folder appeared."""
    for how in ("posted", "real"):
        if how == "real" and not ctx.a.allow_real_click:
            break
        t = time.perf_counter()
        tree_before = set(inst.mon.pids())
        res = click_bar_button(inst, ctx.a.allow_real_click) if how == "posted" else real_click(inst)
        if res.startswith(("no-bar", "refused")):
            return res, None
        end = time.perf_counter() + 4
        while time.perf_counter() < end:
            new = [d for d in _meeting_dirs(inst.prof) if d not in before]
            if new:
                return how, new[0]
            if inst.log.find(apps.RX["window"], since=t):
                close_window_children(inst, tree_before)
                return f"{how}: opened the window instead", None
            time.sleep(0.05)
    return "no meeting started", None


def close_window_children(inst: apps.Instance, before: set[int]) -> None:
    """A click that missed the button opens the Yappr window: close that window process (ours: it is in
    our tree and was not there before the click)."""
    time.sleep(1.5)
    snap = winsys.snapshot()
    for pid in winsys.descendants(snap, inst.p.pid, inst.mon.root_created) - before:
        try:
            psutil.Process(pid).kill()
        except psutil.Error:
            pass


def meeting(ctx: Ctx, inst: apps.Instance, folder: Path, speed: float) -> None:
    import soundfile as sf

    dur = max(sf.info(str(folder / f"{k}.wav")).duration for k in ("mic", "sys"))
    time.sleep(ctx.a.quiet_before_click)  # let any toast on the bar expire, so the button is where we click
    before = _meeting_dirs(inst.prof)
    c0 = inst.mon.cpu_s()
    t_start = time.perf_counter()
    how, mdir = _press_notes(ctx, inst, True, before)
    if mdir is None:
        ctx.emit("meeting_stop_to_notes_s", None, "s", error=f"could not start a meeting: {how}")
        return
    ctx.note(meeting_start_click=how)
    play = dur / speed
    time.sleep(play + 2.0)
    pk_rec = inst.mon.peak(t_start, time.perf_counter())
    # foreground benchmark while the notes are written (transcription of the last chunk + summary)
    b = run_bench(ctx.a.meeting_bench_s)
    time.sleep(0.5)
    t_stop = time.perf_counter()
    c_stop = inst.mon.cpu_s()
    res = real_click(inst) if how == "real" else click_bar_button(inst, ctx.a.allow_real_click)
    state = mdir / "state.json"
    summary = mdir / "summary.md"
    stopped = False
    t_end_wait = t_stop + ctx.a.notes_timeout
    done_t = None
    retried = False
    while time.perf_counter() < t_end_wait:
        try:
            st = json.loads(state.read_text(encoding="utf-8"))
        except Exception:
            st = {}
        if summary.exists() and st.get("finished"):
            done_t = time.perf_counter()
            break
        if not stopped and inst.log.find(r"meeting chunk \d+ transcribed|summar", since=t_stop):
            stopped = True
        if not retried and how != "real" and time.perf_counter() - t_stop > 6 and not stopped and not summary.exists():
            # the posted click may not have reached the button (Tk): try a real one if allowed
            if ctx.a.allow_real_click and not inst.log.find(r"meeting chunk", since=t_stop):
                res += " +" + real_click(inst)
            retried = True
        time.sleep(0.05)
    units = bench_units(b)
    chunks = inst.log.find(apps.RX["chunk"], since=t_start)
    lines = 0
    try:
        lines = sum(1 for ln in (mdir / "transcript.md").read_text(encoding="utf-8").splitlines() if ln.startswith("["))
    except OSError:
        pass
    extra = {"speed": speed, "call_s": round(dur, 1), "chunks_logged": len(chunks), "transcript_lines": lines,
             "stop_click": res}
    if done_t is None:
        ctx.emit("meeting_stop_to_notes_s", None, "s", error="notes not written in time", **extra)
        return
    ctx.emit("meeting_stop_to_notes_s", done_t - t_stop, "s", **extra)
    pk = inst.mon.peak(t_start, done_t)
    ctx.emit("mem_peak_meeting_ws_mb", pk["peak_ws_mb"], "MB", rate_hz=pk["rate_hz"], **extra)
    ctx.emit("mem_peak_meeting_private_mb", pk["peak_private_mb"], "MB", **extra)
    ctx.emit("mem_peak_meeting_recording_ws_mb", pk_rec["peak_ws_mb"], "MB", **extra)
    ctx.emit("cpu_s_meeting_total", inst.mon.cpu_s() - c0, "CPU s (start to notes)", **extra)
    ctx.emit("cpu_s_meeting_stop_to_notes", inst.mon.cpu_s() - c_stop, "CPU s (stop to notes)", **extra)
    idle_m = ctx.a._bench_idle.get(ctx.app.label)
    m, n = mean_unit(units, t_stop, done_t)
    if idle_m and m:
        ctx.emit("foreground_slowdown_meeting_notes_pct", 100 * (m / idle_m - 1), "%", unit_s_idle=round(idle_m, 4),
                 unit_s_during=round(m, 4), units=n, **extra)
