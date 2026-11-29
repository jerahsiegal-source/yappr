"""End-to-end checks for automatic updates, on a throwaway install next to (not instead of) the real Yappr.

    python tools/e2e_update.py start <install> <data> <up repo> [channel]   start the test copy
    python tools/e2e_update.py publish <up repo> <message> [file=text ...]  commit a change to the stand-in GitHub
    python tools/e2e_update.py release <up repo> <data> <tag> [notes]       tag it and "publish" the release
    python tools/e2e_update.py wait <data> <regex> [timeout s]               wait for a line in yappr.log
    python tools/e2e_update.py js <data> <code>                              run JavaScript in the test copy's window
    python tools/e2e_update.py stop <install>                                end the test copy

<install> is a git clone with its own .venv; <up repo> is a local repo standing in for GitHub; <data> is the
test copy's data folder. The test copy uses the Ctrl+Shift test chord, its own data folder and its own
single-instance lock, so the real Yappr (and Wispr Flow on Ctrl+Win) keep running untouched.
"""
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
DETACHED = 0x00000008 | 0x00000200


def git(cwd, *args):
    return subprocess.run(["git", "-C", str(cwd), *args], capture_output=True, text=True, check=True).stdout.strip()


def env_for(install: Path, data: Path, up: Path) -> dict:
    test = REPO.parent / "Voice-to-text" / "data" / "test"  # the dev folder's recordings (not in git)
    return dict(os.environ, YAPPR_DATA_DIR=str(data), YAPPR_TEST_CHORD="ctrl+shift",
                YAPPR_FAKE_MIC=str(test / "dictation30.wav"), YAPPR_FAKE_MEETING=str(test / "meet3"),
                YAPPR_UPDATE_URL=str(up), YAPPR_UPDATE_RELEASES_URL=(data.parent / "latest.json").as_uri(),
                YAPPR_UPDATE_FIRST_CHECK_S="5", YAPPR_UPDATE_EVERY_S="15", YAPPR_UPDATE_IDLE_S="10",
                YAPPR_UPDATE_POLL_S="2", YAPPR_WINDOW_TEST_DIR=str(data.parent / "drive"),
                YAPPR_API_KEY="e2e-fake", YAPPR_TEST_OPEN_WINDOW="settings")  # with the settings below: tools/fake_llm.py, never the owner's AI key


def procs(install: Path) -> list[int]:
    """Python processes running from this install's .venv (the app, its hotkey host and window)."""
    out = subprocess.run(["powershell", "-NoProfile", "-Command",
                          "Get-CimInstance Win32_Process -Filter \"Name like 'python%'\" | "
                          "ForEach-Object { \"$($_.ProcessId)`t$($_.ExecutablePath)`t$($_.CommandLine)\" }"],
                         capture_output=True, text=True).stdout
    mine = str(install).lower()
    return [int(ln.split("\t")[0]) for ln in out.splitlines()
            if mine in ln.lower() and "update_helper" not in ln and "helper.py" not in ln]


def main():
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "start":
        install, data, up = Path(args[0]), Path(args[1]), Path(args[2])
        data.mkdir(parents=True, exist_ok=True)
        (data / ".onboarded").write_text("test\n")
        s = data / "settings.json"
        if not s.exists():  # AI goes to tools/fake_llm.py on port 8765: the test copy never uses the owner's key
            s.write_text(json.dumps({"llm_provider": "openai", "llm_base_url": "http://127.0.0.1:8765/v1",
                                     "llm_model": "fake", "meetings_dir": str(data.parent / "meetings")}))
        if len(args) > 3:
            (install / ".yappr-update").write_text(args[3])
        subprocess.Popen([str(install / ".venv" / "Scripts" / "pythonw.exe"), "-m", "yappr"], cwd=str(install),
                         env=env_for(install, data, up), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                         stderr=subprocess.DEVNULL, creationflags=DETACHED)
        print("started")
    elif cmd == "publish":
        up, msg = Path(args[0]), args[1]
        for kv in args[2:]:
            name, text = kv.split("=", 1)
            (up / name).parent.mkdir(parents=True, exist_ok=True)
            (up / name).write_text(text.replace("\\n", "\n"), encoding="utf-8")
        git(up, "add", "-A")
        git(up, "-c", "user.name=e2e", "-c", "user.email=e2e@example.com", "commit", "-q", "-m", msg)
        print(git(up, "rev-parse", "HEAD"))
    elif cmd == "release":
        up, data, tag = Path(args[0]), Path(args[1]), args[2]
        git(up, "tag", tag)
        (data.parent / "latest.json").write_text(json.dumps(
            {"tag_name": tag, "body": args[3] if len(args) > 3 else "", "html_url": "https://example.invalid"}))
        print(git(up, "rev-parse", f"{tag}^{{commit}}"))
    elif cmd == "wait":
        log, pat = Path(args[0]) / "yappr.log", re.compile(args[1])
        end = time.time() + float(args[2] if len(args) > 2 else 120)
        while time.time() < end:
            if log.exists():
                for ln in log.read_text(encoding="utf-8", errors="replace").splitlines():
                    if pat.search(ln):
                        print(ln)
                        return
            time.sleep(0.5)
        sys.exit(f"timed out waiting for {args[1]!r}")
    elif cmd == "js":
        drive = Path(args[0]).parent / "drive"
        drive.mkdir(exist_ok=True)
        name = str(time.time_ns())
        (drive / f"{name}.js").write_text(args[1], encoding="utf-8")
        out, end = drive / f"{name}.out", time.time() + 30
        while time.time() < end:
            if out.exists():
                print(json.loads(out.read_text(encoding="utf-8"))["value"])
                out.unlink()
                return
            time.sleep(0.1)
        sys.exit("window didn't answer")
    elif cmd == "stop":
        for pid in procs(Path(args[0])):
            subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
        print("stopped")


if __name__ == "__main__":
    main()
