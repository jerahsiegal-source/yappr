"""Automatic updates from GitHub.

Yappr runs straight from a git clone (install.ps1 installs it in editable mode), so updating means
moving that clone to a newer commit. Each install folder says how it updates in a small file,
`.yappr-update`, which install.ps1 writes and git ignores:

- `releases` (the default): follow published GitHub releases. A release is only published after the
  tests pass (.github/workflows/release.yml).
- `main`: follow every change merged to main. For the owner's own daily copy.
- `off`: never check.

A copy is only ever moved forward, and only when it is exactly a copy of upstream: no local edits, no
commits of its own, on `main` or at a release. Anything else (a fork with changes, a feature branch, a
folder without the file, a zip download) is left alone and just told that a new version is out.

The check fetches from the original repository (not `origin`), so a fork without changes updates too.
Nothing is sent except the normal git fetch and, for releases, GitHub's "latest release" lookup.

Installing happens in yappr/update_helper.py, after the app has quit and only while nobody is using it.
"""
from __future__ import annotations

import json
import logging
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.request
from dataclasses import dataclass
from hashlib import sha1
from pathlib import Path

from . import __version__
from .config import getenv

log = logging.getLogger(__name__)

REPO = "jerahsiegal-source/yappr"
UPSTREAM_URL = f"https://github.com/{REPO}.git"
RELEASES_API = f"https://api.github.com/repos/{REPO}/releases/latest"
RELEASES_PAGE = f"https://github.com/{REPO}/releases"
CHANNEL_FILE = ".yappr-update"
CHANNELS = ("releases", "main", "off")
NO_WINDOW = 0x08000000
DETACHED = 0x00000008 | 0x00000200



def _env_s(name: str, default: float) -> float:
    """Timings can be shortened for end-to-end tests (YAPPR_UPDATE_*_S)."""
    try:
        return float(getenv(name) or default)
    except ValueError:
        return default


FIRST_CHECK_S = _env_s("YAPPR_UPDATE_FIRST_CHECK_S", 120)  # after startup, so a check never slows it down
CHECK_EVERY_S = _env_s("YAPPR_UPDATE_EVERY_S", 4 * 3600)
IDLE_FOR_S = _env_s("YAPPR_UPDATE_IDLE_S", 120)  # no hotkey for this long before an automatic update installs
IDLE_POLL_S = _env_s("YAPPR_UPDATE_POLL_S", 20)


def install_root() -> Path:
    return Path(__file__).resolve().parents[1]


def upstream_url() -> str:
    return getenv("YAPPR_UPDATE_URL") or UPSTREAM_URL  # tests: a local repo standing in for GitHub


def releases_url() -> str:
    return getenv("YAPPR_UPDATE_RELEASES_URL") or RELEASES_API


def read_channel(root: Path) -> str | None:
    try:
        v = (root / CHANNEL_FILE).read_text(encoding="utf-8").strip().lower()
    except OSError:
        return None
    return v if v in CHANNELS else None


def state_dir(data: Path, root: Path) -> Path:
    """Per install folder, since a daily copy and a dev folder can share one data folder."""
    return data / "update" / sha1(str(root).lower().encode()).hexdigest()[:10]


def version_tuple(v: str) -> tuple:
    out = []
    for part in v.lstrip("vV").split("."):
        m = re.match(r"\d+", part)  # "10-beta2" -> 10
        out.append(int(m.group()) if m else 0)
    return tuple(out)


@dataclass
class Check:
    status: str  # "update" | "notify" | "up-to-date" | "off" | "error"
    current: str = ""
    target: str = ""  # commit to move to (status "update")
    label: str = ""  # the new version, in words: "0.2.0" or "main a1b2c3d"
    notes: str = ""  # what changed, short
    reason: str = ""  # why it is notify-only, or what went wrong
    branch: str = ""  # the branch being moved forward ("" = a detached checkout)
    link: str = RELEASES_PAGE
    head: str = ""  # the commit the copy was on at the check: the install only goes ahead if it still is


class Git:
    def __init__(self, root: Path):
        self.root = root

    def run(self, *args: str, timeout: float = 90) -> subprocess.CompletedProcess:
        return subprocess.run(["git", "-C", str(self.root), *args], capture_output=True, text=True,
                              timeout=timeout, creationflags=NO_WINDOW, stdin=subprocess.DEVNULL)

    def out(self, *args: str, timeout: float = 90) -> str:
        r = self.run(*args, timeout=timeout)
        if r.returncode != 0:
            raise RuntimeError(f"git {args[0]}: {(r.stderr or '').strip()[:300]}")
        return r.stdout.strip()

    def ok(self, *args: str) -> bool:
        return self.run(*args).returncode == 0


def latest_release(url: str | None = None) -> dict | None:
    """GitHub's latest published release ({tag_name, body, ...}), or None if there isn't one yet."""
    req = urllib.request.Request(url or releases_url(), headers={
        "User-Agent": "Yappr-updater", "Accept": "application/vnd.github+json"})
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            data = json.loads(r.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        raise
    if not isinstance(data, dict) or not str(data.get("tag_name", "")).startswith("v"):
        return None
    return data


def short_notes(text: str, limit: int = 160) -> str:
    lines = [ln.strip().lstrip("-*• ").strip() for ln in (text or "").splitlines()]
    lines = [ln for ln in lines if ln and not ln.startswith("#")]
    s = "; ".join(lines)
    return s if len(s) <= limit else s[: limit - 1].rstrip("; ,") + "…"


def check(root: Path, data: Path, channel: str | None = "") -> Check:
    """What would an update do for this folder right now? Fetches, never changes the checkout."""
    if channel == "":
        channel = read_channel(root)
    if channel == "off":
        return Check("off")
    if not (root / ".git").exists():
        return _check_no_git()
    g = Git(root)
    head = g.out("rev-parse", "HEAD")
    current = g.run("describe", "--tags", "--always").stdout.strip() or head[:7]
    url = upstream_url()
    if channel == "main":
        g.out("fetch", "--quiet", "--no-tags", url, "+refs/heads/main:refs/yappr-update/main", timeout=180)
        target = g.out("rev-parse", "refs/yappr-update/main")
        label = f"main {target[:7]}"
        notes = ""
    else:
        rel = latest_release()
        if rel is None:
            return Check("up-to-date", current, reason="no releases yet")
        tag = rel["tag_name"]
        g.out("fetch", "--quiet", "--no-tags", url, f"refs/tags/{tag}:refs/tags/{tag}", timeout=180)
        target = g.out("rev-parse", f"refs/tags/{tag}^{{commit}}")
        label = tag.lstrip("v")
        notes = short_notes(rel.get("body", ""))
    if target == head or g.ok("merge-base", "--is-ancestor", target, head):
        return Check("up-to-date", current)
    if target in _bad_versions(data, root):
        return Check("up-to-date", current, reason=f"{label} didn't work here before; waiting for the next one")
    if channel == "main" and not notes:
        subjects = g.out("log", "--no-merges", "--format=%s", "-n", "3", f"{head}..{target}").splitlines()
        notes = short_notes("\n".join(subjects))
    found = Check("notify", current, target, label, notes, head=head)
    branch = g.run("symbolic-ref", "-q", "--short", "HEAD").stdout.strip()
    if channel is None:
        found.reason = "this copy isn't set up for automatic updates (run install.ps1 once)"
    elif not g.ok("merge-base", "--is-ancestor", head, target):
        found.reason = "this copy has changes of its own"
    elif g.out("status", "--porcelain", "--untracked-files=no"):
        found.reason = "this copy has local edits"
    elif branch and branch != "main":
        found.reason = f"this copy is on the branch {branch}"
    else:
        found.status, found.branch = "update", branch
    return found


def _check_no_git() -> Check:
    rel = latest_release()
    if rel is None or version_tuple(rel["tag_name"]) <= version_tuple(__version__):
        return Check("up-to-date", __version__)
    return Check("notify", __version__, label=rel["tag_name"].lstrip("v"), notes=short_notes(rel.get("body", "")),
                 reason="this copy was downloaded without git", link=rel.get("html_url") or RELEASES_PAGE)


def _bad_versions(data: Path, root: Path) -> list[str]:
    try:
        return json.loads((state_dir(data, root) / "bad-versions.json").read_text(encoding="utf-8"))
    except Exception:
        return []


def start_helper(root: Path, data: Path, found: Check) -> None:
    """Hand the update to a copy of update_helper.py, which waits for this process to exit.

    The plan carries the commit and branch the check saw, so if anything was committed or switched since
    (an update can wait hours for Yappr to be idle), the helper leaves the folder alone."""
    st = state_dir(data, root)
    st.mkdir(parents=True, exist_ok=True)
    helper = st / "helper.py"
    shutil.copyfile(Path(__file__).with_name("update_helper.py"), helper)
    exe = Path(sys.executable)
    py = exe.with_name("python.exe") if exe.with_name("python.exe").exists() else exe
    pyw = exe.with_name("pythonw.exe") if exe.with_name("pythonw.exe").exists() else exe
    plan = {"root": str(root), "state_dir": str(st), "old": found.head, "new": found.target, "branch": found.branch,
            "label": found.label, "notes": found.notes, "python": str(py), "pythonw": str(pyw),
            "wait_pid": os.getpid(), "mutex": _instance_name()}
    (st / "plan.json").write_text(json.dumps(plan, indent=2), encoding="utf-8")
    subprocess.Popen([str(pyw), "-I", str(helper), str(st / "plan.json")], cwd=str(st),
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                     creationflags=DETACHED)


def _instance_name() -> str:
    from .app import instance_name

    return instance_name()


def take_last_result(data: Path, root: Path) -> dict | None:
    """The outcome of the update that just ran (once), for the tray message."""
    f = state_dir(data, root) / "last-update.json"
    try:
        r = json.loads(f.read_text(encoding="utf-8"))
        f.unlink()
        return r
    except Exception:
        return None


def mark_healthy(data: Path, root: Path) -> bool:
    """Tell the update helper that the version it started is up and running. True if a helper started us."""
    nonce = os.environ.pop("YAPPR_UPDATE_NONCE", None)  # popped: the window and later helpers mustn't reuse it
    if not nonce:
        return False
    st = state_dir(data, root)
    st.mkdir(parents=True, exist_ok=True)
    (st / f"healthy-{nonce}").write_text("ok", encoding="utf-8")
    return True


class Updater:
    """Checks in the background and installs when Yappr isn't in use.

    `app` provides: store, data, busy() -> bool, idle_for() -> seconds since the last hotkey,
    notify(title, text), and begin_update() -> bool (stops the app for the helper, or False if it got busy).
    """

    def __init__(self, app, root: Path | None = None):
        self.app = app
        self.root = root or install_root()
        self.lock = threading.Lock()
        self.pending: Check | None = None
        self.manual = False
        self.notified: set[str] = set()
        self._wake = threading.Event()

    def start(self) -> None:
        threading.Thread(target=self._loop, name="updater", daemon=True).start()

    def check_now(self) -> None:
        """Tray: check right away, say what was found, and install as soon as Yappr is free."""
        threading.Thread(target=self._check, args=(True,), name="update-check", daemon=True).start()

    def _loop(self) -> None:
        for name in ("YAPPR_UPDATE_URL", "YAPPR_UPDATE_RELEASES_URL"):
            if getenv(name):
                log.warning("updates come from %s=%s, not GitHub", name, getenv(name))
        self._wake.wait(FIRST_CHECK_S)  # a Check now in the first minutes isn't held up by this wait
        self._wake.clear()
        last = None  # not 0.0: on Windows time.monotonic() counts from boot, so the first check would wait 4 h after it
        while True:
            if self.app.store.settings.auto_update and (last is None or time.monotonic() - last >= CHECK_EVERY_S):
                last = time.monotonic()
                self._check(False)
            if self.pending is not None:
                self._try_install()
            self._wake.wait(IDLE_POLL_S)
            self._wake.clear()

    def _check(self, manual: bool) -> None:
        # a background check already running is skipped, but a click waits for it and then checks and answers
        if not self.lock.acquire(blocking=manual, timeout=300 if manual else -1):
            return
        try:
            found = check(self.root, self.app.data, "" if manual or self.app.store.settings.auto_update else "off")
            if manual and found.status == "off":  # the folder says off: say so instead of silently doing nothing
                self.app.notify("Updates are off", "This copy of Yappr is set not to update (.yappr-update says off).")
                return
        except Exception as e:
            log.warning("update check failed: %s", e)
            if manual:
                self.app.notify("Couldn't check for updates", "Check your internet connection and try again.")
            return
        finally:
            self.lock.release()
        log.info("update check: %s %s %s", found.status, found.label, found.reason)
        if found.status == "update":
            self.pending, self.manual = found, self.manual or manual
            if manual:
                self.app.notify(f"Yappr {found.label} is ready",
                                "It installs as soon as you're not dictating, reading aloud or taking notes.")
            self._wake.set()
        elif found.status == "notify":
            if manual or found.label not in self.notified:
                self.notified.add(found.label)
                self.app.notify(f"Yappr {found.label} is out",
                                f"Not installed automatically: {found.reason}. Get it at {found.link}")
        elif manual:
            self.app.notify("Yappr is up to date", f"You have {found.current}." if found.current else "")

    def _try_install(self) -> None:
        found = self.pending
        if found is None or self.app.busy():
            return
        if not self.manual and self.app.idle_for() < IDLE_FOR_S:
            return
        if not self.manual and not self.app.store.settings.auto_update:
            self.pending = None
            return
        if not self.app.begin_update():
            return  # got busy at the last moment; try again on the next poll
        try:
            start_helper(self.root, self.app.data, found)
            log.info("updating to %s (%s)", found.label, found.target[:10])
        except Exception:
            log.exception("could not start the update")
            self.app.cancel_update()
            self.pending = None
            return
        self.app.finish_for_update()
