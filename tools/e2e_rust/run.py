"""End-to-end journeys against the real yappr.exe (the Rust port), driven by real keys, the real window and files.

    python tools/e2e_rust/run.py [journey ...]      # default: all
    journeys: dictation (a,b,c,i)  cancel_b2b (c-cancel,d)  read (e)  window_meeting (f,g,j)  first_run (h)  recovery (k)  actions (l)  app (m)  context (n)  states (o)  edges (r)
    update (p): needs YAPPR_E2E_OLD_EXE, an official build of another commit (see j_update)
    clean_pc (q): only on a throwaway PC (YAPPR_E2E_CLEAN_PC=1): it turns "Start Yappr when Windows starts" on and off

Every instance gets a fresh data folder under E2E_ROOT, a test chord (never Ctrl+Win), a test credential prefix,
dead update URLs and tools/fake_llm.py as its AI service. Only processes this script started are ever killed.
Writes PASS/FAIL lines to loop/evidence/e2e/results.md and excerpts to loop/evidence/e2e/<journey>.txt.
"""
from __future__ import annotations

import ctypes
import hashlib
import json
import os
import re
import shutil
import tempfile
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

import numpy as np
import psutil
import soundfile as sf

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parent
REPO = TOOLS.parent
sys.path.insert(0, str(TOOLS))
sys.path.append(str(TOOLS / "bench"))
import alone  # noqa: E402
import winkeys  # noqa: E402

EXE = Path(os.environ.get("YAPPR_E2E_EXE", REPO / "target" / "app" / "release" / "yappr.exe"))
DATA = REPO / "crates" / "yappr-asr" / "tests" / "data"
E2E_ROOT = Path(os.environ.get("YAPPR_E2E_ROOT") or Path(tempfile.gettempdir()).resolve() / "yappr-e2e")  # resolve: no short names (RUNNER~1)
NO_SOUND = os.environ.get("YAPPR_E2E_NO_SOUND") == "1"  # a PC without speakers: the checks that need them are named as skipped
EVID = REPO / "loop" / "evidence" / "e2e"
# espeak-ng: YAPPR_ESPEAK_DIR, else where yappr.exe --download-models puts it
ESPEAK = os.environ.get("YAPPR_ESPEAK_DIR") or str(Path(os.environ.get("LOCALAPPDATA", "")) / "Yappr" / "espeak-ng")
LLM_PORT = 18741
PY = sys.executable

user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.GetForegroundWindow.restype = wintypes.HWND
user32.FindWindowW.restype = wintypes.HWND
shell32 = ctypes.WinDLL("shell32")

VK = dict(LCTRL=0xA2, LALT=0xA4, LSHIFT=0xA0, SPACE=0x20, X=0x58, P=0x50, Z=0x5A, K=0x4B, OEM6=0xDD, OEM4=0xDB,
          MASK=0xE8)
CHORD_KEYS = {"ctrl": VK["LCTRL"], "alt": VK["LALT"], "shift": VK["LSHIFT"]}

RESULTS: list[tuple[str, str, str]] = []
MY_PIDS: set[int] = set()


# ----------------------------------------------------------------------------- small helpers
SLOW_KEYS: list[tuple[float, float]] = []  # (when, ms): keys another program listening to the keyboard held up


def key(vk: int, up: bool = False) -> None:
    t0 = time.perf_counter()
    i = winkeys.INPUT(type=winkeys.INPUT_KEYBOARD)
    i.u.ki = winkeys.KEYBDINPUT(wVk=vk, wScan=0, dwFlags=winkeys.KEYEVENTF_KEYUP if up else 0, time=0, dwExtraInfo=0)
    user32.SendInput(1, ctypes.byref(i), ctypes.sizeof(winkeys.INPUT))
    ms = (time.perf_counter() - t0) * 1000
    if ms > 150:
        SLOW_KEYS.append((time.time(), ms))


def chord(*vks: int, hold: float = 0.06) -> None:
    for v in vks:
        key(v); time.sleep(0.03)
    time.sleep(hold)
    for v in reversed(vks):
        key(v, True); time.sleep(0.02)


def cpu_load() -> str:
    try:
        r = subprocess.run(["powershell", "-NoProfile", "-Command",
                            "(Get-CimInstance Win32_Processor | Measure-Object LoadPercentage -Average).Average"],
                           capture_output=True, text=True, timeout=30)
        return r.stdout.strip() + "%"
    except Exception as e:  # noqa: BLE001
        return f"? ({e})"


def in_front() -> str:
    """The window that has the focus: class and process only, never its title (it can belong to the desktop's user)."""
    h = user32.GetForegroundWindow()
    buf, pid = ctypes.create_unicode_buffer(64), wintypes.DWORD()
    user32.GetClassNameW(wintypes.HWND(h), buf, 64)
    user32.GetWindowThreadProcessId(wintypes.HWND(h), ctypes.byref(pid))
    try:
        return f"{buf.value} ({psutil.Process(pid.value).name()}{', ours' if pid.value in MY_PIDS else ''})"
    except psutil.Error:
        return buf.value


def windows_of(pids: set[int]) -> list[tuple[int, str, tuple[int, int, int, int], bool]]:
    out = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(h, _):
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(h, ctypes.byref(pid))
        if pid.value in pids:
            buf = ctypes.create_unicode_buffer(256)
            user32.GetWindowTextW(h, buf, 256)
            r = wintypes.RECT()
            user32.GetWindowRect(h, ctypes.byref(r))
            out.append((h, buf.value, (r.left, r.top, r.right, r.bottom), bool(user32.IsWindowVisible(h))))
        return True

    user32.EnumWindows(cb, 0)
    return out


def tree(pid: int) -> set[int]:
    try:
        pr = psutil.Process(pid)
        return {pid} | {c.pid for c in pr.children(recursive=True)}
    except psutil.Error:
        return set()


def kill_tree(pid: int) -> None:
    try:
        pr = psutil.Process(pid)
        procs = [pr] + pr.children(recursive=True)
    except psutil.Error:
        return
    for q in procs:
        try:
            q.kill()
        except psutil.Error:
            pass
    psutil.wait_procs(procs, timeout=10)


def focus(hwnd: int, tries: int = 30, tap: bool = True) -> bool:
    """`tap=False` while the dictation keys are held: an ordinary key means "a shortcut, not dictation" and cancels it."""
    for _ in range(tries):
        if user32.GetForegroundWindow() == hwnd:
            return True
        k = VK["MASK"] if tap else 0xA3  # right Ctrl: one more modifier doesn't end a dictation
        key(k); key(k, True)  # unassigned key: lets this process hand focus over
        user32.ShowWindow(hwnd, 9)
        user32.SetForegroundWindow(hwnd)
        time.sleep(0.1)
    return user32.GetForegroundWindow() == hwnd


class Target:
    """tools/paste_target.py: a focused text box that records what lands in it."""

    def __init__(self, tag: str):
        self.out = E2E_ROOT / f"target_{tag}_{os.getpid()}.json"
        self.out.unlink(missing_ok=True)
        self.p = subprocess.Popen([PY, str(TOOLS / "paste_target.py"), str(self.out)])
        MY_PIDS.add(self.p.pid)
        self.hwnd = 0
        for _ in range(200):
            time.sleep(0.05)
            for h, t, _, vis in windows_of(tree(self.p.pid)):
                if t == "Yappr paste target" and vis:
                    self.hwnd = h
            if self.hwnd:
                break
        time.sleep(0.4)
        self.focused = bool(self.hwnd) and focus(self.hwnd)

    def text(self) -> str:
        try:
            return json.loads(self.out.read_text())["text"]
        except Exception:  # noqa: BLE001
            return ""

    def wait_text(self, pred, timeout: float) -> str:
        end = time.time() + timeout
        while time.time() < end:
            t = self.text()
            if pred(t):
                time.sleep(0.4)
                return self.text()
            time.sleep(0.1)
        return self.text()

    def close(self):
        kill_tree(self.p.pid)
        self.out.unlink(missing_ok=True)


# ----------------------------------------------------------------------------- the app under test
class Instance:
    def __init__(self, name: str, *, mic: str = "dictation.wav", onboarded: bool = True, chord_name: str = "ctrl+alt",
                 extra_env: dict | None = None, settings: dict | None = None, data: Path | None = None, exe: Path | None = None):
        self.name = name
        self.exe = exe or EXE
        self.chord_name = chord_name
        self.data = data or (E2E_ROOT / f"{name}-{time.strftime('%H%M%S')}")
        self.new_profile = data is None
        self.drive = Path(str(self.data) + "-drive")
        self.data.mkdir(parents=True, exist_ok=True)
        self.drive.mkdir(exist_ok=True)
        self.meetings = self.data / "Meetings"
        if self.new_profile:
            s = {"llm_provider": "openai", "llm_base_url": f"http://127.0.0.1:{LLM_PORT}/v1", "llm_model": "fake",
                 "llm_timeout_s": 20.0, "meetings_dir": str(self.meetings), "auto_update": False}
            s.update(settings or {})
            (self.data / "settings.json").write_text(json.dumps(s, indent=2), encoding="utf-8")
            if onboarded:
                (self.data / ".onboarded").write_text("Welcome finished.\n", encoding="utf-8")
        self.env = dict(os.environ, YAPPR_DATA_DIR=str(self.data), YAPPR_TEST_CHORD=chord_name,
                        YAPPR_TEST_CREDENTIALS="ClaudeWLe2e", YAPPR_ESPEAK_DIR=ESPEAK,
                        YAPPR_UPDATE_RELEASES_URL="http://127.0.0.1:9/none", YAPPR_UPDATE_EDGE_URL="http://127.0.0.1:9/none",
                        YAPPR_API_KEY="e2e-fake", YAPPR_FAKE_MIC=str(DATA / mic), YAPPR_WINDOW_TEST_DIR=str(self.drive))
        self.env.update(extra_env or {})
        self.p: subprocess.Popen | None = None
        self.chord_vks = [CHORD_KEYS[n] for n in chord_name.split("+")]

    @property
    def log_path(self) -> Path:
        return self.data / "yappr.log"

    def log(self) -> str:
        try:
            return self.log_path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            return ""

    def launch(self, wait_started: float = 120) -> bool:
        self.p = subprocess.Popen([str(self.exe)], env=self.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, creationflags=0x00000008 | 0x00000200)
        MY_PIDS.add(self.p.pid)
        self.t_launch = time.time()
        return self.wait_log(r"Yappr started", wait_started, since=self.log_len_before_launch()) is not None

    def log_len_before_launch(self) -> int:
        return getattr(self, "_mark", 0)

    def mark(self) -> int:
        self._mark = len(self.log())
        return self._mark

    def wait_log(self, pattern: str, timeout: float, since: int = 0):
        end = time.time() + timeout
        while time.time() < end:
            m = re.search(pattern, self.log()[since:])
            if m:
                return m
            if self.p and self.p.poll() is not None and not re.search(pattern, self.log()[since:]):
                time.sleep(0.5)
                return re.search(pattern, self.log()[since:])
            time.sleep(0.25)
        return None

    def alive(self) -> bool:
        return bool(self.p) and self.p.poll() is None

    def pids(self) -> set[int]:
        if not self.alive():
            return set()
        for _ in range(5):
            try:
                pr = psutil.Process(self.p.pid)
                return {pr.pid} | {c.pid for c in pr.children(recursive=True)}
            except psutil.Error:  # a child ended while they were being listed
                time.sleep(0.05)
        return set()

    def kill(self):
        if not self.p:
            return
        try:
            pr = psutil.Process(self.p.pid)
            procs = [pr] + pr.children(recursive=True)
        except psutil.Error:
            procs = []
        for q in procs:
            try:
                q.kill()
            except psutil.Error:
                pass
        psutil.wait_procs(procs, timeout=15)
        self.p = None

    def history(self) -> list[dict]:
        try:
            return [json.loads(l) for l in (self.data / "history.jsonl").read_text(encoding="utf-8").splitlines() if l.strip()]
        except OSError:
            return []

    def press_chord_down(self):
        for v in self.chord_vks:
            key(v); time.sleep(0.04)

    def press_chord_up(self):
        for v in reversed(self.chord_vks):
            key(v, True); time.sleep(0.02)

    def bar(self):
        for h, t, r, vis in windows_of(self.pids()):
            if t == "Yappr bar":
                return h, r, vis
        return None

    # --- window test driver: <n>.js in the drive folder -> <n>.out
    def js(self, code: str, timeout: float = 30):
        name = f"{time.time_ns()}"
        (self.drive / f"{name}.js").write_text(code, encoding="utf-8")
        out = self.drive / f"{name}.out"
        end = time.time() + timeout
        while time.time() < end:
            if out.exists():
                time.sleep(0.05)
                try:
                    r = json.loads(out.read_text(encoding="utf-8"))
                except ValueError:
                    continue  # still being written
                out.unlink()
                return r["value"]
            time.sleep(0.1)
        raise TimeoutError(code[:80])

    def ajs(self, body: str, timeout: float = 60):
        """Run an async JS body (may `await`, should `return`); returns its JSON value."""
        tid = f"t{time.time_ns()}"
        self.js(f"(window.__t=window.__t||{{}}); window.__t.{tid}=undefined; (async()=>{{ {body} }})()"
                f".then(v=>window.__t.{tid}={{ok:true,v:v===undefined?null:v}}, e=>window.__t.{tid}={{ok:false,v:String(e&&e.stack||e)}}); 1")
        end = time.time() + timeout
        while time.time() < end:
            r = self.js(f"window.__t.{tid}===undefined ? '__pending' : JSON.stringify(window.__t.{tid})")
            if r is None:  # the evaluation itself came back empty (page busy); ask again
                self.null_polls = getattr(self, "null_polls", 0) + 1
            elif r != "__pending":
                r = json.loads(r)
                if not r["ok"]:
                    raise RuntimeError(r["v"])
                return r["v"]
            time.sleep(0.3)
        raise TimeoutError(body[:80])

    def cleanup(self, keep: bool = False):
        self.kill()
        if not keep:
            shutil.rmtree(self.data, ignore_errors=True)
            shutil.rmtree(self.drive, ignore_errors=True)


def redact(text: str) -> str:
    """No user name in evidence files."""
    home = str(Path.home())
    for h in (home.replace("\\", "\\\\"), home, home.replace("\\", "/")):
        text = re.sub(re.escape(h), "%USERPROFILE%", text, flags=re.I)
    return text


def record(journey: str, ok: bool | None, summary: str, excerpt: str, load: str):
    status = "PASS" if ok else ("SKIP" if ok is None else "FAIL")
    if SLOW_KEYS:
        excerpt += "\n\nkeys held up over 150 ms on their way through Windows: " + ", ".join(f"{time.strftime('%H:%M:%S', time.localtime(t))} {ms:.0f} ms" for t, ms in SLOW_KEYS[-20:])
        SLOW_KEYS.clear()
    RESULTS.append((journey, status, f"{summary} (CPU load {load})"))
    (EVID / f"{journey}.txt").write_text(redact(f"{journey}: {status}\nCPU load: {load}\n{summary}\n\n{excerpt}\n"), encoding="utf-8")
    print(f"{status} {journey}: {summary}", flush=True)


def log_lines(inst: Instance, pattern: str, since: int = 0, n: int = 40) -> str:
    lines = [l for l in inst.log()[since:].splitlines() if re.search(pattern, l)]
    return "\n".join(lines[-n:])


def tray_icon_exists(inst: Instance) -> bool:
    class NII(ctypes.Structure):
        _fields_ = [("cbSize", wintypes.DWORD), ("hWnd", wintypes.HWND), ("uID", wintypes.UINT),
                    ("guidItem", ctypes.c_byte * 16)]
    for h, t, _, _ in windows_of(inst.pids()):
        if t == "Yappr":
            cls = ctypes.create_unicode_buffer(64)
            user32.GetClassNameW(h, cls, 64)
            if cls.value != "YapprUi":
                continue
            n = NII(cbSize=ctypes.sizeof(NII), hWnd=h, uID=1)
            r = wintypes.RECT()
            hr = shell32.Shell_NotifyIconGetRect(ctypes.byref(n), ctypes.byref(r))
            if hr == 0:
                return True
    return False


def bar_pixels(inst: Instance):
    from PIL import ImageGrab
    b = inst.bar()
    if not b:
        return None
    _, r, _ = b
    img = ImageGrab.grab(bbox=r, all_screens=True)
    return np.asarray(img.convert("L"), dtype=np.int16)


def differs(a, b) -> float:
    if a is None or b is None:
        return -1
    if a.shape != b.shape:
        return 99.0  # the bar changed size
    return float(np.mean(np.abs(a - b)))


# ----------------------------------------------------------------------------- journeys
def j_dictation():
    """a hold-to-dictate, b hands-free, c paste last (live and after restart), i bar + tray."""
    load = cpu_load()
    inst = Instance("dictation", mic="dictation.wav")
    if not inst.launch():
        record("a_hold_dictate", False, "app never logged 'Yappr started'", inst.log()[-3000:], load)
        inst.cleanup(keep=True)
        return
    time.sleep(3)
    # --- i: bar + tray at idle
    bar = inst.bar()
    tray = tray_icon_exists(inst)
    idle_px = bar_pixels(inst)
    # --- a: hold
    m0 = inst.mark()
    t = Target("hold")
    if not t.focused:
        record("a_hold_dictate", None, "test target never got focus (not a product failure)", "", load)
    else:
        fg = [user32.GetForegroundWindow() == t.hwnd]  # was our window in front: before, just after release, at the end
        inst.press_chord_down()
        time.sleep(2.0)
        listen_px = bar_pixels(inst)
        time.sleep(17.705 + 0.5 - 2.0)
        inst.press_chord_up()
        t_stop = time.time()
        fg.append(user32.GetForegroundWindow() == t.hwnd)
        time.sleep(0.4)
        proc_px = bar_pixels(inst)
        txt = t.wait_text(lambda s: len(s) > 20, 60)
        lat = time.time() - t_stop
        fg.append(user32.GetForegroundWindow() == t.hwnd)
        m = inst.wait_log(r"dictation [\d.]+s audio -> ready in", 30, since=m0)
        time.sleep(1.5)
        h = inst.history()
        ok = bool(txt) and "Jonathan" in txt and bool(h) and h[-1].get("pasted") is True and m is not None
        record("a_hold_dictate", ok,
               f"pasted {len(txt)} chars (~{lat:.0f}s after release); history pasted={h[-1].get('pasted') if h else None}; log line={'yes' if m else 'no'}; test window in front before/release/end={fg}",
               f"TARGET TEXT: {txt}\n\nHISTORY LAST: {json.dumps(h[-1]) if h else None}\n\nLOG:\n" +
               log_lines(inst, r"hotkey|dictation|STT model|error|ERROR|WARN", m0), load)
        time.sleep(2)
        idle2_px = bar_pixels(inst)
        bar_ok = bar is not None and bar[2] and tray and differs(idle_px, listen_px) > 0.5 and differs(listen_px, idle2_px) > 0.5
        record("i_bar_tray", bar_ok,
               f"bar window={'visible' if bar and bar[2] else bar}; tray icon={tray}; mean pixel change idle->listening "
               f"{differs(idle_px, listen_px):.2f}, listening->processing {differs(listen_px, proc_px):.2f}, listening->idle-after {differs(listen_px, idle2_px):.2f}, idle->idle-after {differs(idle_px, idle2_px):.2f}",
               f"bar: {bar}\nwindows of app: {windows_of(inst.pids())}", load)
    t.close()

    # --- b: hands-free
    load = cpu_load()
    m0 = inst.mark()
    n_hist = len(inst.history())
    t = Target("hf")
    if not t.focused:
        record("b_handsfree", None, "test target never got focus", "", load)
    else:
        front = [user32.GetForegroundWindow() == t.hwnd]
        inst.press_chord_down()
        time.sleep(0.4)
        key(VK["SPACE"]); key(VK["SPACE"], True)
        time.sleep(0.1)
        front.append(user32.GetForegroundWindow() == t.hwnd)
        inst.press_chord_up()
        time.sleep(17.705 + 0.6)
        front.append(user32.GetForegroundWindow() == t.hwnd)
        other = in_front()
        inst.press_chord_down(); t_stop = time.time(); time.sleep(0.1); inst.press_chord_up()
        m = inst.wait_log(r"dictation [\d.]+s audio -> ready in", 240, since=m0)
        txt = t.wait_text(lambda s: len(s) > 20, 15)
        time.sleep(1.5)
        h = inst.history()
        ok = "Jonathan" in txt and len(h) == n_hist + 1 and h[-1].get("pasted") is True and " " not in txt[:1]
        record("b_handsfree", ok,
               f"pasted {len(txt)} chars ~{time.time() - t_stop:.0f}s after stop; new history rows={len(h) - n_hist}; "
               f"space leaked into target={txt.startswith(' ')}; test window in front before/started/stopping={front} (at the stop: {other})",
               f"TARGET TEXT: {txt!r}\n\nLOG:\n" + log_lines(inst, r"hotkey|dictation|error|ERROR|WARN", m0), load)
    t.close()

    # --- c: paste last (live)
    load = cpu_load()
    last = (inst.history() or [{}])[-1].get("text", "")
    m0 = inst.mark()
    t = Target("pl")
    txt = ""
    if t.focused:
        chord(VK["LALT"], VK["LSHIFT"], VK["Z"])
        txt = t.wait_text(lambda s: bool(s), 30)
    t.close()
    live_ok = bool(last) and txt.strip() == last.strip()
    # after a restart (last text comes from history.jsonl)
    inst.kill()
    time.sleep(2)
    inst.mark()
    relaunched = inst.launch()
    time.sleep(3)
    t = Target("pl2")
    txt2 = ""
    if t.focused and relaunched:
        chord(VK["LALT"], VK["LSHIFT"], VK["Z"])
        txt2 = t.wait_text(lambda s: bool(s), 30)
    t.close()
    restart_ok = bool(last) and txt2.strip() == last.strip()
    record("c_paste_last", live_ok and restart_ok,
           f"live paste-last matches last dictation={live_ok}; after restart={restart_ok}; literal Z typed={txt.lower().startswith('z') or txt2.lower().startswith('z')}",
           f"LAST: {last!r}\nLIVE: {txt!r}\nAFTER RESTART: {txt2!r}\n\nLOG:\n" + log_lines(inst, r"hotkey|error|ERROR|WARN|started"), load)
    keep = os.environ.get("YAPPR_E2E_KEEP") == "1"
    shutil.copy(inst.data / "history.jsonl", E2E_ROOT / "seed-history.jsonl") if (inst.data / "history.jsonl").exists() else None
    inst.cleanup(keep=keep)


def j_cancel_b2b():
    """c cancel (short tap, chord+other key) and d back-to-back with a non-text clipboard item."""
    load = cpu_load()
    inst = Instance("b2b", mic="short.wav")
    if not inst.launch():
        record("c_cancel", False, "no 'Yappr started'", inst.log()[-2000:], load)
        inst.cleanup(keep=True)
        return
    time.sleep(4)
    # --- cancel
    m0 = inst.mark()
    t = Target("cancel")
    if t.focused:
        # 1. a short tap (< 0.3 s) cancels
        taps = []
        for _ in range(10):  # on a busy machine a tap can come out longer than 0.3 s, which is a dictation, not a tap
            if sum(x < 0.25 for x in taps) == 3:
                break
            a, b = inst.chord_vks
            key(a); key(b); t1 = time.perf_counter(); time.sleep(0.05); key(b, True); t2 = time.perf_counter(); key(a, True)
            taps.append(round(t2 - t1, 3))
            time.sleep(1.5)
        # 2. chord held + another key: a Windows shortcut, not dictation
        inst.press_chord_down(); time.sleep(1.5)
        key(VK["K"]); key(VK["K"], True); time.sleep(1.0)
        inst.press_chord_up()
        time.sleep(25)
        txt = t.text()
        cancels = len(re.findall(r"hotkey cancel", inst.log()[m0:]))
        short, unsure = sum(x < 0.25 for x in taps), sum(0.25 <= x < 0.35 for x in taps)
        ok = short == 3 and not inst.history() and short + 1 <= cancels <= short + 1 + unsure and not re.search(r"dictation [\d.]+s audio", inst.log()[m0:]) and "Maria" not in txt
        record("c_cancel", ok, f"taps held {taps}s (sender side; the {short} under 0.3 s must cancel) + 1 chord+K; cancel events={cancels} (want {short + 1}); history rows={len(inst.history())}; target text={txt!r}",
               "Python has no Esc-to-cancel (baseline yappr/hotkeys.py has no VK_ESCAPE); cancel = tap <0.3 s or chord+other key.\n\nLOG:\n"
               + log_lines(inst, r"hotkey|dictation|error|ERROR|WARN", m0), load)
    else:
        record("c_cancel", None, "test target never got focus", "", load)
    t.close()

    # --- back to back + non-text clipboard item
    load = cpu_load()
    saved = winkeys.snapshot_clipboard(budget_s=2.0)  # put the machine's clipboard back afterwards
    fmt = winkeys.user32.RegisterClipboardFormatW("Yappr Test Binary")
    marker = b"not text, should survive" * 4
    assert winkeys._open_clipboard()
    winkeys.user32.EmptyClipboard()
    hmem = winkeys.kernel32.GlobalAlloc(winkeys.GMEM_MOVEABLE, len(marker))
    p = winkeys.kernel32.GlobalLock(hmem)
    ctypes.memmove(p, marker, len(marker))
    winkeys.kernel32.GlobalUnlock(hmem)
    winkeys.user32.SetClipboardData(fmt, hmem)
    winkeys.user32.CloseClipboard()
    m0 = inst.mark()
    t = Target("b2b")
    if t.focused:
        for _ in range(2):
            inst.press_chord_down()
            time.sleep(4.5 + 0.4)
            inst.press_chord_up()
            time.sleep(0.15)
        txt = t.wait_text(lambda s: s.count("Maria") >= 2, 240)
        time.sleep(3)
        snap = dict(winkeys.snapshot_clipboard(budget_s=2.0) or [])
        restored = snap.get(fmt, b"")[:len(marker)] == marker
        h = inst.history()
        ok = txt.count("Maria") == 2 and restored and len(h) == 2 and all(x.get("pasted") for x in h)
        record("d_back_to_back", ok,
               f"dictations pasted {txt.count('Maria')}/2; non-text clipboard item restored={restored}; history rows={len(h)} pasted={[x.get('pasted') for x in h]}",
               f"TARGET TEXT: {txt!r}\nclipboard formats after: {sorted(snap)}\n\nLOG:\n" + log_lines(inst, r"hotkey|dictation|clipboard|paste|error|ERROR|WARN", m0), load)
    else:
        record("d_back_to_back", None, "test target never got focus", "", load)
    t.close()
    if saved:
        winkeys.restore_clipboard(saved)
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")


class Loopback:
    def __init__(self):
        import threading

        import pyaudiowpatch as pa
        self.pa = pa.PyAudio()
        wasapi = self.pa.get_host_api_info_by_type(pa.paWASAPI)
        spk = self.pa.get_device_info_by_index(wasapi["defaultOutputDevice"])
        if not spk.get("isLoopbackDevice"):
            spk = next(lb for lb in self.pa.get_loopback_device_info_generator() if spk["name"] in lb["name"])
        self.rate, ch = int(spk["defaultSampleRate"]), int(spk["maxInputChannels"])
        self.blocks: list[tuple[float, float]] = []
        self.lock = threading.Lock()

        def cb(data, frames, t, status):
            x = np.frombuffer(data, dtype=np.float32)
            with self.lock:
                self.blocks.append((time.time(), float(np.sqrt(np.mean(x * x))) if len(x) else 0.0))
            return (None, pa.paContinue)
        self.s = self.pa.open(format=pa.paFloat32, channels=ch, rate=self.rate, input=True, input_device_index=spk["index"],
                              frames_per_buffer=int(self.rate * 0.01), stream_callback=cb)
        self.s.start_stream()

    def loud(self, t0: float, t1: float, th: float = 0.002) -> float:
        with self.lock:
            b = [r for t, r in self.blocks if t0 <= t <= t1]
        return sum(1 for r in b if r > th) / max(1, len(b))

    def close(self):
        self.s.stop_stream(); self.s.close(); self.pa.terminate()


READ_TEXT = ("Yappr read-aloud test. The quick brown fox jumps over the lazy dog near the river bank. "
             "Every morning the baker opens the shop at six and sells fresh bread to the neighbours. "
             "The library on Elm Street has a new reading room with tall windows and quiet corners. "
             "On weekends the market fills with farmers selling apples, pears, honey and cheese. "
             "This paragraph is long on purpose, so there is time to pause, resume, change speed and stop. "
             "The train to the coast leaves at nine and arrives a little after noon, if the weather holds. ") * 2


def j_read():
    """e: read aloud, pause/resume, faster/slower, stop, clipboard restore, dictation interrupts playback.
    Uses chord alt+shift: with ctrl+alt as the dictation chord, Ctrl+Alt+X would start a dictation instead."""
    load = cpu_load()
    inst = Instance("read", mic="short.wav", chord_name="alt+shift", extra_env={"YAPPR_DEBUG": "1"})
    if not inst.launch():
        record("e_read_aloud", False, "no 'Yappr started'", inst.log()[-2000:], load)
        inst.cleanup(keep=True)
        return
    inst.wait_log(r"voice model loaded in", 240)
    txtfile = E2E_ROOT / "read_text.txt"
    txtfile.write_text(READ_TEXT, encoding="utf-8")
    tp = subprocess.Popen([PY, str(HERE / "read_target.py"), "Yappr read target", str(txtfile)])
    MY_PIDS.add(tp.pid)
    hwnd = 0
    for _ in range(200):
        time.sleep(0.05)
        for h, t, _, vis in windows_of(tree(tp.pid)):
            if t == "Yappr read target" and vis:
                hwnd = h
        if hwnd:
            break
    time.sleep(0.5)
    saved = winkeys.snapshot_clipboard(budget_s=2.0)
    sentinel = f"clipboard sentinel {time.time():.0f}"
    winkeys.set_clipboard_text(sentinel, private=False)
    lb = None
    try:
        lb = Loopback()
    except Exception as e:  # noqa: BLE001
        print("no loopback:", e)
    res = {}
    m0 = inst.mark()
    speed0 = json.loads((inst.data / "settings.json").read_text()).get("read_speed", 1.3)  # default 1.3
    if not focus(hwnd):
        record("e_read_aloud", None, "read target never got focus", "", load)
    else:
        cmd = Path(str(txtfile) + ".cmd")
        cmd.write_text("select")
        for _ in range(60):
            if not cmd.exists():
                break
            time.sleep(0.05)
        time.sleep(0.2)
        res["in_front"] = in_front()
        t0 = time.time()
        chord(VK["LCTRL"], VK["LALT"], VK["X"])
        sel = inst.wait_log(r"read: (\d+) chars selected", 30, since=m0)
        res["selected_chars"] = int(sel.group(1)) if sel else None
        time.sleep(1.5)
        res["clipboard_restored_after_capture"] = winkeys.get_clipboard_text() == sentinel
        time.sleep(8)
        res["sound_while_reading"] = lb.loud(t0, time.time()) if lb else None
        # pause / resume
        chord(VK["LCTRL"], VK["LALT"], VK["P"])
        tpz = time.time(); time.sleep(3)
        res["sound_while_paused"] = lb.loud(tpz + 0.5, time.time()) if lb else None
        chord(VK["LCTRL"], VK["LALT"], VK["P"])
        tr = time.time(); time.sleep(3)
        res["sound_after_resume"] = lb.loud(tr, time.time()) if lb else None
        # faster x3, slower x1
        for _ in range(3):
            chord(VK["LCTRL"], VK["LALT"], VK["OEM6"], hold=0.04); time.sleep(0.3)
        chord(VK["LCTRL"], VK["LALT"], VK["OEM4"], hold=0.04); time.sleep(1.0)
        res["read_speed_saved"] = json.loads((inst.data / "settings.json").read_text()).get("read_speed")
        res["read_speed_before"] = speed0
        ts = time.time(); time.sleep(5)
        res["sound_after_speed_change"] = lb.loud(ts, time.time()) if lb else None
        # stop with X again
        chord(VK["LCTRL"], VK["LALT"], VK["X"])
        tst = time.time(); time.sleep(3)
        res["sound_after_stop"] = lb.loud(tst + 0.8, time.time()) if lb else None
        res["read_stats_line"] = bool(inst.wait_log(r"read \S+ at [\d.]+x: \d+ chars, \d+ chunks, first audio", 20, since=m0))
        res["clipboard_after_stop"] = winkeys.get_clipboard_text() == sentinel
        res["typed_into_target"] = False  # checked below via dictation paste only
        # dictation interrupts playback
        m1 = inst.mark()
        (Path(str(txtfile) + ".cmd")).write_text("select")
        time.sleep(0.5)
        focus(hwnd)
        chord(VK["LCTRL"], VK["LALT"], VK["X"])
        inst.wait_log(r"read: \d+ chars selected", 30, since=m1)
        time.sleep(5)
        playing = lb.loud(time.time() - 3, time.time()) if lb else None
        inst.press_chord_down(); tdi = time.time(); time.sleep(1.0)
        res["sound_during_dictation"] = lb.loud(tdi + 0.6, time.time()) if lb else None
        time.sleep(1.5)
        inst.press_chord_up()
        time.sleep(3)
        res["playing_before_dictation"] = playing
        res["sound_after_dictation_start_and_release"] = lb.loud(tdi + 0.6, time.time()) if lb else None
        res["read_stats_after_interrupt"] = bool(inst.wait_log(r"read \S+ at [\d.]+x", 20, since=m1))
        time.sleep(15)  # let the short dictation finish before teardown
        L = res
        ok = (bool(L["selected_chars"]) and L["clipboard_restored_after_capture"] and L["clipboard_after_stop"] and L["read_stats_line"]
              and L["read_speed_saved"] is not None and speed0 is not None and abs(L["read_speed_saved"] - (speed0 if speed0 else 1.3) - 0.2) < 1e-6
              and L["read_stats_after_interrupt"])
        if lb:
            ok = ok and L["sound_while_reading"] > 0.2 and L["sound_while_paused"] < 0.05 and L["sound_after_resume"] > 0.2 \
                and L["sound_after_stop"] < 0.05 and (L["sound_after_dictation_start_and_release"] or 0) < 0.1
        record("e_read_aloud", ok, json.dumps(res),
               "fractions are the share of 10 ms speaker-loopback blocks above RMS 0.002 (other apps can add sound)\n"
               "chord for dictation here: alt+shift (Ctrl+Alt+X is the read key, so ctrl+alt can't be the dictation chord)\n\nLOG:\n"
               + log_lines(inst, r"hotkey|read|voice|Speed|toast|error|ERROR|WARN", m0), load)
    if lb:
        lb.close()
    kill_tree(tp.pid)
    if saved:
        winkeys.restore_clipboard(saved)
    txtfile.unlink(missing_ok=True)
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")


def make_fake_meeting() -> Path:
    d = E2E_ROOT / "fake-meeting"
    if (d / "mic.wav").exists() and (d / "sys.wav").exists():
        return d
    d.mkdir(parents=True, exist_ok=True)
    x, sr = sf.read(str(DATA / "meeting.wav"), dtype="float32")
    half = len(x) // 2
    mic = np.concatenate([x[:half], np.zeros(len(x) - half, np.float32)])
    sysa = np.concatenate([np.zeros(half, np.float32), x[half:]])
    sf.write(str(d / "mic.wav"), mic, sr, subtype="PCM_16")
    sf.write(str(d / "sys.wav"), sysa, sr, subtype="PCM_16")
    return d


def meeting_dirs(inst: Instance) -> list[Path]:
    return sorted(p for p in inst.meetings.glob("*") if p.is_dir()) if inst.meetings.exists() else []


def j_window_meeting():
    """f window pages + settings + dictionary, g meeting from the window, j single instance."""
    load = cpu_load()
    fake = make_fake_meeting()
    inst = Instance("window", mic="short.wav", extra_env={"YAPPR_TEST_OPEN_WINDOW": "today", "YAPPR_FAKE_MEETING": str(fake),
                                                           "YAPPR_FAKE_MEETING_SPEED": "4"})
    seed = E2E_ROOT / "seed-history.jsonl"
    if seed.exists():
        shutil.copy(seed, inst.data / "history.jsonl")
    if not inst.launch():
        record("f_window", False, "no 'Yappr started'", inst.log()[-2000:], load)
        inst.cleanup(keep=True)
        return
    opened = inst.wait_log(r"window opened \(today\)", 60)
    notes = []
    try:
        for _ in range(60):
            try:
                if inst.js("document.readyState + '|' + (document.querySelector('#main h1')||{}).textContent", 10).startswith("complete|"):
                    break
            except TimeoutError:
                pass
            time.sleep(1)

        # ---- j: single instance (while the first one runs)
        m0 = inst.mark()
        second = subprocess.Popen([str(EXE)], env=inst.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, creationflags=0x00000008 | 0x00000200)
        MY_PIDS.add(second.pid)
        try:
            rc = second.wait(60)
        except subprocess.TimeoutExpired:
            rc = None
            second.kill()
        time.sleep(1)
        ok_j = rc == 0 and inst.alive() and "already running" in inst.log()[m0:]
        record("j_single_instance", ok_j, f"second launch exit code={rc}; first still alive={inst.alive()}; "
               f"'already running' logged={'already running' in inst.log()[m0:]}",
               "LOG:\n" + log_lines(inst, r"already running|Yappr started|error|ERROR", m0), load)

        # ---- f: every page
        load = cpu_load()
        pages = {}

        async_page = lambda call: inst.ajs(f"await {call}; await new Promise(r=>setTimeout(r,800)); "
                                           "const m=document.querySelector('#main'); return m.innerText.slice(0,300);")
        pages["today"] = async_page("go('today')")
        pages["meetings"] = async_page("go('notes',{mode:'meetings'})")
        pages["dictations"] = async_page("go('notes',{mode:'dictations'})")
        pages["dictionary(words)"] = async_page("go('words')")
        pages["settings"] = async_page("go('settings')")
        pages["usage"] = inst.ajs("await go('settings'); await new Promise(r=>setTimeout(r,500)); "
                                  "return [...document.querySelectorAll('.set')].map(s=>s.textContent).find(t=>/What it's cost/.test(t))||'(no usage row)';")
        pages["welcome"] = inst.ajs("await showWelcome(1); await new Promise(r=>setTimeout(r,500)); const t=document.querySelector('#welcome').innerText.slice(0,200); hideWelcome(); return t;")
        bad_pages = [k for k, v in pages.items() if not v or "Something went wrong" in v]

        # settings: save good values
        before = json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))
        r_good = inst.ajs("await go('settings'); await new Promise(r=>setTimeout(r,500));"
                          "const set=(k,v)=>{const el=document.querySelector(`[data-k=\"${k}\"]`); el.value=v; el.dispatchEvent(new Event('change'));};"
                          "set('retention_days','120'); await new Promise(r=>setTimeout(r,1200)); set('llm_summary_model','fake-summary');"
                          "await new Promise(r=>setTimeout(r,1200)); return document.querySelector('#toast').textContent;")
        after = json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))
        good_ok = after.get("retention_days") == 120 and after.get("llm_summary_model") == "fake-summary"
        # bad values: a non-local http URL (server rejects) and a negative number (page rejects)
        r_bad = inst.ajs("const set=(k,v)=>{const el=document.querySelector(`[data-k=\"${k}\"]`); el.value=v; el.dispatchEvent(new Event('change')); return el;};"
                         "const a=set('llm_base_url','http://evil.example.com/v1'); await new Promise(r=>setTimeout(r,1500));"
                         "const m1=a.closest('.set').querySelector('.msg').textContent;"
                         "const b=set('retention_days','-5'); await new Promise(r=>setTimeout(r,800));"
                         "const m2=b.closest('.set').querySelector('.msg').textContent; return [m1,m2];")
        after_bad = json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))
        # direct API call with a bad value, to see the server's own message
        r_api = inst.ajs("return await api('save_settings', {retention_days: 'abc'});")
        after_api = json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))
        bad_ok = ("Nothing was saved" in (r_bad[0] or "")) and bool(r_bad[1]) and after_bad.get("llm_base_url") == before.get("llm_base_url") \
            and after_bad.get("retention_days") == 120 and isinstance(r_api, dict) and not r_api.get("ok") and after_api == after_bad

        # dictionary: add then remove through the form and the Remove button
        r_add = inst.ajs("await go('words'); await new Promise(r=>setTimeout(r,500));"
                         "document.querySelector('#ww').value='Zorblax'; document.querySelector('#wa').value='zor blacks, sore blax';"
                         "document.querySelector('#wf').requestSubmit(); await new Promise(r=>setTimeout(r,1500));"
                         "return document.querySelector('#wl').innerText;")
        dict_after_add = (inst.data / "dictionary.json").read_text(encoding="utf-8") if (inst.data / "dictionary.json").exists() else ""
        r_rm = inst.ajs("const b=document.querySelector('[data-del=\"Zorblax\"]'); if(!b) return 'no remove button'; b.click();"
                        "await new Promise(r=>setTimeout(r,1500)); return document.querySelector('#wl').innerText;")
        dict_after_rm = (inst.data / "dictionary.json").read_text(encoding="utf-8") if (inst.data / "dictionary.json").exists() else ""
        dict_ok = "Zorblax" in dict_after_add and "zor blacks" in dict_after_add and "Zorblax" not in dict_after_rm

        page_errors = log_lines(inst, r"window page:")
        f_ok = opened is not None and not bad_pages and good_ok and bad_ok and dict_ok and not page_errors
        record("f_window", f_ok,
               f"opened={'yes' if opened else 'no'}; pages failing={bad_pages}; settings saved={good_ok}; bad setting rejected={bad_ok}; "
               f"dictionary add/remove={dict_ok}; page JS errors={'yes' if page_errors else 'none'}",
               "PAGES:\n" + "\n".join(f"--- {k}: {v!r}" for k, v in pages.items())
               + f"\n\nGOOD SAVE toast={r_good!r}; settings.json retention_days={after.get('retention_days')} llm_summary_model={after.get('llm_summary_model')!r}"
               + f"\nBAD SAVE messages={r_bad!r}; base_url after={after_bad.get('llm_base_url')!r}; retention after={after_bad.get('retention_days')}"
               + f"\nAPI save_settings(retention_days='abc') -> {r_api!r}"
               + f"\nDICT after add: {dict_after_add}\nlist: {r_add!r}\nDICT after remove: {dict_after_rm}\nlist: {r_rm!r}"
               + "\n\nLOG:\n" + log_lines(inst, r"window|error|ERROR|WARN"), load)

        # ---- g: meeting started and stopped from the window
        load = cpu_load()
        m0 = inst.mark()
        llm_log = E2E_ROOT / "fake_llm.jsonl"
        n_llm = len(llm_log.read_text(encoding="utf-8").splitlines()) if llm_log.exists() else 0
        inst.ajs("await go('today'); await new Promise(r=>setTimeout(r,500)); document.querySelector('#mt').click(); return 1;")
        time.sleep(4)
        dirs = meeting_dirs(inst)
        state_mid = (dirs[-1] / "state.json").read_text(encoding="utf-8") if dirs and (dirs[-1] / "state.json").exists() else ""
        active_mid = inst.ajs("return (await api('state')).meeting_active;")
        time.sleep(76.1 / 4 + 4)  # the whole clip at 4x
        inst.ajs("await go('today'); await new Promise(r=>setTimeout(r,500)); document.querySelector('#mt').click(); return 1;")
        md = None
        end = time.time() + 600
        while time.time() < end:
            dirs = meeting_dirs(inst)
            if dirs:
                try:
                    st = json.loads((dirs[-1] / "state.json").read_text(encoding="utf-8"))
                    if st.get("finished") is True:
                        md = dirs[-1]
                        break
                except Exception:  # noqa: BLE001
                    pass
            time.sleep(2)
        files = sorted(p.name for p in md.iterdir()) if md else []
        tr = (md / "transcript.md").read_text(encoding="utf-8") if md and (md / "transcript.md").exists() else ""
        sm = (md / "summary.md").read_text(encoding="utf-8") if md and (md / "summary.md").exists() else ""
        stj = (md / "state.json").read_text(encoding="utf-8") if md else (dirs[-1] / "state.json").read_text(encoding="utf-8") if dirs else ""
        llm_new = llm_log.read_text(encoding="utf-8").splitlines()[n_llm:] if llm_log.exists() else []
        g_ok = bool(md) and "Henderson" in tr and "Others" in tr and bool(sm) and "fake summary" in sm and active_mid is True
        record("g_meeting", g_ok,
               f"meeting folder finished={bool(md)}; files={files}; transcript has speech={'Henderson' in tr}; both speakers={('Me' in tr) and ('Others' in tr)}; "
               f"summary.md from fake LLM={'fake summary' in sm}; meeting_active while recording={active_mid}; LLM calls={len(llm_new)}",
               f"STATE mid: {state_mid}\nSTATE end: {stj}\n\nTRANSCRIPT (first 1500):\n{tr[:1500]}\n\nSUMMARY:\n{sm[:800]}\n\nLLM requests: {[json.loads(l).get('path') for l in llm_new]}\n\nLOG:\n"
               + log_lines(inst, r"meeting|summary|chunk|error|ERROR|WARN", m0), load)
        if md:
            # a meeting page now that one exists
            r = inst.ajs(f"await go('notes',{{mode:'meetings', id:{json.dumps(md.name)}}}); await new Promise(r=>setTimeout(r,1000)); return document.querySelector('#reader').innerText.slice(0,400);")
            notes.append(f"meeting page: {r!r}")
            with open(EVID / "f_window.txt", "a", encoding="utf-8") as f:
                f.write(f"\n--- a meeting (after g): {r!r}\n")
            if "Something went wrong" in r or not r:
                RESULTS.append(("f_window(meeting page)", "FAIL", f"meeting page: {r[:200]!r}"))
    except Exception as e:  # noqa: BLE001
        import traceback
        record("f_window_or_g_meeting_harness", False, f"harness error: {e}", traceback.format_exc() + "\n\nLOG:\n" + inst.log()[-3000:], load)
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")


def j_first_run():
    """h: no .onboarded -> welcome opens; finishing the welcome writes .onboarded."""
    load = cpu_load()
    inst = Instance("firstrun", mic="short.wav", onboarded=False)
    if not inst.launch():
        record("h_first_run", False, "no 'Yappr started'", inst.log()[-2000:], load)
        inst.cleanup(keep=True)
        return
    opened = inst.wait_log(r"window opened \(welcome\)", 60)
    res = {}
    try:
        for _ in range(60):
            try:
                if inst.js("document.readyState") == "complete":
                    break
            except TimeoutError:
                pass
            time.sleep(1)
        time.sleep(2)
        res["step1"] = inst.js("(document.querySelector('#welcome')||{}).hidden === false ? document.querySelector('#welcome').innerText.slice(0,160) : 'welcome hidden'")
        res["onboarded_before"] = (inst.data / ".onboarded").exists()
        res["step2"] = inst.ajs("document.querySelector('#skip1').click(); await new Promise(r=>setTimeout(r,1500)); return document.querySelector('#welcome').innerText.slice(0,120);")
        res["step3"] = inst.ajs("document.querySelector('#skip2').click(); await new Promise(r=>setTimeout(r,1500)); return document.querySelector('#welcome').innerText.slice(0,120);")
        res["after_done"] = inst.ajs("document.querySelector('#done').click(); await new Promise(r=>setTimeout(r,2000)); return [document.querySelector('#welcome').hidden, document.querySelector('#main').innerText.slice(0,100)];")
        res["onboarded_after"] = (inst.data / ".onboarded").exists()
        ok = opened is not None and "Step 1" in res["step1"] and not res["onboarded_before"] and res["onboarded_after"] and res["after_done"][0] is True
        record("h_first_run", ok, f"welcome opened={'yes' if opened else 'no'}; .onboarded before={res['onboarded_before']} after={res['onboarded_after']}",
               json.dumps(res, indent=1) + "\n\nLOG:\n" + log_lines(inst, r"window|onboard|error|ERROR|WARN"), load)
    except Exception as e:  # noqa: BLE001
        import traceback
        record("h_first_run", False, f"harness error: {e}", traceback.format_exc() + json.dumps(res) + "\nLOG:\n" + inst.log()[-2000:], load)
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")


def j_recovery():
    """k: kill the exe mid-meeting, relaunch the same profile, check housekeeping finishes the meeting."""
    load = cpu_load()
    fake = make_fake_meeting()
    inst = Instance("recovery", mic="short.wav", extra_env={"YAPPR_TEST_OPEN_WINDOW": "today", "YAPPR_FAKE_MEETING": str(fake),
                                                             "YAPPR_FAKE_MEETING_SPEED": "2"})
    if not inst.launch():
        record("k_recovery", False, "no 'Yappr started'", inst.log()[-2000:], load)
        inst.cleanup(keep=True)
        return
    inst.wait_log(r"window opened \(today\)", 60)
    try:
        for _ in range(60):
            try:
                if inst.js("document.readyState") == "complete":
                    break
            except TimeoutError:
                pass
            time.sleep(1)
        time.sleep(2)
        inst.ajs("await api('toggle_meeting'); return 1;")
        time.sleep(20)  # ~40 s of the call at 2x
        dirs = meeting_dirs(inst)
        md = dirs[-1] if dirs else None
        before = {"files": sorted(str(p.relative_to(md)) for p in md.rglob("*")) if md else [],
                  "state": (md / "state.json").read_text(encoding="utf-8") if md and (md / "state.json").exists() else None}
        inst.kill()  # the crash
        time.sleep(2)
        m0 = inst.mark()
        env = dict(inst.env)
        env.pop("YAPPR_TEST_OPEN_WINDOW", None)
        inst.env = env
        inst.launch()
        rec = inst.wait_log(r"recovering meeting", 60, since=m0)
        st = {}
        end = time.time() + 600
        while md and time.time() < end:
            try:
                st = json.loads((md / "state.json").read_text(encoding="utf-8"))
                if st.get("finished") is True:
                    break
            except Exception:  # noqa: BLE001
                pass
            time.sleep(2)
        time.sleep(2)
        tr = (md / "transcript.md").read_text(encoding="utf-8") if md and (md / "transcript.md").exists() else ""
        sm = (md / "summary.md").read_text(encoding="utf-8") if md and (md / "summary.md").exists() else ""
        after_files = sorted(str(p.relative_to(md)) for p in md.rglob("*")) if md else []
        ok = bool(md) and rec is not None and st.get("finished") is True and "recovered" in tr and bool(sm)
        record("k_recovery", ok,
               f"meeting folder={'yes' if md else 'no'}; 'recovering meeting' logged={rec is not None}; finished after relaunch={st.get('finished')}; "
               f"recovered note in transcript={'recovered' in tr}; summary.md={bool(sm)}",
               f"BEFORE KILL: {json.dumps(before)}\nAFTER: files={after_files}\nstate={json.dumps(st)}\n\nTRANSCRIPT:\n{tr[:1500]}\n\nSUMMARY:\n{sm[:500]}\n\nLOG:\n"
               + log_lines(inst, r"meeting|recover|summary|error|ERROR|WARN"), load)
    except Exception as e:  # noqa: BLE001
        import traceback
        record("k_recovery", False, f"harness error: {e}", traceback.format_exc() + "\nLOG:\n" + inst.log()[-2000:], load)
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")


def explorer_folders() -> list[tuple[int, str]]:
    """(window handle, folder) of each open Explorer window."""
    ps = ("$s=New-Object -ComObject Shell.Application; foreach($w in $s.Windows()){ try { $p=$w.Document.Folder.Self.Path; "
          "if($p){ '{0}|{1}' -f $w.HWND,$p } } catch {} }")
    r = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True, timeout=60)
    return [(int(a), b) for a, _, b in (l.partition("|") for l in r.stdout.splitlines() if "|" in l)]


def j_actions():
    """l: buttons and switches in the window that no other journey presses, each checked by its result."""
    load = cpu_load()
    inst = Instance("actions", mic="short.wav", extra_env={"YAPPR_TEST_OPEN_WINDOW": "today"}, settings={"retention_days": 400})
    now = time.strftime("%Y-%m-%dT%H:%M:%S")
    rows = [{"ts": "2026-01-05T09:00:00", "raw": "old one", "text": "Old one.", "method": "rules", "pasted": True},
            {"ts": now, "raw": "um hello there", "text": "Hello there.", "method": "llm", "pasted": True}]
    (inst.data / "history.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
    md = inst.meetings / f"{time.strftime('%Y-%m-%d %H%M')} Roadmap call"
    md.mkdir(parents=True)
    (md / ".yappr-meeting").write_text(now, encoding="utf-8")
    (md / "transcript.md").write_text("# Roadmap call\n\nToday\n\n[0:00:01] **Me:** we ship on Friday\n\n[0:07:10] **Others:** agreed\n\n", encoding="utf-8")
    (md / "summary.md").write_text("# Roadmap call\n\nToday\n\n## Next steps\n\n- [ ] Ship it\n- [x] Agree a date\n", encoding="utf-8")
    (md / "state.json").write_text('{"finished": true}', encoding="utf-8")
    checks: dict[str, bool] = {}
    seen: list[str] = []

    def check(name: str, ok: bool, got=""):
        checks[name] = bool(ok)
        seen.append(f"{'ok  ' if ok else 'FAIL'} {name}: {got!r}"[:600])

    settings = lambda: json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))
    wait = "const wait=(ms)=>new Promise(r=>setTimeout(r,ms));"
    try:
        if not inst.launch():
            raise RuntimeError("no 'Yappr started'")
        inst.wait_log(r"window opened", 60)
        for _ in range(60):
            try:
                if inst.js("document.readyState + '|' + (document.querySelector('#main h1')||{}).textContent", 10).startswith("complete|"):
                    break
            except TimeoutError:
                pass
            time.sleep(1)

        # today: only today's dictation counts; the meeting shows its minutes and steps
        t = inst.ajs(wait + "await go('today'); await wait(500); return document.querySelector('#main').innerText;")
        check("today counts only today", re.search(r"2\s*\nwords dictated", t) and re.search(r"1\s*\ndictation\b", t), t[:400])
        check("today lists the meeting", "Roadmap call" in t and "2 next steps" in t, t[-300:])
        check("set-up list shown", "Get set up" in t)
        t = inst.ajs(wait + "document.querySelector('#hide-setup').click(); await wait(900); return document.querySelector('#main').innerText;")
        check("set-up list hidden for good", "Get set up" not in t and (inst.data / ".checklist-hidden").exists())

        # meetings: list, transcript, summary again, open folder
        t = inst.ajs(wait + "await go('notes',{mode:'meetings'}); await wait(600); const tr=document.querySelector('#tr'); tr.open=true; await wait(900);"
                     "return [document.querySelector('.list').innerText, document.querySelector('#reader h1').textContent, tr.querySelector('pre').textContent, document.querySelector('#reader').innerText];")
        check("meetings list and reader", "Roadmap call" in t[0] and "7 min" in t[0] and t[1] == "Roadmap call" and "Ship it" in t[3], t[0])
        check("full transcript opens", "we ship on Friday" in t[2], t[2])
        t = inst.ajs(wait + "document.querySelector('#resum').click(); for(let i=0;i<60;i++){await wait(500); const x=document.querySelector('#toast').textContent; if(/Summary updated|Couldn/.test(x)) return x;} return 'no toast';")
        check("write the summary again", t == "Summary updated" and "fake summary" in (md / "summary.md").read_text(encoding="utf-8"), t)
        before = {h for h, _ in explorer_folders()}
        inst.ajs("document.querySelector('#openf').click(); return 1;")
        opened = []
        for _ in range(20):
            time.sleep(1)
            opened = [(h, f) for h, f in explorer_folders() if h not in before and Path(f) == md]
            if opened:
                break
        for h, _ in opened:
            user32.PostMessageW(wintypes.HWND(h), 0x0010, 0, 0)  # close the Explorer window this test opened
        check("Open folder opens the meeting's folder", bool(opened), [Path(f).name for _, f in opened])

        # dictations: newest first, copy
        mine = winkeys.snapshot_clipboard()  # put back afterwards: the clipboard is the desktop user's
        t = inst.ajs(wait + "await go('notes',{mode:'dictations'}); await wait(600); const r=document.querySelector('#reader').innerText; document.querySelector('#copy').click(); await wait(300); return [r, document.querySelector('#toast').textContent];")
        copied = winkeys.get_clipboard_text()
        if mine:
            winkeys.restore_clipboard(mine)
        check("dictation reader, and Copy text copies", "Hello there." in t[0] and "tidied up by your AI helper" in t[0] and t[1] == "Copied" and copied == "Hello there.", [*t, copied])

        # settings
        t = inst.ajs(wait + "await go('settings'); await wait(600); window.__asked=[]; const el=()=>document.querySelector('[data-k=\"retention_days\"]');"
                     "window.confirm=(m)=>{window.__asked.push(m); return false}; el().value='30'; el().dispatchEvent(new Event('change')); await wait(900); const kept=el().value;"
                     "window.confirm=(m)=>{window.__asked.push(m); return true}; el().value='300'; el().dispatchEvent(new Event('change')); await wait(1200); return [window.__asked, kept];")
        check("lowering retention asks first; Cancel restores", len(t[0]) == 2 and t[1] == "400" and settings()["retention_days"] == 300, t)
        t = inst.ajs(wait + "document.querySelector('#test').click(); for(let i=0;i<60;i++){await wait(500); const m=document.querySelector('#testrow .msg').innerText; if(/[✓!]/.test(m)) return m;} return 'no answer';", 60)
        check("Test connection", t.startswith("✓") and "It tidied the test to" in t, t)
        t = inst.ajs(wait + "const p=document.querySelector('#prov'); p.value='claude'; p.dispatchEvent(new Event('change')); await wait(1500); return document.querySelector('[data-k=\"llm_model\"]').value;")
        check("switching AI keeps a model the user chose", settings()["llm_provider"] == "claude" and settings()["llm_model"] == "fake" and t == "fake", t)
        m0 = inst.mark()
        inst.ajs("document.querySelector('#checkupd').click(); return 1;")
        a = inst.wait_log(r"notify: [^\n]*", 90, since=m0)
        check("Check now answers", a is not None, a.group(0) if a else "")
        m0 = inst.mark()
        if not NO_SOUND:
          inst.ajs("const v=document.querySelector('[data-k=\"read_voice\"]'); v.value='bf_emma'; document.querySelector('[data-k=\"read_speed\"]').value='1.6'; document.querySelector('#sample').click(); return 1;")
          a = inst.wait_log(r"read finished[^\n]*", 120, since=m0)
          check("Hear sample plays, and keeps the voice and speed", a is not None and "at 1.6x" in a.group(0) and settings()["read_voice"] == "bf_emma" and settings()["read_speed"] == 1.6,
              a.group(0) if a else "")
        vis = lambda: (inst.bar() or (0, 0, False))[2]
        v0 = vis()
        tog = wait + "const b=document.querySelector('[data-k=\"show_bar\"]'); b.checked=%s; b.dispatchEvent(new Event('change')); await wait(1200); return 1;"
        inst.ajs(tog % "false"); v1 = vis()
        inst.ajs(tog % "true"); v2 = vis()
        check("Show the bar acts at once", (v0, v1, v2) == (True, False, True), (v0, v1, v2))
        t = inst.ajs(wait + "document.querySelector('#rewelcome').click(); await wait(800); const w=document.querySelector('#welcome').innerText; hideWelcome(); return w;")
        check("Show the welcome again", bool(t.strip()), t[:120])

        # the window: one at a time; no browser keys; closing it leaves Yappr running
        wins = [h for h, title, r, vis_ in windows_of(inst.pids()) if title == "Yappr" and vis_]
        check("one window", len(wins) == 1, len(wins))
        inst.js("window.__same='yes'")
        if wins and focus(wins[0]):
            key(0x74); key(0x74, True)  # F5
            time.sleep(2)
        check("F5 doesn't reload the page", inst.js("window.__same||'reloaded'") == "yes")
        n_procs = len(inst.pids())
        for h in wins:
            user32.PostMessageW(wintypes.HWND(h), 0x0010, 0, 0)
        for _ in range(20):
            time.sleep(0.5)
            if len(inst.pids()) == 1:
                break
        check("closing the window ends its processes, Yappr stays", inst.alive() and len(inst.pids()) == 1, (n_procs, len(inst.pids())))
        errs = log_lines(inst, r"window page:|crash in thread")
        check("no page errors or crashes", not errs, errs[:300])
    except Exception as e:  # noqa: BLE001
        import traceback
        check("harness", False, traceback.format_exc()[-500:])
    bad = [k for k, v in checks.items() if not v]
    record("l_actions", not bad, f"{len(checks) - len(bad)}/{len(checks)} window actions work; failing={bad}",
           "\n".join(seen) + "\n\nLOG:\n" + log_lines(inst, r"window|notify|read |error|ERROR|WARN|crash"), load)
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")


def tray_menu(inst: Instance, pick: str | None = None, on_bar: bool = False) -> list[str]:
    """Open the tray icon's menu (or the bar's) as a right-click does; its labels. `pick`: choose that item (else the menu is closed)."""
    ES = ctypes.create_unicode_buffer(64)
    owner = 0
    CB = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    found: dict[str, int] = {}

    def scan(cls: str, title: str | None) -> int:
        found.clear()

        def cb(h, _):
            pid = wintypes.DWORD()
            user32.GetWindowThreadProcessId(wintypes.HWND(h), ctypes.byref(pid))
            if pid.value == inst.p.pid:
                user32.GetClassNameW(wintypes.HWND(h), ES, 64)
                if ES.value == cls:
                    user32.GetWindowTextW(wintypes.HWND(h), ES, 64)
                    if title is None or ES.value == title:
                        found["h"] = h
            return True
        user32.EnumWindows(CB(cb), 0)
        return found.get("h", 0)

    owner = scan("YapprUi", "Yappr")
    if on_bar:
        user32.PostMessageW(wintypes.HWND(inst.bar()[0]), 0x0205, 0, (10 << 16) | 10)  # WM_RBUTTONUP
    else:
        user32.PostMessageW(wintypes.HWND(owner), 0x8000 + 2, 0, 0x7B)  # WM_APP_TRAY, WM_CONTEXTMENU
    pop = 0
    for _ in range(50):
        time.sleep(0.1)
        pop = scan("#32768", None)
        if pop:
            break
    if not pop:
        return []
    user32.SendMessageW.restype = ctypes.c_ssize_t
    user32.GetMenuItemCount.argtypes = [wintypes.HMENU]
    user32.GetMenuStringW.argtypes = [wintypes.HMENU, wintypes.UINT, wintypes.LPWSTR, ctypes.c_int, wintypes.UINT]
    hm = user32.SendMessageW(wintypes.HWND(pop), 0x01E1, 0, 0)  # MN_GETHMENU
    labels, buf = [], ctypes.create_unicode_buffer(128)
    for i in range(user32.GetMenuItemCount(hm)):
        buf.value = ""
        user32.GetMenuStringW(hm, i, buf, 128, 0x400)
        labels.append(buf.value or "-")
    post = lambda vk: user32.PostMessageW(wintypes.HWND(owner), 0x100, vk, 0)
    if pick:
        for l in labels[: labels.index(pick) + 1]:
            if l != "-":
                post(0x28); time.sleep(0.05)  # Down
        post(0x0D)  # Enter
    else:
        post(0x1B)  # Esc
    time.sleep(0.5)
    return labels


def j_app():
    """m: what the app does around a dictation: messages, focus changes, queued dictations, tray, purge, quitting."""
    load = cpu_load()
    silent = E2E_ROOT / "silent.wav"
    sf.write(str(silent), np.zeros(16000 * 5, np.float32), 16000, subtype="PCM_16")
    fake = make_fake_meeting()
    checks: dict[str, bool] = {}
    seen: list[str] = []

    def check(name: str, ok: bool, got=""):
        checks[name] = bool(ok)
        seen.append(f"{'ok  ' if ok else 'FAIL'} {name}: {got!r}"[:600])

    old = {"ts": "2026-01-05T09:00:00+00:00", "raw": "old", "text": "Old.", "method": "rules", "pasted": True}

    def hold(inst: Instance, secs: float):
        inst.press_chord_down(); time.sleep(secs); inst.press_chord_up()

    logs = ""
    # 1. silence, and the purge at startup
    inst = Instance("app1", extra_env={"YAPPR_DEBUG": "1", "YAPPR_FAKE_MIC": str(silent)}, settings={"retention_days": 30})
    (inst.data / "history.jsonl").write_text(json.dumps(old) + "\n", encoding="utf-8")
    (inst.data / "usage.jsonl").write_text(json.dumps({"ts": old["ts"], "usd": 0.1, "in": 1, "out": 1}) + "\n", encoding="utf-8")
    t = None
    try:
        if not inst.launch():
            raise RuntimeError("no 'Yappr started'")
        for _ in range(120):
            if not inst.history():
                break
            time.sleep(0.5)
        check("startup deletes dictations past their keep time", not inst.history())
        check("usage history is kept", "0.1" in (inst.data / "usage.jsonl").read_text(encoding="utf-8"))
        t = Target("app1")
        m0 = inst.mark()
        hold(inst, 2.0)
        a = inst.wait_log(r"toast: Didn't catch that", 120, since=m0)
        check("silence says Didn't catch that and leaves no history", a is not None and not inst.history() and t.text() == "", t.text())
        labels = tray_menu(inst)
        check("tray menu items", labels[:4] == ["Open Yappr", "Take meeting notes", "Paste last dictation", "Hide the bar"], labels)
        tray_menu(inst, "Hide the bar")
        time.sleep(1.5)
        hidden = not (inst.bar() or (0, 0, True))[2]
        labels2 = tray_menu(inst, "Show the bar") if hidden else []
        time.sleep(1.5)
        check("tray hides and shows the bar, and it is saved", hidden and "Show the bar" in labels2 and (inst.bar() or (0, 0, False))[2], labels2)
    except Exception:  # noqa: BLE001
        import traceback
        check("harness 1", False, traceback.format_exc()[-500:])
    if t:
        t.close()
    logs += inst.log()
    inst.cleanup()

    # 2. focus moves away while text is being prepared; two dictations queued into two windows
    # Alt+Shift: with the Ctrl+Alt test chord, Ctrl+Alt+X would be a dictation cut short, not the read key
    inst = Instance("app2", mic="short.wav", chord_name="alt+shift", extra_env={"YAPPR_DEBUG": "1", "YAPPR_FAKE_MEETING": str(fake), "YAPPR_FAKE_MEETING_SPEED": "4"})
    a = b = None
    saved = winkeys.snapshot_clipboard(budget_s=2.0)
    try:
        if not inst.launch():
            raise RuntimeError("no 'Yappr started'")
        time.sleep(4)
        a = Target("appA")
        b = Target("appB")
        for x in (b, a):
            if not focus(x.hwnd):
                raise RuntimeError("the test window didn't get the focus")  # never dictate into someone else's window
        m0 = inst.mark()
        inst.press_chord_down(); time.sleep(2.5)
        if not focus(b.hwnd, tap=False):  # moves away while still talking: a short dictation is ready 0.2 s after letting go
            raise RuntimeError("the second test window didn't get the focus")
        time.sleep(2.4); inst.press_chord_up()
        time.sleep(0.05)
        hold(inst, 4.9)
        inst.wait_log(r"(?s)dictation [\d.]+s audio.*dictation [\d.]+s audio", 240, since=m0)
        time.sleep(2.5)
        h = inst.history()
        check("a dictation never lands in a window it wasn't for", "Maria" not in a.text() and sorted(x.get("pasted") for x in h) == [False, True],
              ([x.get("pasted") for x in h], a.text(), b.text()))
        check("it says how to paste it", "toast: Click where you want the text, then press Alt+Shift+Z" in inst.log()[m0:])
        check("the second goes to its own window, once", b.text().count("Maria") == 1, b.text())
        check("success says how many words", re.search(r"toast: ✓ Pasted \d+ words", inst.log()[m0:]))
        # reading: nothing highlighted, then while dictating
        m0 = inst.mark()
        focus(b.hwnd)
        key(0x23); key(0x23, True)  # End: no selection
        chord(VK["LCTRL"], VK["LALT"], VK["X"])
        check("nothing highlighted says so", inst.wait_log(r"toast: Highlight some text first", 20, since=m0))
        # screen reading stays off unless switched on
        check("the screen isn't read by default", "screen context" not in inst.log())
        # notes: the tray starts them, reading is refused, quitting finishes them first
        m0 = inst.mark()
        tray_menu(inst, "Take meeting notes")
        for _ in range(40):
            time.sleep(0.5)
            if meeting_dirs(inst) and (meeting_dirs(inst)[-1] / "state.json").exists():
                break
        check("the tray offers Stop while taking notes", "Stop meeting notes" in tray_menu(inst))
        chord(VK["LCTRL"], VK["LALT"], VK["X"])
        check("reading is refused during notes", inst.wait_log(r"toast: Not during meeting notes", 20, since=m0))
        time.sleep(12)
        labels = tray_menu(inst, next((l for l in tray_menu(inst) if l.startswith("Quit")), "Quit"))
        try:
            inst.p.wait(400)
        except subprocess.TimeoutExpired:
            pass
        d = meeting_dirs(inst)[-1]
        st = json.loads((d / "state.json").read_text(encoding="utf-8"))
        check("quitting finishes the notes first", inst.p.poll() == 0 and st.get("finished") is True and (d / "summary.md").exists()
              and "toast: Finishing meeting notes" in inst.log(), (inst.p.poll(), st.get("finished"), labels))
        check("no crashes", "crash in thread" not in inst.log())
    except Exception:  # noqa: BLE001
        import traceback
        check("harness 2", False, traceback.format_exc()[-500:])
    if saved:
        winkeys.restore_clipboard(saved)
    for x in (a, b):
        if x:
            x.close()
    logs += "\n======== second instance\n" + inst.log()
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")
    bad = [k for k, v in checks.items() if not v]
    record("m_app", not bad, f"{len(checks) - len(bad)}/{len(checks)} app behaviours work; failing={bad}",
           "\n".join(seen) + "\n\nLOG:\n" + logs[-7000:], load)


class EditTarget(Target):
    """edit_target.ps1: a standard Windows text box, which the spelling features can read."""

    def __init__(self, tag: str, above: str = ""):
        self.out = E2E_ROOT / f"edit_{tag}_{os.getpid()}.json"
        self.out.unlink(missing_ok=True)
        self.p = subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(HERE / "edit_target.ps1"), str(self.out), above],
                                  creationflags=0x08000000)
        MY_PIDS.add(self.p.pid)
        self.hwnd = 0
        for _ in range(400):
            time.sleep(0.05)
            for h, t, _, vis in windows_of(tree(self.p.pid)):
                if t == "Yappr edit target" and vis:
                    self.hwnd = h
            if self.hwnd:
                break
        time.sleep(0.6)
        self.focused = bool(self.hwnd) and focus(self.hwnd)

    def select(self, word: str):
        Path(str(self.out) + ".sel").write_text(f"{self.text().index(word)} {len(word)}")
        time.sleep(0.3)


def click_window(hwnd: int, x: float, y: float):
    """Post a click at (x, y) pixels inside one of our own windows; the real mouse stays where it is."""
    lp = (int(y) << 16) | (int(x) & 0xFFFF)
    user32.PostMessageW(wintypes.HWND(hwnd), 0x0201, 1, lp)
    time.sleep(0.05)
    user32.PostMessageW(wintypes.HWND(hwnd), 0x0202, 0, lp)


def j_context():
    """n: learned words with Undo, spellings from the screen, the calendar prompt, and page requests to an open window."""
    import http.server
    import threading
    from datetime import datetime, timedelta, timezone

    load = cpu_load()
    checks: dict[str, bool] = {}
    seen: list[str] = []
    logs = ""

    def check(name: str, ok: bool, got=""):
        checks[name] = bool(ok)
        seen.append(f"{'ok  ' if ok else 'FAIL'} {name}: {got!r}"[:600])

    def dictate(inst: Instance, t: Target) -> str:
        if not focus(t.hwnd):
            raise RuntimeError("the test window didn't get the focus")
        m = inst.mark()
        inst.press_chord_down(); time.sleep(4.9); inst.press_chord_up()
        inst.wait_log(r"dictation [\d.]+s audio", 120, since=m)
        t.wait_text(lambda s: "Friday" in s, 10)
        return t.text()

    words = lambda inst: json.loads((inst.data / "dictionary.json").read_text(encoding="utf-8")) if (inst.data / "dictionary.json").exists() else []

    # 1. learned words
    for show_bar in (True, False):
        tag = "bar" if show_bar else "bar hidden"
        inst = Instance(f"learn{int(show_bar)}", mic="short.wav", extra_env={"YAPPR_DEBUG": "1"}, settings={"show_bar": show_bar})
        t = None
        try:
            if not inst.launch():
                raise RuntimeError("no 'Yappr started'")
            t = EditTarget(f"learn{int(show_bar)}")
            txt = dictate(inst, t)
            time.sleep(1.2)
            m0 = inst.mark()
            t.select("Maria")
            key(VK["LSHIFT"]); key(ord("M")); key(ord("M"), True); key(VK["LSHIFT"], True)
            for c in "ARIAH":
                key(ord(c)); key(ord(c), True); time.sleep(0.08)
            a = inst.wait_log(r"(toast|notify): Added Mariah to dictionary[^\n]*", 40, since=m0)
            check(f"a corrected name is learned ({tag})", a is not None and any(w["word"] == "Mariah" for w in words(inst)), (t.text(), a and a.group(0), words(inst)))
            check(f"it is announced ({tag})", a is not None and a.group(1) == ("toast" if show_bar else "notify"), a and a.group(0))
            if show_bar:
                time.sleep(0.4)
                h, r, _ = inst.bar()
                click_window(h, r[2] - r[0] - 24, (r[3] - r[1]) / 2)  # Undo: the button at the bar's right end
                time.sleep(1.5)
                check("Undo takes the word back", not any(w["word"] == "Mariah" for w in words(inst)), words(inst))
            check(f"what's in the box stays out of the log ({tag})", "send the report" not in inst.log())
        except Exception:  # noqa: BLE001
            import traceback
            check(f"harness learn ({tag})", False, traceback.format_exc()[-500:])
        if t:
            t.close()
        logs += f"\n==== learn, {tag}\n" + inst.log()
        inst.cleanup()

    # 2. names on the screen: used when switched on, never kept
    above = "To: Mariah Okonkwo-Vantongeren"
    for on in (False, True):
        inst = Instance(f"screen{int(on)}", mic="short.wav", extra_env={"YAPPR_DEBUG": "1"}, settings={"screen_context": on})
        t = None
        try:
            if not inst.launch():
                raise RuntimeError("no 'Yappr started'")
            t = EditTarget(f"screen{int(on)}", above)
            txt = dictate(inst, t)
            check(f"screen spellings {'on: the name on the screen is used' if on else 'off: the screen changes nothing'}",
                  ("Mariah" in txt) == on and "Friday" in txt, txt)
            kept = [p.name for p in inst.data.rglob("*") if p.is_file() and b"Vantongeren" in p.read_bytes()]
            check(f"nothing read from the screen is saved ({'on' if on else 'off'})", not kept, kept)
        except Exception:  # noqa: BLE001
            import traceback
            check(f"harness screen {on}", False, traceback.format_exc()[-500:])
        if t:
            t.close()
        logs += f"\n==== screen {on}\n" + inst.log()
        inst.cleanup()

    # 3. the calendar prompt, and 4. page requests while the window is open
    start = datetime.now(timezone.utc) + timedelta(minutes=3)
    fmt = lambda d: d.strftime("%Y%m%dT%H%M%SZ")
    ics = ("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VEVENT\r\nUID:e2e-1@local\r\nDTSTAMP:" + fmt(start)
           + "\r\nDTSTART:" + fmt(start) + "\r\nDTEND:" + fmt(start + timedelta(minutes=30))
           + "\r\nSUMMARY:Client call - Northwind\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").encode()

    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def do_GET(self):
            self.send_response(200); self.send_header("Content-Length", str(len(ics))); self.end_headers(); self.wfile.write(ics)

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    inst = Instance("calendar", mic="short.wav", settings={"calendar_ics_url": f"http://127.0.0.1:{srv.server_port}/cal.ics", "calendar_prompt_min_before": 2.0},
                    extra_env={"YAPPR_DEBUG": "1", "YAPPR_FAKE_MEETING": str(make_fake_meeting()), "YAPPR_FAKE_MEETING_SPEED": "4", "YAPPR_TEST_OPEN_WINDOW": "today"})
    card = lambda: next(((h, r) for h, title, r, vis in windows_of(inst.pids()) if title == "Yappr meeting" and vis), None)
    try:
        if not inst.launch():
            raise RuntimeError("no 'Yappr started'")
        inst.wait_log(r"window opened", 60)
        wait_page(inst)

        def page_has(js: str, ok, timeout: float = 40):
            """The page's answer once `ok` accepts it, else its last answer."""
            got, end = None, time.time() + timeout
            while time.time() < end:
                got = inst.ajs(js)
                if ok(got):
                    break
                time.sleep(0.7)
            return got

        head = "return (document.querySelector('#main h1')||{}).textContent||'';"
        # the calendar is looked at every 15 s; the page shows what is known when it is drawn
        t = page_has("await go('today'); await new Promise(r=>setTimeout(r,800)); return document.querySelector('#main').innerText;", lambda x: "Northwind" in x)
        check("Today shows the next meeting", "Client call - Northwind" in t, t[:200])
        tray_menu(inst, "Settings")
        p1 = page_has(head, lambda x: x == "Settings")
        tray_menu(inst, "Open Yappr"); time.sleep(3)  # nothing should change: give it time to
        p2 = inst.ajs(head)
        tray_menu(inst, "Meeting notes")
        p3 = page_has("return document.querySelector('.list') ? 'notes' : '';", lambda x: x == "notes")
        check("the tray's Settings and Meeting notes move an open window; Open Yappr doesn't", (p1, p2, p3) == ("Settings", "Settings", "notes"), (p1, p2, p3))
        check("still one window", inst.log().count("window opened") == 1)
        c, t_card = None, 0.0
        for _ in range(400):
            c = card()
            if c:
                t_card = (start - datetime.now(timezone.utc)).total_seconds()
                break
            time.sleep(0.5)
        check("the prompt comes at the chosen time", c is not None and 60 < t_card <= 121, t_card)
        if c:
            h, r = c
            sc = (r[3] - r[1]) / 112
            click_window(h, 64 * sc + 20, 84 * sc)  # Take notes
            for _ in range(60):
                time.sleep(0.5)
                if meeting_dirs(inst):
                    break
            time.sleep(8)
            d = meeting_dirs(inst)
            check("Take notes starts notes named after the event", len(d) == 1 and "Client call" in d[0].name and card() is None, [x.name for x in d])
            tray_menu(inst, "Stop meeting notes")
            for _ in range(240):
                time.sleep(0.5)
                if d and json.loads((d[0] / "state.json").read_text(encoding="utf-8")).get("finished"):
                    break
            check("the notes are written", d and (d[0] / "summary.md").exists())
            time.sleep(20)
            check("the same event doesn't ask twice", card() is None)
        check("no crashes or page errors", not log_lines(inst, r"window page:|crash in thread"))
    except Exception:  # noqa: BLE001
        import traceback
        check("harness calendar", False, traceback.format_exc()[-500:])
    srv.shutdown()
    logs += "\n==== calendar\n" + inst.log()
    inst.cleanup(keep=os.environ.get("YAPPR_E2E_KEEP") == "1")
    bad = [k for k, v in checks.items() if not v]
    record("n_context", not bad, f"{len(checks) - len(bad)}/{len(checks)} behaviours work; failing={bad}", "\n".join(seen) + "\n\nLOG:\n" + logs[-9000:], load)


def wait_page(inst: Instance):
    """Until the window's page is drawn and can talk to the app."""
    for _ in range(60):
        try:
            if inst.js("!!document.querySelector('#main .page')", 10):
                return
        except TimeoutError:
            pass
        time.sleep(1)
    raise TimeoutError("the window never showed a page")


def j_states():
    """o: what Yappr says and does when something is missing, fails or is already going on."""
    load = cpu_load()
    checks: dict[str, bool] = {}
    seen: list[str] = []
    logs = ""

    def check(name: str, ok: bool, got=""):
        checks[name] = bool(ok)
        seen.append(f"{'ok  ' if ok else 'FAIL'} {name}: {got!r}"[:600])

    def part(name: str, body, **kw):
        nonlocal logs
        kw.setdefault("extra_env", {})["YAPPR_DEBUG"] = "1"
        inst = Instance(name, chord_name="alt+shift", **kw)
        try:
            if not inst.launch():
                raise RuntimeError("no 'Yappr started'")
            body(inst)
            check(f"no crashes or page errors ({name})", not log_lines(inst, r"window page:|crash in thread"))
        except Exception:  # noqa: BLE001
            import traceback
            check(f"harness {name}", False, traceback.format_exc()[-500:])
        logs += f"\n==== {name}\n" + inst.log()
        inst.cleanup()

    saw = lambda inst, text, since, timeout=30: inst.wait_log(r"toast: " + re.escape(text), timeout, since=since) is not None
    stop_button = lambda inst: click_window(inst.bar()[0], inst.bar()[1][2] - inst.bar()[1][0] - 24, (inst.bar()[1][3] - inst.bar()[1][1]) / 2)
    read_key = lambda: chord(VK["LCTRL"], VK["LALT"], VK["X"])
    settings = lambda inst: json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))

    # ---- reading: before the voice is loaded, while reading, while dictating hands-free; and the bar's Stop and menu
    def reading(inst: Instance):
        m0 = inst.mark()
        txt = E2E_ROOT / "states_text.txt"
        txt.write_text(READ_TEXT, encoding="utf-8")
        tp = subprocess.Popen([PY, str(HERE / "read_target.py"), "Yappr read target", str(txt)])
        MY_PIDS.add(tp.pid)
        saved = winkeys.snapshot_clipboard(budget_s=2.0)
        try:
            hwnd = 0
            for _ in range(200):
                time.sleep(0.05)
                hwnd = next((h for h, t, _, vis in windows_of(tree(tp.pid)) if t == "Yappr read target" and vis), 0)
                if hwnd:
                    break
            time.sleep(0.3)
            if not focus(hwnd):
                raise RuntimeError("the read window didn't get the focus")
            before = tray_menu(inst)
            early = "voice model loaded" not in inst.log()
            if not focus(hwnd):
                raise RuntimeError("the read window didn't get the focus")
            cmd = Path(str(txt) + ".cmd")
            cmd.write_text("select")  # the menu took the focus; select the text again
            for _ in range(50):
                if not cmd.exists():
                    break
                time.sleep(0.05)
            time.sleep(0.2)
            read_key()
            said = saw(inst, "Loading voice…", m0, 15)
            check("reading before the voice is loaded says so, then reads", said or not early, (early, said))
            inst.wait_log(r"voice model loaded in", 120)
            time.sleep(3)
            during = tray_menu(inst)
            check("the tray offers Stop reading aloud only while reading", "Stop reading aloud" in during and "Stop reading aloud" not in before, (before, during))
            tray_menu(inst, "Stop reading aloud")
            check("and it stops", inst.wait_log(r"read stopped[^\n]*|read \S+ at", 20, since=m0) and "Stop reading aloud" not in tray_menu(inst))
            # hands-free: reading is refused, the bar's Stop ends it
            focus(hwnd)
            m1 = inst.mark()
            inst.press_chord_down(); time.sleep(0.15); key(VK["SPACE"]); key(VK["SPACE"], True); time.sleep(0.1); inst.press_chord_up()
            inst.wait_log(r"hotkey handsfree", 10, since=m1)
            time.sleep(1.5)
            read_key()
            check("reading is refused while dictating", saw(inst, "Not while recording", m1, 10))
            time.sleep(2.6)  # the message gives the bar back
            stop_button(inst)
            check("the bar's Stop ends a hands-free dictation", inst.wait_log(r"dictation [\d.]+s audio|toast: Didn't catch that", 90, since=m1))
            menu = tray_menu(inst, on_bar=True)
            check("the bar's own menu", menu == ["Open Yappr", "Hide the bar", "-", "Drag the bar to move it"], menu)
        finally:
            if saved:
                winkeys.restore_clipboard(saved)
            kill_tree(tp.pid)
            txt.unlink(missing_ok=True)

    if NO_SOUND:
        seen.append("skip reading (needs speakers)")
    else:
        part("reading", reading, mic="short.wav")

    # ---- a microphone that can't be opened, then one that can
    bad, mic = E2E_ROOT / "bad.wav", E2E_ROOT / "mic.wav"
    sf.write(str(bad), np.zeros(8000, np.float32), 8000, subtype="PCM_16")  # a rate the microphone path refuses
    shutil.copyfile(bad, mic)

    def no_mic(inst: Instance):
        t = Target("mic")
        try:
            m0 = inst.mark()
            inst.press_chord_down(); time.sleep(1.0); inst.press_chord_up()
            check("a microphone that won't open says so", saw(inst, "Microphone unavailable", m0, 15))
            shutil.copyfile(DATA / "short.wav", mic)
            focus(t.hwnd)
            inst.press_chord_down(); time.sleep(4.9); inst.press_chord_up()
            check("and the next dictation works", "Maria" in t.wait_text(lambda x: "Maria" in x, 120), t.text())
        finally:
            t.close()

    part("no-mic", no_mic, extra_env={"YAPPR_FAKE_MIC": str(mic)})

    # ---- notes that can't start, and notes whose summary fails, then works
    def no_notes(inst: Instance):
        m0 = inst.mark()
        tray_menu(inst, "Take meeting notes")
        check("notes that can't start say so", saw(inst, "Couldn't start recording. Check your microphone.", m0, 20))
        check("and leave no folder", not meeting_dirs(inst), [d.name for d in meeting_dirs(inst)])
        check("and can be tried again", "Take meeting notes" in tray_menu(inst))

    part("no-notes", no_notes, extra_env={"YAPPR_FAKE_MEETING": str(E2E_ROOT / "missing")})

    def no_summary(inst: Instance):
        wait_page(inst)
        m0 = inst.mark()
        tray_menu(inst, "Take meeting notes")
        for _ in range(40):
            time.sleep(0.5)
            if meeting_dirs(inst):
                break
        time.sleep(6)
        d = meeting_dirs(inst)[0]
        t = inst.ajs("await go('notes',{mode:'meetings'}); await new Promise(r=>setTimeout(r,900)); return document.querySelector('#main').innerText;")
        check("notes being taken show as being written", "still being written" in t or "writing notes" in t, t[:200])
        stop_button(inst)
        check("a summary that fails says so", saw(inst, "Couldn't finish the notes. Try again in Yappr → Notes", m0, 240))
        check("and keeps the transcript", "Henderson" in (d / "transcript.md").read_text(encoding="utf-8"))
        r = inst.ajs(f"return await api('save_settings', {{llm_base_url: 'http://127.0.0.1:{LLM_PORT}/v1'}});")
        t = inst.ajs("await go('notes',{mode:'meetings'}); await new Promise(r=>setTimeout(r,900)); document.querySelector('#resum').click();"
                     "for(let i=0;i<60;i++){await new Promise(r=>setTimeout(r,500)); const x=document.querySelector('#toast').textContent; if(/Summary updated|Couldn/.test(x)) return x;} return 'no toast';")
        check("Write the summary again then works", r["ok"] and t == "Summary updated" and "fake summary" in (d / "summary.md").read_text(encoding="utf-8"), t)

    part("no-summary", no_summary, settings={"llm_base_url": "http://127.0.0.1:9/v1"},
         extra_env={"YAPPR_FAKE_MEETING": str(make_fake_meeting()), "YAPPR_FAKE_MEETING_SPEED": "8", "YAPPR_TEST_OPEN_WINDOW": "today"})

    # ---- settings: keys stay in the key store, switching services, spelling switches, the bar's place
    secret = "e2e-" + "k" * 24

    def keys(inst: Instance):
        wait_page(inst)
        pause = "const wait=(ms)=>new Promise(r=>setTimeout(r,ms));"
        inst.ajs(pause + f"await go('settings'); await wait(700); document.querySelector('#key').value={json.dumps(secret)}; document.querySelector('#savekey').click(); await wait(1500); return 1;")
        t = inst.ajs("const st=await api('state'); return [st.has_key[st.settings.llm_provider], JSON.stringify(st), document.querySelector('#s-ai').innerText];")
        kept = [p.name for p in inst.data.rglob("*") if p.is_file() and secret.encode() in p.read_bytes()]
        check("a key is saved, never shown to the page, the log or a file", t[0] is True and secret not in t[1] and "Key saved" in t[2] and not kept, (t[0], kept))
        inst.ajs("return await api('set_api_key', (await api('state')).settings.llm_provider, '');")
        check("and can be removed", inst.ajs("const st=await api('state'); return st.has_key[st.settings.llm_provider];") is False)
        a = settings(inst)["llm_model"] if "llm_model" in settings(inst) else ""
        t = inst.ajs(pause + "const d=(await api('state')).provider_defaults; await go('settings'); await wait(600); const p=document.querySelector('#prov'); p.value='openai'; p.dispatchEvent(new Event('change')); await wait(1500); const s=(await api('state')).settings; return [s.llm_provider, s.llm_model, s.price_in_per_m, s.price_out_per_m, d.openai];")
        check("switching AI takes that service's model and prices when they were the defaults", t[0] == "openai" and t[1:4] == t[4], (a, t))
        t = inst.ajs(pause + "const on=(k,v)=>{const e=document.querySelector(`[data-k=\"${k}\"]`); e.checked=v; e.dispatchEvent(new Event('change'));}; on('learn_from_edits',false); await wait(900); on('screen_context',true); await wait(900); return document.querySelector('#s-spelling').innerText;")
        check("spelling switches are saved", settings(inst)["learn_from_edits"] is False and settings(inst)["screen_context"] is True and "never password boxes" in t)
        t = inst.ajs("await api('add_word','Kiyosaki','key a saki'); await api('add_word','kiyosaki',''); return (await api('state')).dictionary;")
        check("a word typed again in another case replaces the first", t == [{"word": "kiyosaki", "sounds_like": []}], t)
        h, r, _ = inst.bar()
        inst.ajs("return await api('save_settings',{bar_position:[0.2,0.3]});")  # not a setting the page may change
        check("the page can't set what isn't on it", settings(inst).get("bar_position", []) == [])

    part("keys", keys, settings={"llm_provider": "claude", "llm_base_url": "https://api.openai.com/v1", "llm_model": "claude-haiku-5-5"}, extra_env={"YAPPR_API_KEY": "", "YAPPR_TEST_OPEN_WINDOW": "today"})

    # ---- the welcome closed early comes back; people who already dictated never see it
    d = E2E_ROOT / f"welcome-{time.strftime('%H%M%S')}"
    for n in (1, 2):
        inst = Instance("welcome", chord_name="alt+shift", onboarded=False, data=None if n == 1 else d, extra_env={"YAPPR_DEBUG": "1"})
        if n == 1:
            d = inst.data
        m = inst.mark()
        inst.launch()
        check(f"the welcome opens (start {n})", inst.wait_log(r"window opened \(welcome\)", 30, since=m))
        inst.kill()
    (d / "history.jsonl").write_text(json.dumps({"ts": "2026-12-01T09:00:00+00:00", "raw": "hi", "text": "Hi.", "method": "rules", "pasted": True}) + "\n", encoding="utf-8")
    inst = Instance("welcome", chord_name="alt+shift", onboarded=False, data=d)
    m = inst.mark()
    inst.launch()
    time.sleep(4)
    check("someone who already dictated skips the welcome", "window opened" not in inst.log()[m:])
    inst.cleanup()

    bad_ = [k for k, v in checks.items() if not v]
    record("o_states", not bad_, f"{len(checks) - len(bad_)}/{len(checks)} behaviours work; failing={bad_}", "\n".join(seen) + "\n\nLOG:\n" + logs[-12000:], load)


def j_edges():
    """r: slow apps, a busy clipboard, held keys, terminals, and the parts of the window no other journey looks at."""
    import winreg
    load = cpu_load()
    checks: dict[str, bool] = {}
    seen: list[str] = []
    logs = ""

    def check(name: str, ok: bool, got=""):
        checks[name] = bool(ok)
        seen.append(f"{'ok  ' if ok else 'FAIL'} {name}: {got!r}"[:600])

    def part(name: str, body, **kw):
        nonlocal logs
        kw.setdefault("extra_env", {})["YAPPR_DEBUG"] = "1"
        kw.setdefault("chord_name", "ctrl+shift")
        inst = Instance(name, **kw)
        try:
            if not inst.launch():
                raise RuntimeError("no 'Yappr started'")
            body(inst)
        except Exception:  # noqa: BLE001
            import traceback
            check(f"harness {name}", False, traceback.format_exc()[-500:])
        logs += f"\n==== {name}\n" + inst.log()
        inst.cleanup()

    toasts = lambda inst, text, since: len(re.findall(r"toast: " + re.escape(text), inst.log()[since:]))
    saw = lambda inst, text, since, timeout=30: inst.wait_log(r"toast: " + re.escape(text), timeout, since=since) is not None
    read_key = lambda: chord(VK["LCTRL"], VK["LALT"], VK["X"])
    settings = lambda inst: json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))
    pause = "const wait=(ms)=>new Promise(r=>setTimeout(r,ms));"

    def window_of(pid: int, title: str, cls: str | None = None) -> int:
        buf = ctypes.create_unicode_buffer(64)
        for _ in range(200):
            for h, t, _, vis in windows_of(tree(pid)):
                user32.GetClassNameW(wintypes.HWND(h), buf, 64)
                if vis and (t == title if cls is None else buf.value == cls):
                    time.sleep(0.4)
                    return h
            time.sleep(0.05)
        return 0

    # ---- pasting: keys still held, a busy clipboard, Z held down; and reading from slow apps and a terminal
    def desk(inst: Instance):
        saved = winkeys.snapshot_clipboard(budget_s=2.0)
        mine = f"clipboard sentinel {time.time():.0f}"
        t, procs = Target("edges"), []
        try:
            inst.press_chord_down(); time.sleep(4.9); inst.press_chord_up()
            first = t.wait_text(lambda x: "Maria" in x, 120)
            time.sleep(1.5)  # the clipboard is given back after 1 s
            winkeys.set_clipboard_text(mine, private=False)
            for v in (VK["LALT"], VK["LSHIFT"], VK["Z"], VK["Z"], VK["Z"]):  # Windows repeats a key that's held
                key(v); time.sleep(0.08)
            time.sleep(1.5)
            held = t.text()
            user32.OpenClipboard(None)  # another app is using the clipboard for a moment
            for v in (VK["Z"], VK["LSHIFT"], VK["LALT"]):
                key(v, True)
            time.sleep(0.3)
            user32.CloseClipboard()
            after = t.wait_text(lambda x: x.count("Maria") >= 4, 20)
            check("nothing is pasted while Alt or Shift is still held", held == first, (first, held))
            check("holding Alt+Shift+Z pastes once for each repeat, also when the clipboard was busy", after.count("Maria") == 4, after)
            time.sleep(1.6)
            check("and the clipboard comes back after all of them", winkeys.get_clipboard_text() == mine, winkeys.get_clipboard_text())

            # a window that copies 1.6 s after being asked: Yappr has given up, the user's clipboard still comes back
            p = subprocess.Popen([PY, str(HERE / "slow_copy_target.py"), "Yappr slow copy", "1600", "too late"]); procs.append(p); MY_PIDS.add(p.pid)
            focus(window_of(p.pid, "Yappr slow copy"))
            m0 = inst.mark()
            read_key(); time.sleep(0.15); read_key()  # the second press comes during the copy
            said = saw(inst, "Highlight some text first", m0, 10)
            time.sleep(2.5)
            n = toasts(inst, "Highlight some text first", m0)
            check("a second press while copying is ignored", said and n == 1 and inst.log()[m0:].count("hotkey read ") == 2, n)
            check("a copy that arrives late is undone", winkeys.get_clipboard_text() == mine, winkeys.get_clipboard_text())
            kill_tree(p.pid)

            # a copy that works, but dictation starts meanwhile: nothing is read
            p = subprocess.Popen([PY, str(HERE / "slow_copy_target.py"), "Yappr slow copy", "500", "some text to read aloud"]); procs.append(p); MY_PIDS.add(p.pid)
            h = window_of(p.pid, "Yappr slow copy")
            inst.wait_log(r"voice model loaded in", 120)
            focus(h)
            m0 = inst.mark()
            read_key()
            inst.press_chord_down(); time.sleep(2.0); inst.press_chord_up()
            time.sleep(1.5)
            lg = inst.log()[m0:]
            check("dictation started during the copy wins: nothing is read", "hotkey start" in lg and "read:" not in lg and "Highlight" not in lg, log_lines(inst, r"hotkey|read|toast", m0))
            inst.wait_log(r"dictation [\d.]+s audio|toast: Didn't catch that", 60, since=m0)
            kill_tree(p.pid)

            # a terminal with nothing selected: the program in it must not get Ctrl+C
            out = E2E_ROOT / "interrupt.txt"
            out.unlink(missing_ok=True)
            p = subprocess.Popen(["conhost.exe", PY, str(HERE / "interrupt_target.py"), str(out)]); procs.append(p); MY_PIDS.add(p.pid)
            h = window_of(p.pid, "", "ConsoleWindowClass")
            for _ in range(50):
                if out.exists() and out.read_text() == "running":
                    break
                time.sleep(0.1)
            ok = bool(h) and focus(h)
            m0 = inst.mark()
            read_key()
            said = saw(inst, "Highlight some text first", m0, 10)
            time.sleep(0.5)
            check("reading in a terminal never interrupts the program", ok and said and out.read_text() == "running", (ok, said, out.read_text()))
            check("no crashes (desk)", "crash in thread" not in inst.log())
        finally:
            if saved:
                winkeys.restore_clipboard(saved)
            for q in procs:
                kill_tree(q.pid)
            t.close()

    part("desk", desk, mic="short.wav")

    # ---- the window: states, sizes and settings no other journey looks at
    def page(inst: Instance):
        wait_page(inst)
        txt = lambda: inst.js("document.querySelector('#main').innerText")
        m0 = inst.mark()
        a, b = inst.wait_log(r"(\d\d):(\d\d):(\d\d)\S* .*Yappr started", 5), inst.wait_log(r"(\d\d):(\d\d):(\d\d)\S* .*voice model loaded in ([\d.]+)s", 120)
        sec = lambda m: int(m[1]) * 3600 + int(m[2]) * 60 + int(m[3])
        began = (sec(b) - float(b[4]) - sec(a)) % 86400 if a and b else None
        check("the voice loads by itself about 3 s after the start", began is not None and 1.5 <= began <= 5.5, began)
        check("an empty day says how to start", "Nothing yet today." in txt())
        t = inst.ajs(pause + "const r=[]; for (const p of ['notes','words','settings','today']) { document.querySelector(`.nav[data-page=${p}]`).click(); await wait(900);"
                     "r.push([p, [...document.querySelectorAll('.nav[aria-current=page]')].map(x=>x.dataset.page).join(), document.activeElement.id]); } return r;")
        check("the rail's four pages mark themselves and take the focus", t == [[p, p, "main"] for p in ("notes", "words", "settings", "today")], t)
        t = inst.ajs(pause + "const bad=[]; for (const [p,a] of [['today'],['notes',{mode:'meetings'}],['notes',{mode:'dictations'}]]) { await go(p,a); await wait(500);"
                     "bad.push(...[...document.querySelectorAll('#main button, #main [contenteditable], #main input, #main textarea')].map(x=>x.innerText||x.tagName).filter(x=>/delete|edit|export|INPUT|TEXTAREA/i.test(x))); } return bad;")
        check("Today and Notes have nothing to delete, edit or export", t == [], t)
        ids = inst.ajs("const r=[]; for (const id of ['../..','..','C:\\\\Windows','nope']) { for (const m of ['meeting','transcript','open_notes_folder']) { try { await api(m,id); r.push(m+' '+id); } catch(e) { if(!/No such meeting/.test(e.message)) r.push(e.message); } } } return r;")
        check("a meeting id can't reach outside the notes folder", ids == [], ids)
        # page errors
        inst.js("setTimeout(()=>{throw new Error('e2e-page-error '+'x'.repeat(900))},0); 1")
        e = inst.wait_log(r"window page: ([^\n]*e2e-page-error[^\n]*)", 10, since=m0)
        check("an error in the page goes to the log, cut at 500 characters", e is not None and len(e[1]) <= 500, e and len(e[1]))
        t = inst.ajs(pause + "const real=PAGES.words; PAGES.words=()=>{throw new Error('e2e')}; await go('words'); const broken=document.querySelector('#main').innerText; PAGES.words=real;"
                     "document.querySelector('#main .btn').click(); await wait(900); return [broken, document.querySelector('#main h1').textContent];")
        check("a page that fails says so, and Try again works", "Something went wrong showing this page." in t[0] and "Try again" in t[0] and t[1] == "My words", t)
        # looks
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") as k:
            try:
                dark = winreg.QueryValueEx(k, "AppsUseLightTheme")[0] == 0
            except OSError:
                dark = False
        bg = inst.js("getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()")
        check("the colours follow Windows' light or dark setting", bg == ("#1a1411" if dark else "#fbf8f3"), (dark, bg))
        inst.ajs(pause + "await go('today'); await wait(500); return 1;")
        wide = inst.js("getComputedStyle(document.querySelector('.today')).gridTemplateColumns")
        h = next(h for h, title, r, vis in windows_of(inst.pids()) if title == "Yappr" and vis)
        r = wintypes.RECT(); user32.GetWindowRect(wintypes.HWND(h), ctypes.byref(r))
        scale = user32.GetDpiForWindow(wintypes.HWND(h)) / 96
        user32.SetWindowPos(wintypes.HWND(h), None, 0, 0, int(860 * scale), r.bottom - r.top, 0x16)
        time.sleep(1.5)
        narrow = inst.js("[innerWidth, getComputedStyle(document.querySelector('.today')).gridTemplateColumns, document.documentElement.scrollWidth<=innerWidth]")
        user32.SetWindowPos(wintypes.HWND(h), None, 0, 0, r.right - r.left, r.bottom - r.top, 0x16)
        check("a narrow window stacks the page in one column", len(wide.split()) == 2 and narrow[0] <= 900 and len(narrow[1].split()) == 1 and narrow[2], (wide, narrow))
        focus(h)
        inst.js("document.activeElement.blur(); 1")
        key(0x09); key(0x09, True); time.sleep(0.4)
        t = inst.js("[document.activeElement.className, getComputedStyle(document.activeElement).outlineStyle, getComputedStyle(document.activeElement).outlineWidth]")
        check("Tab moves through the page with a visible focus ring", t[0] != "" and t[1] not in ("none", ""), t)
        # settings
        t = inst.ajs(pause + "await go('settings'); await wait(700); document.querySelector('.adv').open=true; const set=(k,v)=>{const e=document.querySelector(`[data-k=\"${k}\"]`); e.value=v; e.dispatchEvent(new Event('change'));};"
                     "const s=document.querySelector('#s-ai').innerText; set('llm_summary_model','big-model'); await wait(700); set('price_in_per_m','0.5'); await wait(700); set('llm_base_url','http://example.com/v1'); await wait(700);"
                     "return [s, document.querySelector('#s-ai').innerText, document.querySelector('#s-meetings').innerText];")
        s = settings(inst)
        check("More AI options: address, models, prices and cost", all(x in t[0] for x in ("Service address", "Model for meeting summaries", "Prices, for the cost estimate", "What it's cost"))
              and s["llm_summary_model"] == "big-model" and s["price_in_per_m"] == 0.5, t[0][-300:])
        check("a service address that isn't safe is refused", s["llm_base_url"] == f"http://127.0.0.1:{LLM_PORT}/v1" and "https://" in t[1], s["llm_base_url"])
        check("without a Google sign-in set up, only the calendar link is offered", "Calendar link" in t[2] and "Connect Google Calendar" not in t[2] and "another calendar" not in t[2], t[2][:300])
        # the bar, put back in the middle
        before = inst.bar()[1]
        t = inst.ajs(pause + "const had=!!document.querySelector('#barreset'); document.querySelector('#barreset').click(); await wait(1500); return [had, !!document.querySelector('#barreset')];")
        after = inst.bar()[1]
        check("Move it back puts the bar at the bottom centre", t == [True, False] and before != after and settings(inst)["bar_position"] == []
              and abs((after[0] + after[2]) / 2 - user32.GetSystemMetrics(0) / 2) < 3, (t, before, after))
        # the folder picker: Windows' own, cancelled and used
        chosen = E2E_ROOT / "picked"
        chosen.mkdir(exist_ok=True)
        for use in (False, True):
            old = settings(inst)["meetings_dir"]
            inst.js("setTimeout(()=>document.querySelector('#browse').click(),0); 1")  # the dialog holds the page until it's closed
            dlg = 0
            buf = ctypes.create_unicode_buffer(64)
            for _ in range(100):
                time.sleep(0.1)
                for w, _, _, vis in windows_of(inst.pids()):
                    user32.GetClassNameW(wintypes.HWND(w), buf, 64)
                    if buf.value == "#32770" and vis:
                        dlg = w
                if dlg:
                    break
            time.sleep(1.5)
            if use and dlg:
                user32.SendMessageW(wintypes.HWND(user32.GetDlgItem(wintypes.HWND(dlg), 1152)), 0x000C, 0, ctypes.c_wchar_p(str(chosen)))  # the folder box
                time.sleep(0.5)
            user32.PostMessageW(wintypes.HWND(dlg), 0x0111, 1 if use else 2, 0)  # OK, or Cancel
            for _ in range(40):
                time.sleep(0.25)
                if not user32.IsWindow(wintypes.HWND(dlg)):
                    break
            time.sleep(1.0)
            now = settings(inst)["meetings_dir"]
            if use:
                check("Browse: the folder you pick is saved", bool(dlg) and Path(now) == chosen, now)
            else:
                check("Browse: Cancel changes nothing", bool(dlg) and now == old, now)
        # the welcome's key step: a wrong address keeps nothing, a working one is tested, then saved
        t = inst.ajs(pause + f"const good='http://127.0.0.1:{LLM_PORT}/v1'; await showWelcome(2); const said=async()=>{{for(let i=0;i<80;i++){{await wait(250); const m=document.querySelector('#wkeyrow .msg'); if(!m) return 'moved on'; if(/[✓!]/.test(m.innerText)) return m.innerText;}} return 'no answer';}};"
                     "const tryit=async(u)=>{document.querySelector('#wurl').value=u; document.querySelector('#wkey').value='e2e-welcome-key'; document.querySelector('#next2').click(); const m=await said(); return [m, (await api('state')).has_key.openai];};"
                     "const a=await tryit('http://127.0.0.1:9/v1'); const b=await tryit(good); await wait(1500); const step=document.querySelector('#welcome').innerText; hideWelcome(); await api('set_api_key','openai',''); return [a,b,step];", 90)
        check("the welcome tests a key before keeping it", t[0][0].startswith("!") and t[0][1] is False and t[1][0].startswith("✓") and t[1][1] is True and "Step 3 of 3" in t[2], t)
        # WebView2 runs with the flags that keep it quiet on the network
        args = " ".join(" ".join(psutil.Process(q).cmdline()) for q in inst.pids() if psutil.Process(q).name().lower() == "msedgewebview2.exe")
        check("the window's browser runs with its background traffic off", "--disable-background-networking" in args and "msSmartScreenProtection" in args and "--disable-sync" in args)
        check("no crashes (page)", "crash in thread" not in inst.log())

    part("page", page, settings={"bar_position": [0.2, 0.3]}, extra_env={"YAPPR_TEST_OPEN_WINDOW": "today", "YAPPR_API_KEY": ""})

    # ---- Google Calendar's row, with a client ID; Google's answers are stood in for (nothing is sent to Google)
    def google(inst: Instance):
        wait_page(inst)
        t = inst.ajs(pause + "window.confirm=()=>true; await go('settings'); await wait(700); const el=document.querySelector('#grow'), o=[document.querySelector('#s-meetings').innerText];"
                     "const real=window.pywebview.api.call; let n=0; window.pywebview.api.call=(m,a)=>{ if(m==='google_connect') return Promise.resolve({available:true,connected:false,busy:true,error:''});"
                     "if(m==='google_status') {n++; return Promise.resolve(n<2?{busy:true}:{available:true,connected:true,busy:false,email:'me@example.com',error:''});} if(m==='google_disconnect') return Promise.resolve({available:true,connected:false,busy:false,error:'e2e reason'}); return real(m,a); };"
                     "el.querySelector('[data-g=on]').click(); await wait(400); o.push(el.innerText); for(let i=0;i<20&&!/Connected/.test(el.innerText);i++) await wait(250); o.push(el.innerText, document.querySelector('#toast').textContent);"
                     "el.querySelector('[data-g=off]').click(); await wait(400); o.push(el.innerText); window.pywebview.api.call=real; return o;")
        check("with a Google client ID: Connect, and the other calendar link folded away", "Connect Google Calendar" in t[0] and "Use another calendar instead" in t[0], t[0][:300])
        check("signing in: waiting with Cancel, then connected with the address and Disconnect", "Finish signing in in your browser" in t[1] and "Cancel" in t[1] and "Connected as me@example.com" in t[2]
              and "Disconnect" in t[2] and t[3] == "Google Calendar connected", t[1:4])
        check("disconnected again, with the reason", "Connect Google Calendar" in t[4] and "e2e reason" in t[4], t[4])

    part("google", google, extra_env={"YAPPR_TEST_OPEN_WINDOW": "today", "YAPPR_GOOGLE_CLIENT_ID": "e2e-client", "YAPPR_GOOGLE_CLIENT_SECRET": "e2e"})

    # ---- notes being taken, seen on the bar and on Today
    def notes(inst: Instance):
        wait_page(inst)
        m0 = inst.mark()
        inst.ajs(pause + "await go('today'); await wait(400); document.querySelector('#mt').click(); await wait(2500); return 1;")
        t = inst.js("document.querySelector('#main').innerText")
        check("Today shows notes being taken, with Stop", "Taking notes now" in t and "Stop notes" in t, t[:200])
        shots = []
        for _ in range(4):
            shots.append(bar_pixels(inst)); time.sleep(1.0)
        check("the bar's timer and wave move while notes are taken", all(differs(x, y) > 0 for x, y in zip(shots, shots[1:])), [round(differs(x, y), 2) for x, y in zip(shots, shots[1:])])
        inst.js("document.querySelector('#mt').click(); 1")
        check("Stop notes says it's writing them, then that they're ready", saw(inst, "Writing your meeting notes…", m0, 120) and saw(inst, "✓ Meeting notes ready. Open Yappr to read them", m0, 240))
        check("no crashes or page errors (notes)", not log_lines(inst, r"window page:|crash in thread"))

    part("notes", notes, extra_env={"YAPPR_FAKE_MEETING": str(make_fake_meeting()), "YAPPR_FAKE_MEETING_SPEED": "8", "YAPPR_TEST_OPEN_WINDOW": "today"})

    # ---- a window that can't open, and a voice that can't load
    broken = E2E_ROOT / "no-espeak"
    (broken / "espeak-ng-data").mkdir(parents=True, exist_ok=True)
    (broken / "espeak-ng.dll").write_bytes(b"not a program")

    # the window is yappr.exe started again: with its file renamed meanwhile (Windows allows that), it can't start
    install = E2E_ROOT / f"cannot-install-{time.strftime('%H%M%S')}"
    shutil.copytree(EXE.parent, install, ignore=lambda d, names: [n for n in names if not (n == EXE.name or n == "lexicons" or n.endswith((".dll", ".lex")))])

    def cannot(inst: Instance):
        (install / EXE.name).rename(install / "moved.exe")
        m0 = inst.mark()
        tray_menu(inst, "Open Yappr")
        check("a window that can't open says so", saw(inst, "Couldn't open Yappr. Try again from the tray icon", m0, 60))
        txt = E2E_ROOT / "edges_text.txt"
        txt.write_text("A short text to read.", encoding="utf-8")
        p = subprocess.Popen([PY, str(HERE / "read_target.py"), "Yappr read target", str(txt)]); MY_PIDS.add(p.pid)
        saved = winkeys.snapshot_clipboard(budget_s=2.0)
        try:
            focus(window_of(p.pid, "Yappr read target"))
            m0 = inst.mark()
            read_key()
            a = inst.wait_log(r"toast: Couldn't[^\n]*", 60, since=m0)
            check("a voice that can't load says so, and Yappr keeps running", a is not None and inst.alive(), a and a.group(0))
        finally:
            if saved:
                winkeys.restore_clipboard(saved)
            kill_tree(p.pid)
            txt.unlink(missing_ok=True)

    part("cannot", cannot, exe=install / EXE.name, extra_env={"YAPPR_ESPEAK_DIR": str(broken)})
    shutil.rmtree(install, ignore_errors=True)

    bad = [k for k, v in checks.items() if not v]
    record("r_edges", not bad, f"{len(checks) - len(bad)}/{len(checks)} behaviours work; failing={bad}", "\n".join(seen) + "\n\nLOG:\n" + logs[-12000:], load)


class FakeReleases:
    """A stand-in for GitHub's `edge` release: publish(commit, zip bytes) is what a merge to main does."""

    def __init__(self):
        import http.server
        import threading
        self.files: dict[str, bytes] = {}
        files = self.files

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                body = files.get(self.path)
                self.send_response(200 if body is not None else 404)
                self.send_header("Content-Length", str(len(body or b"")))
                self.end_headers()
                self.wfile.write(body or b"")

        self.srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.base = f"http://127.0.0.1:{self.srv.server_address[1]}"
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def publish(self, commit: str, zip_bytes: bytes) -> None:
        path = f"/dl/{commit[:7]}.zip"
        self.files[path] = zip_bytes
        self.files["/edge"] = json.dumps({
            "tag_name": "edge", "body": f"commit: {commit}\n\n- Test build.", "html_url": "https://example.invalid",
            "assets": [{"name": "yappr-windows-x64.zip", "browser_download_url": self.base + path,
                        "digest": "sha256:" + hashlib.sha256(zip_bytes).hexdigest()}]}).encode()


def j_update():
    """p: yappr.exe updates itself on the main channel: not while busy, then when idle; a broken version is rolled back
    and not tried again; with automatic updates off only "Check now" installs; the "off" channel never does.

    YAPPR_E2E_OLD_EXE and the exe under test must be built with different YAPPR_COMMIT values."""
    import threading

    import winsys
    from e2e_upgrade import make_zip
    old_exe = os.environ.get("YAPPR_E2E_OLD_EXE")
    load = cpu_load()
    if not old_exe:
        record("p_update", None, "YAPPR_E2E_OLD_EXE not set", "", load)
        return
    root = E2E_ROOT / f"update-install-{time.strftime('%H%M%S')}"
    root.mkdir(parents=True)
    shutil.copy2(old_exe, root / "yappr.exe")
    lex = EXE.parent / "lexicons"
    if not lex.is_dir():
        lex = REPO / "crates" / "yappr-tts" / "data" / "lexicon"
    shutil.copytree(lex, root / "lexicons")
    for dll in (REPO / "target" / "onnxruntime").glob("*.dll"):
        shutil.copy2(dll, root)
    (root / ".yappr-update").write_text("main\n")
    sha = lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()  # noqa: E731
    old_sha, new_sha = sha(old_exe), sha(EXE)
    gh = FakeReleases()
    inst = Instance("update", mic="short.wav", chord_name="alt+shift", settings={"auto_update": True, "read_speed": 1.3}, extra_env={
        "YAPPR_DEBUG": "1",
        "YAPPR_UPDATE_EDGE_URL": gh.base + "/edge", "YAPPR_UPDATE_RELEASES_URL": gh.base + "/none",
        "YAPPR_UPDATE_FIRST_CHECK_S": "8", "YAPPR_UPDATE_EVERY_S": "15", "YAPPR_UPDATE_IDLE_S": "6",
        "YAPPR_UPDATE_POLL_S": "1", "YAPPR_UPDATE_HEALTHY_WAIT_S": "240"})
    (inst.data / "dictionary.json").write_text(json.dumps([{"word": "Acme", "sounds_like": ["ack me"]}]))

    def ours() -> dict[int, str]:
        """Yappr processes running from the install or its update folder (a restarted one isn't our child)."""
        out = {}
        for pid, pr in winsys.snapshot().items():
            if pr.name.lower() in ("yappr.exe", "helper.exe"):
                try:
                    exe = psutil.Process(pid).exe()
                except psutil.Error:
                    continue
                if exe.lower().startswith((str(root).lower(), str(inst.data).lower())):
                    out[pid] = exe
        return out

    done = threading.Event()

    def adopt():
        while not done.wait(0.5):
            MY_PIDS.update(ours())
    threading.Thread(target=adopt, daemon=True).start()

    def start():
        inst._mark = len(inst.log())
        inst.p = subprocess.Popen([str(root / "yappr.exe")], cwd=root, env=inst.env, stdin=subprocess.DEVNULL,
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=0x208)
        MY_PIDS.add(inst.p.pid)
        return wait(r"Yappr started", inst._mark, 120)

    def wait(pattern: str, since: int, timeout: float) -> bool:
        end = time.time() + timeout  # not inst.wait_log: that gives up when the first process exits, which an update does
        while time.time() < end:
            if re.search(pattern, inst.log()[since:]):
                return True
            time.sleep(0.25)
        return False

    def running() -> str:
        for _ in range(40):
            if any(Path(e).name.lower() == "yappr.exe" and Path(e).parent == root for e in ours().values()):
                return sha(root / "yappr.exe")
            time.sleep(0.5)
        return ""

    def stop_all():
        for _ in range(5):
            for pid in ours():
                kill_tree(pid)
            time.sleep(0.5)

    checks: dict[str, bool] = {}
    kept = ("settings.json", "dictionary.json", ".onboarded")
    before = {n: (inst.data / n).read_bytes() for n in kept}
    try:
        good = make_zip(EXE, False)
        checks["old version starts"] = start()
        # 1. busy: the update is found while a dictation is being held, and waits for it
        t = Target("update")
        inst.press_chord_down()
        m = inst.mark()
        gh.publish("b" * 40, good)
        checks["update found during a dictation"] = wait(r"update check: update main bbbbbbb", m, 60)
        time.sleep(12)
        checks["not installed during the dictation"] = "updating to" not in inst.log()[m:] and running() == old_sha
        inst.press_chord_up()
        checks["the dictation still pastes"] = "Maria" in t.wait_text(lambda s: "Maria" in s, 60)
        closing = wait(r"updating to main bbbbbbb", m, 60)
        # the app exits 1.5 s later: in between, Ctrl+Alt+X (nothing is highlighted) must not start anything
        wait(r"toast: Updating Yappr", m, 10)
        m_read = len(inst.log())
        chord(VK["LCTRL"], VK["LALT"], VK["X"])
        time.sleep(1.0)  # it has stopped listening to the keys by now, or refuses the read
        after = inst.log()[m_read:].split("Yappr started")[0]
        checks["reading asked for while it closes for the update does nothing"] = closing and not re.search(r"toast: (Highlight|Loading)|read: ", after)
        checks["installs itself once idle"] = closing and wait(r"notify: Yappr updated to", m, 180)
        checks["new version running"] = running() == new_sha
        t.close()
        # 2. a version that can't run: back to the working one, said so, and not tried again
        m = inst.mark()
        gh.publish("c" * 40, make_zip(EXE, True))
        checks["broken version: says so"] = wait(r"notify: Yappr couldn't update to", m, 240)
        checks["broken version: rolled back and running"] = running() == new_sha
        m = inst.mark()
        checks["broken version: not tried again"] = wait(r"update check: up-to-date.*didn't work here before", m, 60)
        checks["settings and dictionary unchanged"] = all((inst.data / n).read_bytes() == b for n, b in before.items())
        stop_all()
        # 3. automatic updates off: nothing happens until "Check now"
        st = json.loads((inst.data / "settings.json").read_text(encoding="utf-8"))
        (inst.data / "settings.json").write_text(json.dumps({**st, "auto_update": False}), encoding="utf-8")
        gh.publish("d" * 40, good)
        inst.env["YAPPR_TEST_OPEN_WINDOW"] = "settings"
        checks["starts again"] = start()
        m = inst._mark
        wait(r"window opened", m, 60)
        time.sleep(25)
        checks["automatic updates off: no check"] = "update check" not in inst.log()[m:]
        inst.js("document.readyState")
        inst.js("api('check_updates'); 1")
        checks["Check now installs it"] = wait(r"updating to main ddddddd", m, 90) and wait(r"Yappr started(?s:.*)Yappr started", m, 180)
        # 4. the off channel: Check now says so
        (root / ".yappr-update").write_text("off\n")
        time.sleep(8)
        m = inst.mark()
        inst.js("api('check_updates'); 1", timeout=90)
        checks["channel off: Check now says updates are off"] = wait(r"notify: Updates are off", m, 60)
    except Exception as e:  # noqa: BLE001
        checks[f"harness error: {type(e).__name__}: {e}"] = False
    inst.press_chord_up()
    helper = next((inst.data / "update").rglob("helper.log"), None)
    failing = [k for k, v in checks.items() if not v]
    record("p_update", not failing, f"{sum(checks.values())}/{len(checks)} update behaviours work; failing={failing}",
           "\n".join(f"{'ok  ' if v else 'FAIL'} {k}" for k, v in checks.items()) + "\n\nHELPER LOG:\n"
           + (helper.read_text(encoding="utf-8") if helper else "none") + "\nAPP LOG:\n"
           + log_lines(inst, r"started|updat|notify|dictation|error|ERROR|WARN"), load)
    stop_all()
    done.set()
    if os.environ.get("YAPPR_E2E_KEEP") != "1":
        shutil.rmtree(root, ignore_errors=True)
    inst.cleanup(keep=bool(failing))


def j_clean_pc():
    """q: what must never be tried on a PC someone uses: the start-with-Windows switch, through Yappr's own window.
    Also proves no Python is loaded by the app."""
    import winreg
    load = cpu_load()
    if os.environ.get("YAPPR_E2E_CLEAN_PC") != "1":
        record("q_clean_pc", None, "only runs on a throwaway PC (YAPPR_E2E_CLEAN_PC=1)", "", load)
        return
    run_key = r"Software\Microsoft\Windows\CurrentVersion\Run"

    def run_value():
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, run_key) as k:
                return winreg.QueryValueEx(k, "Yappr")[0]
        except OSError:
            return None

    inst = Instance("cleanpc", mic="short.wav", extra_env={"YAPPR_TEST_OPEN_WINDOW": "settings"})
    checks: dict[str, bool] = {"starts": inst.launch()}
    wait_page(inst)
    inst.ajs("await go('settings'); await new Promise(r=>setTimeout(r,1000)); return 1;")
    checks["the voice loads"] = inst.wait_log(r"voice model loaded in", 120) is not None
    modules, paths = [], {}
    for pid in inst.pids():
        try:
            for m in psutil.Process(pid).memory_maps():
                modules.append(Path(m.path).name.lower())
                if pid == inst.p.pid:
                    paths[Path(m.path).name.lower()] = Path(m.path).parent
        except psutil.Error:
            pass
    checks["modules could be listed"] = "yappr.exe" in modules
    own = ("onnxruntime.dll", "msvcp140.dll", "vcruntime140.dll")  # a new PC may not have the C++ runtime
    checks["the speech engine and C++ runtime are the ones in Yappr's folder"] = all(str(paths.get(n)).lower() == str(EXE.parent).lower() for n in own)
    checks["no Python library loaded"] = not [m for m in modules if "python" in m or m.endswith(".pyd")]
    checks["no python program running from it"] = not [p for p in inst.pids() if "python" in psutil.Process(p).name().lower()]
    checks["off at first"] = run_value() is None
    click = "const b=document.querySelector('#startup'); b.click(); await new Promise(r=>setTimeout(r,1500)); return b.checked;"
    checks["switch turns on"] = inst.ajs(click) is True
    value = run_value() or ""
    checks["Windows starts this yappr.exe"] = value.strip('"').lower() == str(EXE).lower()
    inst.kill()
    time.sleep(1)
    m = inst.mark()
    inst.env.pop("YAPPR_TEST_OPEN_WINDOW")
    p = subprocess.Popen(value, env=inst.env)  # what Windows does at sign-in
    MY_PIDS.add(p.pid)
    inst.p = p
    checks["that command starts Yappr"] = inst.wait_log(r"Yappr started", 120, since=m) is not None
    inst.kill()
    inst.env["YAPPR_TEST_OPEN_WINDOW"] = "settings"
    inst.mark()
    inst.launch()
    wait_page(inst)
    inst.ajs("await go('settings'); await new Promise(r=>setTimeout(r,1000)); return 1;")
    checks["still on after a restart"] = inst.js("document.querySelector('#startup').checked") is True
    checks["switch turns off"] = inst.ajs(click) is False and run_value() is None
    failing = [k for k, v in checks.items() if not v]
    record("q_clean_pc", not failing, f"{sum(checks.values())}/{len(checks)}; failing={failing}",
           "\n".join(f"{'ok  ' if v else 'FAIL'} {k}" for k, v in checks.items()) + f"\n\nRun value: {value}\nmodules: {len(modules)}", load)
    inst.cleanup()


JOURNEYS = {"dictation": j_dictation, "cancel_b2b": j_cancel_b2b, "read": j_read, "window_meeting": j_window_meeting,
            "first_run": j_first_run, "recovery": j_recovery, "actions": j_actions, "app": j_app, "context": j_context, "states": j_states,
            "edges": j_edges,
            "update": j_update, "clean_pc": j_clean_pc}


def write_results():
    path = EVID / "results.md"
    old = path.read_text(encoding="utf-8").splitlines() if path.exists() else []
    names = {r[0] for r in RESULTS}
    keep = [l for l in old if l.startswith("- ") and l.split(" ", 2)[2].split(":", 1)[0] not in names]
    lines = keep + [f"- {s} {j}: {d}" for j, s, d in RESULTS]
    lines.sort(key=lambda l: l.split(" ", 2)[2])
    sha = hashlib.sha256(EXE.read_bytes()).hexdigest()
    path.write_text(redact(f"# yappr.exe end-to-end journeys\n\nexe of the last run: sha256 {sha[:16]} ({time.ctime(EXE.stat().st_mtime)})\nlast run: {time.ctime()}\n\n"
                           + "\n".join(lines) + "\n"), encoding="utf-8")


def main():
    EVID.mkdir(parents=True, exist_ok=True)
    E2E_ROOT.mkdir(parents=True, exist_ok=True)
    llm_log = E2E_ROOT / "fake_llm.jsonl"
    llm = subprocess.Popen([PY, str(TOOLS / "fake_llm.py"), str(LLM_PORT), str(llm_log)])
    MY_PIDS.add(llm.pid)
    names = sys.argv[1:] or list(JOURNEYS)
    try:
        for n in names:
            print(f"=== {n} ({time.strftime('%H:%M:%S')})", flush=True)
            for attempt in range(6):
                alone.wait(MY_PIDS, calm_s=3)
                before = len(RESULTS)
                w = alone.Watch(lambda: MY_PIDS)
                try:
                    JOURNEYS[n]()
                except Exception as e:  # noqa: BLE001
                    import traceback
                    traceback.print_exc()
                    RESULTS.append((n, "FAIL", f"harness error: {e}"))
                met = w.stop()
                failed = any(r[1] != "PASS" for r in RESULTS[before:])
                if not (met and failed):
                    break  # a pass counts even next to another copy; a failure there may be the other copy's doing
                print(f"another copy of Yappr ran during {n}, which failed; running it again", flush=True)
                if attempt < 5:
                    del RESULTS[before:]
                else:
                    RESULTS[before:] = [(j, "SKIP" if st != "PASS" else st, d + " (always next to another copy of Yappr)") for j, st, d in RESULTS[before:]]
            write_results()
    finally:
        kill_tree(llm.pid)
        write_results()


if __name__ == "__main__":
    main()
    sys.exit(1 if any(r[1] == "FAIL" for r in RESULTS) else 0)
