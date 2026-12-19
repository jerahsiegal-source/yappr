"""The f8eef60 helper runs this package twice and watches pythonw until healthy."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
DATA = Path(os.getenv("YAPPR_DATA_DIR") or Path(os.environ["LOCALAPPDATA"]) / "Yappr")
STATE = DATA / "update" / hashlib.sha1(str(ROOT).lower().encode()).hexdigest()[:10]
INSTALL = Path(os.getenv("YAPPR_INSTALL_DIR") or Path(os.environ["LOCALAPPDATA"]) / "Programs/Yappr")
PENDING = STATE / "native-version"


def install(*args):
    subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                    "Bypass", "-File", str(ROOT / "install.ps1"), "-NoStart", *args],
                   check=True, cwd=ROOT, creationflags=subprocess.CREATE_NO_WINDOW)


def main():
    STATE.mkdir(parents=True, exist_ok=True)
    nonce = os.getenv("YAPPR_UPDATE_NONCE")
    if "--selfcheck" in sys.argv or not PENDING.exists():
        channel = (ROOT / ".yappr-update").read_text().strip().lower()
        manifest = (ROOT / "Cargo.toml").read_text()
        version = re.search(r'(?m)^version\s*=\s*"([^"]+)"', manifest).group(1)
        source = channel == "main" and shutil.which("cargo")
        install("-PrepareBridge", str(PENDING), "-Channel", channel,
                *(["-FromSource"] if source else ["-Tag", "v" + version]))
        if "--selfcheck" in sys.argv:
            return
    version_id = PENDING.read_text().strip()
    if not re.fullmatch("[a-f0-9]{32}", version_id):
        raise ValueError("Invalid staged version")
    directory = INSTALL / "versions" / version_id
    if not nonce:
        install("-ActivateBridge", version_id)
        subprocess.Popen([str(INSTALL / "yappr.exe")], cwd=INSTALL)
        return
    if not re.fullmatch("[a-f0-9]{32}", nonce):
        raise ValueError("Invalid update nonce")
    # Keep the old helper's marker private until both startup and registration work.
    child = subprocess.Popen([str(directory / "yappr.exe")], cwd=directory,
                             env=dict(os.environ, YAPPR_UPDATE_STATE=str(directory)))
    try:
        marker = directory / ("healthy-" + nonce)
        deadline = time.monotonic() + float(os.getenv("YAPPR_UPDATE_HEALTHY_WAIT_S") or 120)
        while not marker.exists():
            if child.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("Native startup failed")
            time.sleep(0.1)
        marker.unlink()
        install("-ActivateBridge", version_id)
        (STATE / marker.name).write_text("ok")
        # Old helper polls the marker before the process handle every half second.
        time.sleep(1)
    except BaseException:
        child.kill()
        child.wait()
        raise
