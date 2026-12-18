"""`pythonw -m yappr` on a copy that used to run the Python app: get yappr.exe once, then start it.

Old Python Yappr updates itself by fast-forwarding its git folder to the new release, then starting
`pythonw -m yappr` and waiting for the new version to say it is running. That command now lands here:

1. If this folder has no yappr.exe yet (or an older one), download the release's `yappr-windows-x64.zip`
   from GitHub, check its SHA-256, and unpack it into this folder.
2. Point the Start Menu shortcut at yappr.exe (start-with-Windows is moved by yappr.exe itself).
3. Start yappr.exe with the same environment (so it can tell the update helper it is running), and wait until
   it holds Yappr's single-instance lock. If it doesn't start, exit with an error: the old update helper then
   puts the previous version back, exactly as for any failed update.

Nothing else is sent anywhere, and nothing of the user's data is touched: yappr.exe reads the same settings,
keys, dictionary, history and notes.
"""
from __future__ import annotations

import ctypes
import hashlib
import json
import os
import subprocess
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

from . import __version__

REPO = "jerahsiegal-source/yappr"
ASSET = "yappr-windows-x64.zip"
ROOT = Path(__file__).resolve().parents[1]
DETACHED = 0x00000008 | 0x00000200
NO_WINDOW = 0x08000000
WAIT_S = 100.0  # the old helper gives a new version 120 s


def getenv(name: str) -> str:
    return os.environ.get(name) or os.environ.get(name.replace("YAPPR_", "MURMUR_", 1)) or ""


def data_dir() -> Path:
    return Path(getenv("YAPPR_DATA_DIR") or os.path.join(os.environ.get("LOCALAPPDATA", str(Path.home())), "Yappr"))


def log(msg: str) -> None:
    try:
        d = data_dir()
        d.mkdir(parents=True, exist_ok=True)
        with open(d / "yappr.log", "a", encoding="utf-8") as f:
            f.write(f"{time.strftime('%Y-%m-%d %H:%M:%S')} INFO bridge: {msg}\n")
    except OSError:
        pass


def instance_name() -> str:
    name = "Local\\YapprDictation"
    custom = getenv("YAPPR_DATA_DIR")
    if custom:
        name += "-" + hashlib.sha1(str(Path(custom).resolve()).lower().encode()).hexdigest()[:10]
    return name


def mutex_held(name: str) -> bool:
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.OpenMutexW.restype = ctypes.c_void_p
    h = k32.OpenMutexW(0x00100000, False, name)
    if h:
        k32.CloseHandle(ctypes.c_void_p(h))
        return True
    return False


def channel() -> str:
    try:
        v = (ROOT / ".yappr-update").read_text(encoding="utf-8").strip().lower()
    except OSError:
        return "releases"
    return v if v in ("releases", "main", "off") else "releases"


def get_json(url: str) -> dict:
    req = urllib.request.Request(url, headers={"User-Agent": "Yappr-updater", "Accept": "application/vnd.github+json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.loads(r.read().decode("utf-8"))


def release() -> dict:
    """The release this folder is on: the tag of this version, or `edge` for the main channel."""
    if channel() == "main":
        return get_json(getenv("YAPPR_UPDATE_EDGE_URL") or f"https://api.github.com/repos/{REPO}/releases/tags/edge")
    latest = getenv("YAPPR_UPDATE_RELEASES_URL")
    if latest:  # tests: a local server standing in for GitHub
        rel = get_json(latest)
        if rel.get("tag_name") == f"v{__version__}":
            return rel
        return get_json(latest.rsplit("/", 1)[0] + f"/tags/v{__version__}")
    return get_json(f"https://api.github.com/repos/{REPO}/releases/tags/v{__version__}")


def asset(rel: dict) -> tuple[str, str]:
    assets = {a.get("name"): a for a in rel.get("assets", [])}
    z = assets.get(ASSET)
    if not z:
        raise RuntimeError("the release has no Windows download")
    digest = str(z.get("digest") or "")
    if digest.startswith("sha256:"):
        return z["browser_download_url"], digest[7:].lower()
    s = assets.get(ASSET + ".sha256")
    if not s:
        raise RuntimeError("the release has no checksum")
    with urllib.request.urlopen(urllib.request.Request(s["browser_download_url"], headers={"User-Agent": "Yappr-updater"}), timeout=30) as r:
        sha = r.read().decode("utf-8").split()[0].lower()
    return z["browser_download_url"], sha


def download(url: str, dest: Path, sha256: str) -> None:
    h = hashlib.sha256()
    tmp = dest.with_suffix(".part")
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Yappr-updater"}), timeout=60) as r, open(tmp, "wb") as f:
        while True:
            b = r.read(1 << 16)
            if not b:
                break
            h.update(b)
            f.write(b)
    if h.hexdigest() != sha256:
        tmp.unlink(missing_ok=True)
        raise RuntimeError("the download didn't match its checksum")
    tmp.replace(dest)


def exe_version(exe: Path) -> str:
    try:
        r = subprocess.run([str(exe), "--version"], capture_output=True, text=True, timeout=30, creationflags=NO_WINDOW)
        return r.stdout.strip()
    except Exception:
        return ""


def install_exe() -> Path:
    exe = ROOT / "yappr.exe"
    if exe.exists() and (channel() == "main" or exe_version(exe) == __version__):
        return exe
    rel = release()
    url, sha = asset(rel)
    st = data_dir() / "update"
    st.mkdir(parents=True, exist_ok=True)
    z = st / "bridge-download.zip"
    log(f"downloading {rel.get('tag_name')} for this folder")
    download(url, z, sha)
    with zipfile.ZipFile(z) as zf:
        for name in zf.namelist():
            target = (ROOT / name).resolve()
            if ROOT.resolve() not in target.parents and target != ROOT.resolve():
                raise RuntimeError("unsafe path in the download")
        zf.extractall(ROOT)
    z.unlink(missing_ok=True)
    return exe


def repoint_shortcut(exe: Path) -> None:
    """The Start Menu shortcut ran pythonw -m yappr; point it at yappr.exe. Only when it starts this install:
    another copy updating (a dev checkout, a test install) must not take over the person's own shortcut."""
    lnk = Path(os.environ.get("APPDATA", "")) / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "Yappr.lnk"
    if not lnk.exists():
        return
    ps = ("$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:YAPPR_LNK);"
          "$r=[IO.Path]::GetFullPath($env:YAPPR_ROOT).TrimEnd('\\');"
          "$t=$s.TargetPath; $w=$s.WorkingDirectory;"
          "$mine=($t -and [IO.Path]::GetFullPath($t).StartsWith($r+'\\',[StringComparison]::OrdinalIgnoreCase)) -or "
          "($w -and [IO.Path]::GetFullPath($w).TrimEnd('\\') -ieq $r);"
          "if(-not $mine){exit 0};"
          "$s.TargetPath=$env:YAPPR_EXE;$s.Arguments='';$s.WorkingDirectory=$env:YAPPR_ROOT;"
          "$s.IconLocation=$env:YAPPR_EXE+',0';$s.Save()")
    env = dict(os.environ, YAPPR_LNK=str(lnk), YAPPR_EXE=str(exe), YAPPR_ROOT=str(ROOT))
    subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", ps], env=env, capture_output=True,
                   timeout=60, creationflags=NO_WINDOW)


def main() -> int:
    try:
        exe = install_exe()
    except Exception as e:
        log(f"could not get yappr.exe: {e!r}")
        return 1
    try:
        repoint_shortcut(exe)
    except Exception as e:
        log(f"Start Menu shortcut not updated: {e!r}")
    if mutex_held(instance_name()):
        log("Yappr is already running")
        return 0
    proc = subprocess.Popen([str(exe)], cwd=str(ROOT), env=dict(os.environ), stdin=subprocess.DEVNULL,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=DETACHED)
    # Started by the old update helper: stay until yappr.exe writes the helper's "I'm running" marker (the helper
    # watches for it), so a version that starts and then fails is still rolled back. Otherwise: until it holds
    # the single-instance lock.
    nonce = os.environ.get("YAPPR_UPDATE_NONCE", "")
    # yappr.exe also writes running-<nonce> just for this bridge: the helper deletes healthy-<nonce> as soon as it
    # sees it, often before this loop looks.
    state = data_dir() / "update" / hashlib.sha1(str(ROOT).lower().encode()).hexdigest()[:10]
    marker, running = state / f"healthy-{nonce}", state / f"running-{nonce}"
    deadline = time.monotonic() + WAIT_S
    while time.monotonic() < deadline:
        if (marker.exists() or running.exists()) if nonce else mutex_held(instance_name()):
            if nonce:
                try:
                    running.unlink()
                except OSError:
                    pass
            log(f"started {exe.name}")
            return 0
        if proc.poll() is not None:
            log(f"yappr.exe closed right after starting ({proc.returncode})")
            return 1
        time.sleep(0.25)
    log("yappr.exe didn't finish starting")
    return 1
