"""How to start each build, with its own data folder, test chord and fake inputs.

App spec (command line `--app`):
    python=<checkout dir>        runs <checkout>\\.venv\\Scripts\\pythonw.exe -m yappr with cwd=<checkout>
    python=<checkout>;venv=<dir> same, with another venv
    rust=<path to yappr.exe>     runs yappr.exe with cwd = its folder

Every instance gets a fresh YAPPR_DATA_DIR (a temp folder this harness made), YAPPR_TEST_CHORD=ctrl+shift,
YAPPR_FAKE_MIC pointing at a file in that temp folder (swapped between dictations), and the fake LLM.
Inherited YAPPR_*/MURMUR_* variables and API keys are dropped, so no real key is ever used.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path

import procmon

NO_WINDOW = 0x08000000  # CREATE_NO_WINDOW


@dataclass
class AppSpec:
    label: str  # "python" / "rust" (or any label=...)
    kind: str  # "python" | "rust"
    path: Path  # checkout dir (python) or yappr.exe (rust)
    venv: Path | None = None

    @staticmethod
    def parse(spec: str) -> "AppSpec":
        parts = spec.split(";")
        label, _, path = parts[0].partition("=")
        opts = dict(p.split("=", 1) for p in parts[1:] if "=" in p)
        kind = opts.get("kind") or ("rust" if path.lower().endswith(".exe") else "python")
        a = AppSpec(label=label, kind=kind, path=Path(path).resolve())
        if kind == "python":
            a.venv = Path(opts.get("venv") or a.path / ".venv")
            if not (a.venv / "Scripts" / "pythonw.exe").exists():
                raise SystemExit(f"{label}: no {a.venv}\\Scripts\\pythonw.exe")
        elif not a.path.exists():
            raise SystemExit(f"{label}: {a.path} does not exist (build it first: cargo build --release)")
        return a

    def command(self) -> tuple[list[str], Path]:
        if self.kind == "python":
            return [str(self.venv / "Scripts" / "pythonw.exe"), "-m", "yappr"], self.path
        return [str(self.path)], self.path.parent

    def describe(self) -> dict:
        d = {"label": self.label, "kind": self.kind, "path": str(self.path)}
        try:
            if self.kind == "python":
                d["git_head"] = subprocess.run(["git", "-C", str(self.path), "rev-parse", "--short", "HEAD"],
                                               capture_output=True, text=True, timeout=20).stdout.strip()
            else:
                st = self.path.stat()
                d["exe_bytes"] = st.st_size
                d["exe_mtime"] = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(st.st_mtime))
        except Exception:
            pass
        return d


def base_settings(llm_url: str, meetings: Path, cleanup: bool, unload_min: float) -> dict:
    return {
        "llm_provider": "openai", "llm_base_url": llm_url, "llm_model": "fake-bench",
        "use_llm_cleanup": cleanup,
        "screen_context": False,
        "stt_idle_unload_min": unload_min,
        "meetings_dir": str(meetings),
        "calendar_ics_url": "",
        "auto_update": False,  # never let a test instance touch the checkout or download anything
        "show_bar": True,
        "bar_position": [0.18, 0.62],  # away from the owner's bar (clicks are posted to our window anyway)
    }


class Profile:
    """A data folder for one app in one round (kept across the cold and warm launch)."""

    def __init__(self, root: Path, settings: dict):
        self.root = root
        self.data = root / "data"
        self.meetings = root / "meetings"
        self.mic = root / "mic.wav"  # YAPPR_FAKE_MIC; we link the wanted clip here before each dictation
        self.data.mkdir(parents=True, exist_ok=True)
        self.meetings.mkdir(exist_ok=True)
        settings = dict(settings, meetings_dir=str(self.meetings))
        (self.data / "settings.json").write_text(json.dumps(settings, indent=2), encoding="utf-8")
        (self.data / ".onboarded").write_text("Welcome finished.\n", encoding="utf-8")  # no welcome window
        (self.data / ".migrated-from-murmur").write_text("bench\n", encoding="utf-8")  # never copies Murmur data

    def set_mic(self, wav: Path) -> None:
        tmp = self.root / "mic.tmp.wav"
        if tmp.exists():
            tmp.unlink()
        try:
            os.link(wav, tmp)  # a hard link: no copy of the recording
        except OSError:
            shutil.copyfile(wav, tmp)
        os.replace(tmp, self.mic)

    @property
    def log(self) -> Path:
        return self.data / "yappr.log"


class LogTail:
    """Reads new lines of <data>\\yappr.log, stamping each with the time this harness first saw it."""

    def __init__(self, path: Path):
        import threading

        self.path = path
        self.pos = path.stat().st_size if path.exists() else 0
        self.lines: list[tuple[float, str]] = []
        self._lock = threading.Lock()
        self._stop = threading.Event()

    def start(self) -> None:
        """Poll every 10 ms on a thread of its own, so a line's timestamp never waits on the harness."""
        import threading

        def run():
            while not self._stop.wait(0.01):
                try:
                    self.poll()
                except Exception:
                    pass
        threading.Thread(target=run, name="log-tail", daemon=True).start()

    def stop(self) -> None:
        self._stop.set()

    def poll(self) -> list[tuple[float, str]]:
        with self._lock:
            return self._poll()

    def _poll(self) -> list[tuple[float, str]]:
        try:
            size = self.path.stat().st_size
        except FileNotFoundError:
            return []
        if size < self.pos:  # rotated
            self.pos = 0
        if size == self.pos:
            return []
        with open(self.path, "rb") as f:
            f.seek(self.pos)
            data = f.read()
        nl = data.rfind(b"\n")
        if nl < 0:
            return []
        self.pos += nl + 1
        now = time.perf_counter()
        new = [(now, ln) for ln in data[:nl + 1].decode("utf-8", "replace").splitlines() if ln.strip()]
        self.lines += new
        return new

    def wait_for(self, pattern: str, timeout: float, since: float = 0.0) -> tuple[float, re.Match] | None:
        rx = re.compile(pattern)
        end = time.perf_counter() + timeout
        while True:
            self.poll()
            for t, ln in list(self.lines):
                if t >= since:
                    m = rx.search(ln)
                    if m:
                        return t, m
            if time.perf_counter() > end:
                return None
            time.sleep(0.02)

    def find(self, pattern: str, since: float = 0.0, until: float = 1e18) -> list[tuple[float, re.Match]]:
        self.poll()
        rx = re.compile(pattern)
        return [(t, m) for t, ln in list(self.lines) if since <= t <= until for m in [rx.search(ln)] if m]


# The log lines both builds must write (see README "contract").
RX = {
    "started": r"Yappr started",
    "dictation": r"dictation ([\d.]+)s audio -> ready in ([\d.]+)s \(stt ([\d.]+)s, (\w+)\)",
    "read": r"read (\w+) at ([\d.]+)x: (\d+) chars, (\d+) chunks, first audio (-?[\d.]+)s",
    "chunk": r"meeting chunk (\d+) transcribed",
    "voice": r"voice model loaded in ([\d.]+)s",
    "stt_loaded": r"STT model loaded in ([\d.]+)s",
    "stt_unloaded": r"STT model unloaded \(idle\)",
    "window": r"window opened",
    "error": r"\b(ERROR|Traceback)\b",
}


class Instance:
    """One running app, started by us, with its whole process tree monitored."""

    def __init__(self, app: AppSpec, prof: Profile, extra_env: dict, hz: float):
        self.app, self.prof = app, prof
        env = {k: v for k, v in os.environ.items()
               if not k.upper().startswith(("YAPPR_", "MURMUR_")) and "API_KEY" not in k.upper()}
        env.update({
            "YAPPR_DATA_DIR": str(prof.data),
            "YAPPR_TEST_CHORD": "ctrl+shift",
            "YAPPR_FAKE_MIC": str(prof.mic),
            "YAPPR_API_KEY": "test",
        })
        if app.kind == "python":  # run THIS checkout's yappr package, whatever the venv has installed
            env["PYTHONPATH"] = str(app.path)
        env.update(extra_env)
        self.env = env
        cmd, cwd = app.command()
        self.log = LogTail(prof.log)
        self.log.start()
        self.t_launch = time.perf_counter()
        self.p = subprocess.Popen(cmd, cwd=str(cwd), env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, creationflags=NO_WINDOW)
        self.mon = procmon.TreeMonitor(self.p.pid, hz=hz)
        self.t_started: float | None = None

    def wait_started(self, timeout: float = 90) -> float | None:
        r = self.log.wait_for(RX["started"], timeout, since=self.t_launch)
        if r:
            self.t_started = r[0]
            return r[0] - self.t_launch
        return None

    def alive(self) -> bool:
        return self.p.poll() is None

    def stop(self) -> list[str]:
        self.mon.stop()
        self.log.stop()
        killed = procmon.kill_tree(self.mon, self.p.pid)
        try:
            self.p.wait(10)
        except Exception:
            pass
        return killed


def foreign_app_processes(ours: set[int] = frozenset()) -> int:
    """How many yappr.exe / python.exe / pythonw.exe processes are running that this harness did not
    start (the owner's Yappr, other experiments' test instances, build tools...). Image names only, from
    one system snapshot: nothing else about those processes is read."""
    import os

    import winsys

    mine = set(ours) | {os.getpid()}
    return sum(1 for pid, p in winsys.snapshot().items()
               if pid not in mine and p.name.lower() in ("yappr.exe", "python.exe", "pythonw.exe"))


def new_profile_root(base: Path | None, tag: str) -> Path:
    root = Path(tempfile.mkdtemp(prefix=f"yappr-bench-{tag}-", dir=str(base) if base else None))
    return root
