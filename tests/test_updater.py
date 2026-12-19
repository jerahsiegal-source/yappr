"""Legacy pip behavior still relevant to the one-time upgrade from f8eef60."""
import importlib.util
import json
import subprocess
import sys
import textwrap
from pathlib import Path

import pytest



@pytest.fixture
def update_helper(tmp_path):
    # Use the helper that actually starts the upgrade, before Git changes the checkout.
    file = tmp_path / "old_helper.py"
    file.write_bytes(subprocess.check_output(
        ["git", "show", "f8eef6011d798e5ab5ae55c688e68a4df790b0a6:yappr/update_helper.py"],
        cwd=Path(__file__).resolve().parents[1],
    ))
    spec = importlib.util.spec_from_file_location("old_helper", file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def git(cwd, *args):
    r = subprocess.run(["git", "-C", str(cwd), *args], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    return r.stdout.strip()


def commit(repo, files: dict, msg: str) -> str:
    for name, text in files.items():
        p = Path(repo) / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")
    git(repo, "add", "-A")
    git(repo, "-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "-m", msg)
    return git(repo, "rev-parse", "HEAD")


STUB_MAIN = textwrap.dedent('''\
    import os, sys, pathlib
    mode = pathlib.Path(__file__).with_name("mode.txt").read_text().strip()
    if "--selfcheck" in sys.argv:
        sys.exit(1 if mode == "badcheck" else 0)
    if mode == "crash":
        sys.exit(3)
    if mode == "hang":  # starts, but never says it's running
        (pathlib.Path(os.environ["STUB_STATE"]) / "hang.pid").write_text(str(os.getpid()))
        import time
        time.sleep(600)
    st = pathlib.Path(os.environ["STUB_STATE"])
    with open(st / "ran.txt", "a") as f:
        f.write(mode + "\\n")
    (st / ("healthy-" + os.environ["YAPPR_UPDATE_NONCE"])).write_text("ok")
''')


@pytest.fixture
def world(tmp_path):
    up = tmp_path / "up"
    up.mkdir()
    git(up, "init", "-q", "-b", "main")
    c1 = commit(up, {"pyproject.toml": "deps = 1\n", "yappr/__init__.py": "", "yappr/__main__.py": STUB_MAIN,
                     "yappr/mode.txt": "good\n"}, "first version")
    inst = tmp_path / "install"
    subprocess.run(["git", "clone", "-q", str(up), str(inst)], check=True)
    data = tmp_path / "data"
    data.mkdir()

    class W:
        pass

    w = W()
    w.up, w.inst, w.data, w.c1 = up, inst, data, c1
    return w


def run_helper(world, new, branch="main", python=None, old=None, mutex=""):
    st = world.data / "update"
    st.mkdir(parents=True, exist_ok=True)
    plan = {"root": str(world.inst), "state_dir": str(st), "old": old or git(world.inst, "rev-parse", "HEAD"), "new": new,
            "branch": branch, "label": "next", "notes": "n", "python": python or sys.executable,
            "pythonw": sys.executable, "wait_pid": 0, "mutex": mutex}
    h = world.helper.Helper(plan)
    rc = h.run_update()
    h.logf.close()
    result = json.loads((st / "last-update.json").read_text())
    ran = (st / "ran.txt").read_text().split() if (st / "ran.txt").exists() else []
    return rc, result, ran, st


@pytest.fixture
def helper_env(monkeypatch, world, update_helper):
    world.helper = update_helper
    monkeypatch.setattr(update_helper, "HEALTHY_WAIT_S", 30)
    monkeypatch.setenv("STUB_STATE", str(world.data / "update"))


def test_helper_installs_dependencies_when_they_change(world, helper_env, tmp_path):
    calls = tmp_path / "pip-calls.txt"
    fake = tmp_path / "fakepy.cmd"  # records pip calls; anything else goes to the real Python
    fake.write_text(f'@echo off\r\nif "%2"=="pip" (echo %* >> "{calls}" & exit /b 0)\r\n"{sys.executable}" %*\r\n')
    c2 = commit(world.up, {"pyproject.toml": "deps = 2\n", "yappr/mode.txt": "new\n"}, "needs a new library")
    git(world.inst, "fetch", "-q", "origin")
    rc, result, ran, _ = run_helper(world, c2, python=str(fake))
    assert rc == 0 and ran == ["new"]
    assert "pip install" in calls.read_text() and str(world.inst) in calls.read_text()


def test_helper_skips_dependencies_when_they_did_not_change(world, helper_env, tmp_path):
    calls = tmp_path / "pip-calls.txt"
    fake = tmp_path / "fakepy.cmd"
    fake.write_text(f'@echo off\r\nif "%2"=="pip" (echo %* >> "{calls}" & exit /b 0)\r\n"{sys.executable}" %*\r\n')
    c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "code only")
    git(world.inst, "fetch", "-q", "origin")
    rc, _, _, _ = run_helper(world, c2, python=str(fake))
    assert rc == 0 and not calls.exists()


def test_helper_goes_back_when_dependencies_fail_to_install(world, helper_env, tmp_path):
    fake = tmp_path / "fakepy.cmd"
    fake.write_text(f'@echo off\r\nif "%2"=="pip" exit /b 1\r\n"{sys.executable}" %*\r\n')
    c2 = commit(world.up, {"pyproject.toml": "deps = 2\n", "yappr/mode.txt": "new\n"}, "needs a new library")
    git(world.inst, "fetch", "-q", "origin")
    rc, result, ran, _ = run_helper(world, c2, python=str(fake))
    assert rc == 2 and "Installing what the new version needs" in result["reason"]
    assert git(world.inst, "rev-parse", "HEAD") == world.c1 and ran == ["good"]
