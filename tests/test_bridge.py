"""The bridge that moves a Python Yappr install over to yappr.exe (yappr/bridge.py).

Each test copies the bridge package into a throwaway "install folder" and serves a fake GitHub release from a
local HTTP server, so nothing touches the network, the real Start Menu or the real data folder.
"""
from __future__ import annotations

import hashlib
import http.server
import importlib
import io
import json
import os
import shutil
import sys
import threading
import zipfile
from pathlib import Path

import pytest

BRIDGE_SRC = Path(__file__).resolve().parents[1] / "yappr"


class Fake:
    def __init__(self):
        self.files: dict[str, bytes] = {}
        self.hits: list[str] = []
        fake = self

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                fake.hits.append(self.path)
                body = fake.files.get(self.path)
                if body is None:
                    self.send_response(404)
                    self.end_headers()
                    return
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        self.srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()
        self.base = f"http://127.0.0.1:{self.srv.server_address[1]}"

    def release(self, tag: str, exe_bytes: bytes, digest: bool = True, bad_sum: bool = False):
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w") as z:
            z.writestr("yappr.exe", exe_bytes)
            z.writestr("README.md", "readme")
        data = buf.getvalue()
        sha = hashlib.sha256(data).hexdigest()
        if bad_sum:
            sha = "0" * 64
        self.files["/dl/yappr-windows-x64.zip"] = data
        self.files["/dl/yappr-windows-x64.zip.sha256"] = f"{sha}  yappr-windows-x64.zip".encode()
        asset = {"name": "yappr-windows-x64.zip", "browser_download_url": self.base + "/dl/yappr-windows-x64.zip"}
        assets = [asset, {"name": "yappr-windows-x64.zip.sha256", "browser_download_url": self.base + "/dl/yappr-windows-x64.zip.sha256"}]
        if digest:
            asset["digest"] = "sha256:" + sha
        rel = json.dumps({"tag_name": tag, "assets": assets}).encode()
        self.files["/releases/latest"] = rel
        self.files[f"/releases/tags/{tag}"] = rel


@pytest.fixture
def env(tmp_path, monkeypatch):
    root = tmp_path / "install"
    shutil.copytree(BRIDGE_SRC, root / "yappr", ignore=shutil.ignore_patterns("__pycache__"))
    data = tmp_path / "data"
    fake = Fake()
    monkeypatch.setenv("YAPPR_DATA_DIR", str(data))
    monkeypatch.setenv("YAPPR_UPDATE_RELEASES_URL", fake.base + "/releases/latest")
    monkeypatch.setenv("APPDATA", str(tmp_path / "appdata"))  # no real Start Menu
    monkeypatch.delenv("YAPPR_UPDATE_NONCE", raising=False)
    sys.path.insert(0, str(root))
    for m in [m for m in sys.modules if m == "yappr" or m.startswith("yappr.")]:
        del sys.modules[m]
    bridge = importlib.import_module("yappr.bridge")
    yield bridge, root, data, fake
    sys.path.remove(str(root))
    for m in [m for m in sys.modules if m == "yappr" or m.startswith("yappr.")]:
        del sys.modules[m]
    fake.srv.shutdown()


def test_downloads_the_release_for_this_version_and_checks_it(env):
    bridge, root, data, fake = env
    fake.release(f"v{bridge.__version__}", b"MZ-new-exe")
    exe = bridge.install_exe()
    assert exe == root / "yappr.exe"
    assert exe.read_bytes() == b"MZ-new-exe"
    assert (root / "README.md").exists()
    assert not list((data / "update").glob("*.zip"))  # the download is cleaned up


def test_checksum_from_sha256_file_when_github_has_no_digest(env):
    bridge, root, data, fake = env
    fake.release(f"v{bridge.__version__}", b"MZ-x", digest=False)
    bridge.install_exe()
    assert (root / "yappr.exe").read_bytes() == b"MZ-x"


def test_wrong_checksum_installs_nothing(env):
    bridge, root, data, fake = env
    fake.release(f"v{bridge.__version__}", b"MZ-evil", digest=False, bad_sum=True)
    with pytest.raises(RuntimeError, match="checksum"):
        bridge.install_exe()
    assert not (root / "yappr.exe").exists()


def test_latest_is_newer_so_the_exact_tag_is_used(env):
    bridge, root, data, fake = env
    fake.release(f"v{bridge.__version__}", b"MZ-mine")
    fake.files["/releases/latest"] = json.dumps({"tag_name": "v9.9.9", "assets": []}).encode()
    bridge.install_exe()
    assert (root / "yappr.exe").read_bytes() == b"MZ-mine"
    assert f"/releases/tags/v{bridge.__version__}" in fake.hits


def test_zip_with_a_path_outside_the_folder_is_refused(env):
    bridge, root, data, fake = env
    fake.release(f"v{bridge.__version__}", b"MZ")
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("yappr.exe", b"MZ")
        z.writestr("../escape.txt", b"no")
    data_zip = buf.getvalue()
    sha = hashlib.sha256(data_zip).hexdigest()
    fake.files["/dl/yappr-windows-x64.zip"] = data_zip
    rel = json.loads(fake.files["/releases/latest"])
    rel["assets"][0]["digest"] = "sha256:" + sha
    fake.files["/releases/latest"] = fake.files[f"/releases/tags/v{bridge.__version__}"] = json.dumps(rel).encode()
    with pytest.raises(RuntimeError, match="unsafe"):
        bridge.install_exe()
    assert not (root.parent / "escape.txt").exists()


def test_main_channel_uses_the_edge_release(env, monkeypatch):
    bridge, root, data, fake = env
    (root / ".yappr-update").write_text("main\n", encoding="ascii")
    fake.release("edge", b"MZ-edge")
    monkeypatch.setenv("YAPPR_UPDATE_EDGE_URL", fake.base + "/releases/tags/edge")
    bridge.install_exe()
    assert (root / "yappr.exe").read_bytes() == b"MZ-edge"


def test_existing_exe_of_this_version_is_kept(env, monkeypatch):
    bridge, root, data, fake = env
    (root / "yappr.exe").write_bytes(b"MZ-already")
    monkeypatch.setattr(bridge, "exe_version", lambda exe: bridge.__version__)
    assert bridge.install_exe() == root / "yappr.exe"
    assert fake.hits == []  # nothing downloaded


def test_selfcheck_runs_without_network(env):
    import subprocess

    bridge, root, data, fake = env
    # as the old update helper runs it: from the install folder, whose yappr package must be the one that answers
    cmd = [sys.executable, "-X", "importtime", "-m", "yappr", "--selfcheck"]
    r = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True)
    assert r.returncode == 0 and "selfcheck ok" in r.stdout, r.stderr[-2000:]
    assert "numpy" not in r.stderr and "yappr.app" not in r.stderr  # the bridge, not an installed Python Yappr
    assert fake.hits == []


def test_marker_path_matches_the_python_updater(env):
    """yappr.exe writes healthy-<nonce> where the old update helper waits for it: data/update/sha1(root)[:10]."""
    bridge, root, data, fake = env
    want = data / "update" / hashlib.sha1(str(root.resolve()).lower().encode()).hexdigest()[:10]
    src = (BRIDGE_SRC / "bridge.py").read_text(encoding="utf-8")
    assert 'hashlib.sha1(str(ROOT).lower().encode()).hexdigest()[:10]' in src
    assert bridge.ROOT == root.resolve()
    assert want.parent == data / "update"


def test_failed_download_exits_with_an_error_so_the_old_helper_rolls_back(env):
    bridge, root, data, fake = env
    # no release served at all
    assert bridge.main() == 1
    assert "could not get yappr.exe" in (data / "yappr.log").read_text(encoding="utf-8")


def _make_lnk(path: Path, target: str, workdir: str) -> None:
    import subprocess
    path.parent.mkdir(parents=True, exist_ok=True)
    ps = ("$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:L);$s.TargetPath=$env:T;"
          "$s.Arguments='-m yappr';$s.WorkingDirectory=$env:W;$s.Save()")
    subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", ps], check=True,
                   env=dict(os.environ, L=str(path), T=target, W=workdir))


def _read_lnk(path: Path) -> str:
    import subprocess
    ps = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:L);$s.TargetPath"
    return subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", ps], capture_output=True,
                          text=True, env=dict(os.environ, L=str(path))).stdout.strip()


def test_shortcut_of_this_install_moves_to_the_exe(env, tmp_path):
    bridge, root, data, fake = env
    lnk = tmp_path / "appdata" / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "Yappr.lnk"
    (root / ".venv" / "Scripts").mkdir(parents=True)
    (root / ".venv" / "Scripts" / "pythonw.exe").write_bytes(b"")
    _make_lnk(lnk, str(root / ".venv" / "Scripts" / "pythonw.exe"), str(root))
    (root / "yappr.exe").write_bytes(b"MZ")
    bridge.repoint_shortcut(root / "yappr.exe")
    assert _read_lnk(lnk).lower() == str(root / "yappr.exe").lower()


def test_shortcut_of_another_install_is_left_alone(env, tmp_path):
    # e.g. a second copy (a dev checkout, a test install) updating must not take over the person's own shortcut
    bridge, root, data, fake = env
    other = tmp_path / "other-install"
    (other / ".venv" / "Scripts").mkdir(parents=True)
    (other / ".venv" / "Scripts" / "pythonw.exe").write_bytes(b"")
    lnk = tmp_path / "appdata" / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "Yappr.lnk"
    _make_lnk(lnk, str(other / ".venv" / "Scripts" / "pythonw.exe"), str(other))
    (root / "yappr.exe").write_bytes(b"MZ")
    bridge.repoint_shortcut(root / "yappr.exe")
    assert _read_lnk(lnk).lower() == str(other / ".venv" / "Scripts" / "pythonw.exe").lower()


def test_bridge_finishes_when_the_helper_took_the_healthy_marker_first(env, monkeypatch):
    """The old helper deletes healthy-<nonce> as soon as it sees it, so the bridge may never see it; yappr.exe also
    writes running-<nonce> for the bridge. The bridge must then end promptly with success, not wait and fail."""
    import subprocess
    import time as _time

    bridge, root, data, fake = env
    (root / "yappr.exe").write_bytes(b"MZ-already")
    monkeypatch.setattr(bridge, "exe_version", lambda exe: bridge.__version__)
    monkeypatch.setattr(bridge, "WAIT_S", 8.0)
    monkeypatch.setenv("YAPPR_UPDATE_NONCE", "abc123")
    state = data / "update" / hashlib.sha1(str(root.resolve()).lower().encode()).hexdigest()[:10]
    real_popen = subprocess.Popen
    started = []

    def fake_exe(cmd, **kw):  # stands in for yappr.exe: says it's running, the healthy marker is already gone
        script = ("import pathlib, time, sys; d = pathlib.Path(sys.argv[1]); d.mkdir(parents=True, exist_ok=True);"
                  "(d / 'running-abc123').write_text('ok'); time.sleep(30)")
        p = real_popen([sys.executable, "-c", script, str(state)], stdin=subprocess.DEVNULL)
        started.append(p)
        return p

    monkeypatch.setattr(bridge.subprocess, "Popen", fake_exe)
    t0 = _time.monotonic()
    try:
        rc = bridge.main()
    finally:
        for p in started:
            p.kill()
    assert rc == 0
    assert _time.monotonic() - t0 < 6
    assert not (state / "running-abc123").exists()  # the bridge cleans up its marker
