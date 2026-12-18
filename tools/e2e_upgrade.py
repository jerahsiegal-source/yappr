"""End-to-end: a Python Yappr install updates itself to yappr.exe, on a throwaway install, with a local stand-in
for GitHub. Nothing touches the real install, data folder, Start Menu, start-with-Windows entry or credentials.

    python tools/e2e_upgrade.py <work dir> <yappr.exe> [--base f8eef60] [--bad]

What it does:
  1. "GitHub": a clone of this repository with tag v<version> on HEAD, and a local HTTP server answering the
     release lookups (latest + by tag) with yappr-windows-x64.zip and its SHA-256, built from <yappr.exe>.
     --bad serves a zip whose yappr.exe is not a working program, to check the old helper rolls back.
  2. The old install: a git clone at --base (the last Python version) with its own .venv (a fresh venv that
     borrows the dev checkout's installed packages through a .pth file, so nothing big is downloaded).
  3. A data folder with settings, history, dictionary, usage, a finished meeting and the welcome done, each file
     hashed first.
  4. Starts the old Python Yappr with fast update timers and waits: it finds the release, waits until idle,
     hands over to its update helper, which pulls the new code, runs the bridge's self-check and starts it;
     the bridge downloads and checks the zip, puts yappr.exe in the folder and starts it.
  5. Checks: yappr.exe runs from the install folder, the helper's result says ok (or rolled back with --bad),
     every data file is unchanged, the shortcut in the throwaway Start Menu now starts yappr.exe, and the
     app logged the update notification.
The environment keeps the test away from the person's own Yappr: its own data folder and single-instance lock,
APPDATA pointing at a throwaway folder (Start Menu), YAPPR_TEST_CREDENTIALS for the exe, the Ctrl+Alt test chord,
and an AI endpoint that doesn't exist (no dictation happens here).
"""
from __future__ import annotations

import argparse
import hashlib
import http.server
import io
import json
import os
import shutil
import subprocess
import sys
import threading
import time
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
DEV_VENV = REPO.parent / "Voice-to-text" / ".venv"
DETACHED = 0x00000008 | 0x00000200


def say(msg: str) -> None:
    print(time.strftime("%H:%M:%S"), msg, flush=True)


def git(cwd, *args, check=True) -> str:
    return subprocess.run(["git", "-C", str(cwd), *args], capture_output=True, text=True, check=check).stdout.strip()


def sha256(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def version() -> str:
    for line in (REPO / "yappr" / "__init__.py").read_text(encoding="utf-8").splitlines():
        if line.startswith("__version__"):
            return line.split("=")[1].strip().strip("\"'")
    raise SystemExit("no __version__")


class FakeGitHub:
    def __init__(self, tag: str, zip_bytes: bytes):
        self.hits: list[str] = []
        sha = hashlib.sha256(zip_bytes).hexdigest()
        files: dict[str, bytes] = {"/dl/yappr-windows-x64.zip": zip_bytes,
                                   "/dl/yappr-windows-x64.zip.sha256": f"{sha}  yappr-windows-x64.zip".encode()}
        fake = self

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                fake.hits.append(self.path)
                body = files.get(self.path)
                self.send_response(200 if body is not None else 404)
                self.send_header("Content-Length", str(len(body or b"")))
                self.end_headers()
                self.wfile.write(body or b"")

        self.srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.base = f"http://127.0.0.1:{self.srv.server_address[1]}"
        assets = [{"name": "yappr-windows-x64.zip", "browser_download_url": self.base + "/dl/yappr-windows-x64.zip",
                   "digest": "sha256:" + sha},
                  {"name": "yappr-windows-x64.zip.sha256",
                   "browser_download_url": self.base + "/dl/yappr-windows-x64.zip.sha256"}]
        rel = json.dumps({"tag_name": tag, "body": "- Yappr is now one program, yappr.exe.\n- Test release.",
                          "html_url": "https://example.invalid", "assets": assets}).encode()
        files["/releases/latest"] = rel
        files[f"/releases/tags/{tag}"] = rel
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()


def make_zip(exe: Path, bad: bool) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("yappr.exe", b"MZ this is not a program" if bad else exe.read_bytes())
        for name in ("install.ps1", "README.md", "LICENSE", "THIRD-PARTY-NOTICES.md", "CHANGELOG.md", "SECURITY.md"):
            if (REPO / name).exists():
                z.write(REPO / name, name)
        for lex in sorted((REPO / "crates" / "yappr-tts" / "data" / "lexicon").glob("*.lex")):
            z.write(lex, f"lexicons/{lex.name}")  # as tools/package.ps1 ships them
        for dll in sorted((REPO / "target" / "onnxruntime").glob("*.dll")):
            z.write(dll, dll.name)
    return buf.getvalue()


def seed_data(data: Path, meetings: Path) -> None:
    data.mkdir(parents=True)
    (data / ".onboarded").write_text("Welcome finished.\n")
    (data / "settings.json").write_text(json.dumps({
        "llm_provider": "openai", "llm_base_url": "http://127.0.0.1:9/v1", "llm_model": "fake",
        "meetings_dir": str(meetings), "read_voice": "bf_emma", "read_speed": 1.3, "retention_days": 365}, indent=2))
    (data / "dictionary.json").write_text(json.dumps([{"word": "Acme", "sounds_like": ["ack me"]}], indent=2))
    with (data / "history.jsonl").open("w", encoding="utf-8") as f:
        for i in range(3):
            f.write(json.dumps({"ts": f"2026-12-0{i + 1}T10:00:00+00:00", "raw": f"note {i}", "text": f"Note {i}.",
                                "method": "rules", "audio_s": 2.0, "stt_s": 0.3, "ready_s": 0.3, "pasted": True}) + "\n")
    (data / "usage.jsonl").write_text(json.dumps({"ts": "2026-12-01T10:00:00+00:00", "kind": "cleanup",
                                                  "model": "fake", "in": 100, "out": 20, "cost": 0.0}) + "\n")
    m = meetings / "2026-12-01 1000 Weekly sync"
    m.mkdir(parents=True)
    (m / "transcript.md").write_text("[00:00] Me: Hello.\n[00:02] Them: Hi.\n")
    (m / "summary.md").write_text("# Weekly sync\n\n- Said hello.\n")
    (m / "state.json").write_text(json.dumps({"finished": True, "chunks_done": 1}))


def snapshot(*dirs: Path) -> dict[str, str]:
    out = {}
    for d in dirs:
        for p in sorted(d.rglob("*")):
            if p.is_file() and p.name not in ("yappr.log",) and "update" not in p.relative_to(d).parts:
                out[str(p.relative_to(d.parent))] = sha256(p)
    return out


def wait_for(cond, timeout: float, what: str, every: float = 1.0):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        r = cond()
        if r:
            return r
        time.sleep(every)
    raise SystemExit(f"FAIL: timed out waiting for {what}")


def procs_under(root: Path) -> list[tuple[int, str]]:
    out = subprocess.run(["powershell", "-NoProfile", "-Command",
                          "Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath } | "
                          "ForEach-Object { \"$($_.ProcessId)`t$($_.ExecutablePath)`t$($_.CommandLine)\" }"],
                         capture_output=True, text=True).stdout
    mine = str(root).lower()
    res = []
    for ln in out.splitlines():
        parts = ln.split("\t")
        if len(parts) >= 2 and (mine in parts[1].lower() or (len(parts) > 2 and mine in parts[2].lower())):
            res.append((int(parts[0]), parts[1]))
    return res


def lnk_target(lnk: Path) -> str:
    ps = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:L);$s.TargetPath"
    return subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True,
                          env=dict(os.environ, L=str(lnk))).stdout.strip()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("work")
    ap.add_argument("exe")
    ap.add_argument("--base", default="f8eef60")
    ap.add_argument("--bad", action="store_true")
    a = ap.parse_args()
    work, exe = Path(a.work).resolve(), Path(a.exe).resolve()
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    tag = f"v{version()}"

    say(f"1. stand-in GitHub: clone of {git(REPO, 'rev-parse', '--short', 'HEAD')} tagged {tag}")
    up = work / "github"
    git(work, "clone", "--quiet", "--no-local", "--single-branch", str(REPO), str(up))
    git(up, "branch", "-f", "main", "HEAD")
    git(up, "tag", tag)
    fake = FakeGitHub(tag, make_zip(exe, a.bad))

    say(f"2. old install at {a.base}")
    install = work / "Yappr"
    git(work, "clone", "--quiet", "--no-local", "--branch", "main", str(up), str(install))
    git(install, "reset", "--quiet", "--hard", a.base)
    (install / ".yappr-update").write_text("releases")
    base_python = [ln.split("=", 1)[1].strip() for ln in (DEV_VENV / "pyvenv.cfg").read_text().splitlines()
                   if ln.startswith("executable")][0]
    subprocess.run([base_python, "-m", "venv", str(install / ".venv")], check=True)
    (install / ".venv" / "Lib" / "site-packages" / "yappr-e2e-deps.pth").write_text(
        str(DEV_VENV / "Lib" / "site-packages") + "\n")
    appdata = work / "appdata"
    lnk = appdata / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "Yappr.lnk"
    lnk.parent.mkdir(parents=True)
    ps = ("$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:L);$s.TargetPath=$env:T;"
          "$s.Arguments='-m yappr';$s.WorkingDirectory=$env:W;$s.Save()")
    subprocess.run(["powershell", "-NoProfile", "-Command", ps], check=True,
                   env=dict(os.environ, L=str(lnk), T=str(install / ".venv" / "Scripts" / "pythonw.exe"), W=str(install)))

    say("3. data folder")
    data, meetings = work / "data", work / "meetings"
    seed_data(data, meetings)
    before = snapshot(data, meetings)

    # win+shift: a chord nobody presses, so test runs on this PC driving Ctrl+Alt or Ctrl+Shift can't start a
    # dictation here; and a fake mic, so nothing could ever record the room.
    env = dict(os.environ, YAPPR_DATA_DIR=str(data), APPDATA=str(appdata), YAPPR_TEST_CHORD="win+shift",
               YAPPR_FAKE_MIC=str(REPO / "crates" / "yappr-asr" / "tests" / "data" / "short.wav"),
               YAPPR_TEST_CREDENTIALS="ClaudeWLup", YAPPR_UPDATE_URL=str(up),
               YAPPR_UPDATE_RELEASES_URL=fake.base + "/releases/latest",
               YAPPR_UPDATE_EDGE_URL=fake.base + "/releases/tags/edge",
               YAPPR_UPDATE_FIRST_CHECK_S="5", YAPPR_UPDATE_EVERY_S="30", YAPPR_UPDATE_IDLE_S="10",
               YAPPR_UPDATE_POLL_S="2", YAPPR_UPDATE_HEALTHY_WAIT_S="240", YAPPR_API_KEY="e2e-fake",
               YAPPR_ESPEAK_DIR=str(DEV_VENV / "Lib" / "site-packages" / "espeakng_loader"))
    say("4. starting the old Python Yappr")
    t0 = time.monotonic()
    subprocess.Popen([str(install / ".venv" / "Scripts" / "pythonw.exe"), "-m", "yappr"], cwd=str(install), env=env,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                     creationflags=DETACHED)
    log = data / "yappr.log"
    wait_for(lambda: log.exists() and "Yappr started" in log.read_text(encoding="utf-8", errors="replace"), 120,
             "the old app to start")
    say("   old app started; waiting for the update")
    state = data / "update" / hashlib.sha1(str(install).lower().encode()).hexdigest()[:10]
    helper_log = state / "helper.log"

    def logged(text: str) -> bool:
        return log.exists() and text in log.read_text(encoding="utf-8", errors="replace")

    def helper_says(text: str) -> bool:
        return helper_log.exists() and text in helper_log.read_text(encoding="utf-8", errors="replace")

    if a.bad:
        wait_for(lambda: helper_says("going back") or helper_says("rolled back") or helper_says("update done"), 900,
                 "the helper to finish", 2)
        wait_for(lambda: logged("notify: Yappr couldn't update"), 300, "the old app's failure notification", 2)
        say("   helper log:\n      " + "\n      ".join(helper_log.read_text(encoding="utf-8").splitlines()[-8:]))
        head = git(install, "rev-parse", "HEAD")
        ok = helper_says("going back") and head.startswith(git(REPO, "rev-parse", a.base))
        py_back = wait_for(lambda: [p for p in procs_under(install) if p[1].lower().endswith("pythonw.exe")], 180,
                           "the old app to be back")
        bad = list(state.glob("bad*"))
        say(f"   folder back at {head[:10]}; old app running again: {bool(py_back)}; bad-versions file: {[b.name for b in bad]}")
        after = snapshot(data, meetings)
        changed = [k for k in before if before[k] != after.get(k)]
        say(f"   data files changed: {changed}")
        stop(install)
        print("RESULT:", "PASS" if ok and py_back and not changed else "FAIL", f"({time.monotonic() - t0:.0f}s)")
        return 0 if ok and py_back and not changed else 1

    exe_in = install / "yappr.exe"
    wait_for(lambda: [p for p in procs_under(install) if p[1].lower() == str(exe_in).lower()], 900,
             "yappr.exe to run from the install folder", 2)
    say(f"   yappr.exe is running from the install folder after {time.monotonic() - t0:.0f}s")
    wait_for(lambda: helper_says("update done"), 300, "the helper to finish", 2)
    say("   helper log:\n      " + "\n      ".join(helper_log.read_text(encoding="utf-8").splitlines()[-6:]))
    wait_for(lambda: logged("notify: Yappr updated to"), 120, "yappr.exe's update notification", 2)
    time.sleep(5)
    after = snapshot(data, meetings)
    changed = [k for k in before if before[k] != after.get(k)]
    missing = [k for k in before if k not in after]
    target = lnk_target(lnk)
    running = procs_under(install)
    pythons = [p for p in running if "python" in p[1].lower()]
    say(f"   head: {git(install, 'rev-parse', '--short', 'HEAD')} (tag {tag})")
    say(f"   data files changed: {changed}; missing: {missing}; new: {sorted(set(after) - set(before))}")
    say(f"   Start Menu shortcut -> {target}")
    say(f"   processes from the install: {[Path(p[1]).name for p in running]}")
    tail = [ln for ln in log.read_text(encoding="utf-8", errors="replace").splitlines()
            if any(w in ln.lower() for w in ("updat", "bridge", "started", "start-with-windows", "notify"))]
    say("   log:\n      " + "\n      ".join(tail[-25:]))
    say(f"   stand-in GitHub requests: {fake.hits}")
    ok = not changed and not missing and target.lower() == str(exe_in).lower() and not pythons
    stop(install)
    print("RESULT:", "PASS" if ok else "FAIL", f"({time.monotonic() - t0:.0f}s)")
    return 0 if ok else 1


def stop(install: Path) -> None:
    for pid, _ in procs_under(install):
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)


if __name__ == "__main__":
    sys.exit(main())
