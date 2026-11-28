"""Installs a Yappr update after the app has quit, and goes back to the old version if the new one fails.

Standard library only, on purpose. The app copies this file somewhere outside the install folder and runs
the copy (see yappr/updater.py), so the code doing the switch and any undo is the version that was already
known to work, not the new one being tried.

    python -I helper.py <plan.json>

The plan says which folder to update, the commit it is on now (`old`) and the one to move to (`new`).
Steps: wait for the app to exit; move to `new`; install dependencies if pyproject.toml changed; run
`python -m yappr --selfcheck`; start Yappr and wait for it to say it is running. If any step fails, move
back to `old` (and its dependencies), start that, and remember `new` as a bad version so it isn't tried
again. The outcome goes to last-update.json, which the app shows as a tray message on its next start.
"""
from __future__ import annotations

import ctypes
import json
import os
import subprocess
import sys
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path

NO_WINDOW = 0x08000000  # CREATE_NO_WINDOW
DETACHED = 0x00000008 | 0x00000200  # DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
HEALTHY_WAIT_S = float(os.environ.get("YAPPR_UPDATE_HEALTHY_WAIT_S") or 120)


class Step(Exception):
    """A step failed; the message says which, in words for the log and the tray message."""


class NotNow(Exception):
    """The folder isn't as planned (changed or edited since the check): leave it exactly as it is."""


def mutex_held(name: str) -> bool:
    """Is a Yappr already running (someone started it while the update ran)?"""
    if not name:
        return False
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.OpenMutexW.restype = ctypes.c_void_p
    h = k32.OpenMutexW(0x00100000, False, name)  # SYNCHRONIZE
    if h:
        k32.CloseHandle(ctypes.c_void_p(h))
        return True
    return False


class Helper:
    def __init__(self, plan: dict):
        self.p = plan
        self.root = Path(plan["root"])
        self.state = Path(plan["state_dir"])
        self.state.mkdir(parents=True, exist_ok=True)
        self.logf = open(self.state / "helper.log", "a", encoding="utf-8")

    # ------------------------------------------------------------ small tools
    def log(self, msg: str) -> None:
        self.logf.write(f"{datetime.now().isoformat(timespec='seconds')} {msg}\n")
        self.logf.flush()

    def run(self, args: list[str], timeout: float, what: str) -> str:
        try:
            r = subprocess.run(args, cwd=str(self.root), capture_output=True, text=True, timeout=timeout,
                               creationflags=NO_WINDOW, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            raise Step(f"{what} took too long")
        except OSError as e:
            raise Step(f"{what} could not run ({e})")
        if r.returncode != 0:
            self.log(f"{what} failed ({r.returncode}): {(r.stderr or r.stdout)[-2000:]}")
            raise Step(f"{what} failed")
        return r.stdout

    def git(self, *args: str, what: str = "git") -> str:
        return self.run(["git", "-C", str(self.root), *args], 120, what).strip()

    def head(self) -> str:
        return self.git("rev-parse", "HEAD")

    def clean(self) -> bool:
        return self.git("status", "--porcelain", "--untracked-files=no") == ""

    def branch(self) -> str:
        """The branch checked out, or "" for a detached checkout."""
        r = subprocess.run(["git", "-C", str(self.root), "symbolic-ref", "-q", "--short", "HEAD"],
                           capture_output=True, text=True, creationflags=NO_WINDOW)
        return r.stdout.strip() if r.returncode == 0 else ""

    # ------------------------------------------------------------ steps
    def wait_for_app_exit(self) -> None:
        pid = int(self.p.get("wait_pid") or 0)
        if not pid:
            return
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.OpenProcess.restype = ctypes.c_void_p
        h = k32.OpenProcess(0x00100000, False, pid)  # SYNCHRONIZE
        if not h:
            return  # already gone
        try:
            if k32.WaitForSingleObject(ctypes.c_void_p(h), 180_000) != 0:  # WAIT_OBJECT_0
                raise Step("Yappr didn't close")
        finally:
            k32.CloseHandle(ctypes.c_void_p(h))

    def switch(self, target: str, back: bool = False) -> None:
        """Move the folder to `target`: fast-forward the branch, or move a detached checkout.

        Going forward is only ever a fast-forward, so no commit can be dropped. Only the undo of our own
        move (`back`) uses `reset --keep`, which refuses rather than overwrite anything changed in between."""
        if self.head() == target:
            return
        if not self.clean():
            raise Step("the folder has local edits")
        if self.p.get("branch"):
            if back:
                self.git("reset", "--keep", "--quiet", target, what="Going back to the old code")
            else:
                self.git("merge", "--ff-only", "--quiet", target, what="Getting the new code")
        else:
            self.git("checkout", "--quiet", "--detach", target, what="Getting the new code")
        if self.head() != target:
            raise Step("the code didn't change over")

    def deps_changed(self, a: str, b: str) -> bool:
        r = subprocess.run(["git", "-C", str(self.root), "diff", "--quiet", a, b, "--", "pyproject.toml"],
                           capture_output=True, creationflags=NO_WINDOW)
        return r.returncode != 0

    def install_deps(self) -> None:
        self.log("installing dependencies")
        self.run([self.p["python"], "-m", "pip", "install", "--quiet", "--disable-pip-version-check",
                  "-e", str(self.root)], 1800, "Installing what the new version needs")

    def selfcheck(self) -> None:
        self.run([self.p["python"], "-m", "yappr", "--selfcheck"], 300, "The new version's self-check")

    def already_running(self) -> bool:
        if mutex_held(self.p.get("mutex", "")):
            self.log("Yappr was started by someone else meanwhile; leaving it running")
            return True
        return False

    def launch_and_wait(self) -> None:
        if self.already_running():
            return
        nonce = uuid.uuid4().hex
        marker = self.state / f"healthy-{nonce}"
        env = dict(os.environ, YAPPR_UPDATE_NONCE=nonce)
        proc = subprocess.Popen([self.p["pythonw"], "-m", "yappr"], cwd=str(self.root), env=env,
                                stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                creationflags=DETACHED)
        deadline = time.monotonic() + HEALTHY_WAIT_S
        while time.monotonic() < deadline:
            if marker.exists():
                marker.unlink(missing_ok=True)
                return
            if proc.poll() is not None:
                if self.already_running():  # it stepped aside for a Yappr started meanwhile
                    return
                raise Step("Yappr closed right after starting")
            time.sleep(0.5)
        # the venv's pythonw is a launcher with the real Yappr as its child: end both
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)], capture_output=True, creationflags=NO_WINDOW)
        raise Step("Yappr didn't finish starting")

    def write_result(self, **result) -> None:
        result["at"] = datetime.now(timezone.utc).isoformat(timespec="seconds")
        tmp = self.state / "last-update.tmp"
        tmp.write_text(json.dumps(result, indent=2), encoding="utf-8")
        tmp.replace(self.state / "last-update.json")

    def remember_bad(self, sha: str) -> None:
        f = self.state / "bad-versions.json"
        try:
            bad = json.loads(f.read_text(encoding="utf-8"))
        except Exception:
            bad = []
        if sha not in bad:
            bad.append(sha)
        f.write_text(json.dumps(bad), encoding="utf-8")

    # ------------------------------------------------------------ the whole thing
    def run_update(self) -> int:
        old, new, label = self.p["old"], self.p["new"], self.p.get("label", "")
        self.log(f"update {old[:10]} -> {new[:10]} ({label})")
        try:
            self.wait_for_app_exit()
        except Step as e:
            self.log(f"stopped: {e}")  # the old app is still running; nothing was changed
            return 1
        if self.already_running():  # started again before we got going: don't change code under it
            return self.leave_alone(old, new, label, "Yappr was started again before the update")
        try:
            if self.head() != old:
                raise NotNow("the folder changed since the update was planned")
            if self.branch() != (self.p.get("branch") or ""):
                raise NotNow("the folder is on another branch than when the update was planned")
            if not self.clean():
                raise NotNow("the folder has local edits")
        except (NotNow, Step) as e:
            return self.leave_alone(old, new, label, str(e))
        try:
            self.switch(new)
        except Exception as e:  # git refused (e.g. an untracked file in the way), or moved part way
            reason = str(e) if isinstance(e, Step) else repr(e)
            try:
                moved = self.head() == new
            except Exception:
                moved = True  # can't tell: treat it as moved, so the known-good version comes back
            if moved:
                return self.roll_back(old, new, label, reason)
            return self.leave_alone(old, new, label, reason)
        try:
            if self.deps_changed(old, new):
                self.install_deps()
            self.selfcheck()
            self.launch_and_wait()
        except Exception as e:
            reason = str(e) if isinstance(e, Step) else f"unexpected error: {e!r}"
            self.log(f"update failed: {reason}; going back to {old[:10]}")
            return self.roll_back(old, new, label, reason)
        self.write_result(ok=True, old=old, new=new, label=label, notes=self.p.get("notes", ""))
        self.log("update done")
        return 0

    def leave_alone(self, old: str, new: str, label: str, reason: str) -> int:
        """Not installed, and nothing in the folder was changed. Not a bad version: try again next time."""
        self.log(f"not updating: {reason}; folder left as it is")
        self.write_result(ok=False, old=old, new=new, label=label, reason=reason, skipped=True)
        try:
            self.launch_and_wait()
        except Exception as e:
            self.log(f"Yappr did not start again: {e}")
        return 1

    def roll_back(self, old: str, new: str, label: str, reason: str) -> int:
        """The new version itself failed (dependencies, self-check or start): go back to `old`."""
        self.remember_bad(new)
        back = False
        try:
            here = self.head()
            if here == new:  # only ever undo our own move, never anything else
                self.switch(old, back=True)
                if self.deps_changed(old, new):
                    self.install_deps()
                back = True
            else:
                self.log(f"not going back: the folder is on {here[:10]}, not the new version")
        except Exception as e:
            self.log(f"could not go back: {e}")
        self.write_result(ok=False, old=old, new=new, label=label, reason=reason, rolled_back=back)
        try:
            self.launch_and_wait()
            self.log("old version running again")
        except Exception as e:
            self.log(f"old version did not start: {e}")
        return 2


def main(argv: list[str]) -> int:
    plan = json.loads(Path(argv[1]).read_text(encoding="utf-8"))
    return Helper(plan).run_update()


if __name__ == "__main__":
    sys.exit(main(sys.argv))
