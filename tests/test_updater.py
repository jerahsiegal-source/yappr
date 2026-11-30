"""Automatic updates: what the check decides for each kind of copy, and the helper's install and undo.

These use real git repositories in a temp folder: `up` stands in for GitHub, and a JSON file stands in for
GitHub's "latest release" lookup.
"""
import json
import subprocess
import sys
import textwrap
from pathlib import Path

import pytest

from yappr import update_helper, updater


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
def world(tmp_path, monkeypatch):
    up = tmp_path / "up"
    up.mkdir()
    git(up, "init", "-q", "-b", "main")
    c1 = commit(up, {"pyproject.toml": "deps = 1\n", "yappr/__init__.py": "", "yappr/__main__.py": STUB_MAIN,
                     "yappr/mode.txt": "good\n"}, "first version")
    inst = tmp_path / "install"
    subprocess.run(["git", "clone", "-q", str(up), str(inst)], check=True)
    rel = tmp_path / "latest.json"
    monkeypatch.setenv("YAPPR_UPDATE_URL", str(up))
    monkeypatch.setenv("YAPPR_UPDATE_RELEASES_URL", rel.as_uri())
    data = tmp_path / "data"
    data.mkdir()

    class W:
        pass

    w = W()
    w.up, w.inst, w.rel, w.data, w.c1, w.tmp = up, inst, rel, data, c1, tmp_path

    def release(tag, body="- Faster cleanup\n- New voice"):
        git(up, "tag", tag)
        rel.write_text(json.dumps({"tag_name": tag, "body": body, "html_url": "https://example.invalid/r"}))

    def channel(name):
        (inst / ".yappr-update").write_text(name + "\n")

    w.release, w.channel = release, channel
    rel.write_text("{}")  # no release yet
    return w


def snapshot(folder: Path) -> dict:
    return {str(p.relative_to(folder)): p.read_bytes() for p in folder.rglob("*")
            if p.is_file() and ".git" not in p.relative_to(folder).parts}


# ---------------------------------------------------------------- the check
def test_main_channel_finds_each_change_on_main(world):
    world.channel("main")
    assert updater.check(world.inst, world.data).status == "up-to-date"
    c2 = commit(world.up, {"a.txt": "x"}, "Read-aloud starts faster")
    found = updater.check(world.inst, world.data)
    assert (found.status, found.target, found.branch) == ("update", c2, "main")
    assert found.label == f"main {c2[:7]}" and found.notes == "Read-aloud starts faster"
    assert git(world.inst, "rev-parse", "HEAD") == world.c1  # checking never changes the copy


def test_releases_channel_ignores_main_until_a_release(world):
    world.channel("releases")
    commit(world.up, {"a.txt": "x"}, "work in progress")
    assert updater.check(world.inst, world.data).status == "up-to-date"  # main moved, but nothing released
    world.release("v0.2.0")
    found = updater.check(world.inst, world.data)
    assert (found.status, found.label) == ("update", "0.2.0")
    assert found.target == git(world.up, "rev-parse", "v0.2.0^{commit}")
    assert found.notes == "Faster cleanup; New voice"


def test_a_folder_ahead_of_the_release_is_up_to_date(world):
    world.channel("releases")
    world.release("v0.2.0")
    commit(world.up, {"a.txt": "x"}, "after the release")
    git(world.inst, "pull", "-q")
    assert updater.check(world.inst, world.data).status == "up-to-date"  # never moves a copy backwards


@pytest.mark.parametrize("change, reason", [
    ("edit", "local edits"), ("commit", "changes of its own"), ("branch", "on the branch"), ("nofile", "isn't set up"),
])
def test_modified_copies_are_only_told(world, change, reason):
    world.channel("main")
    if change == "edit":
        (world.inst / "pyproject.toml").write_text("deps = mine\n")
    elif change == "commit":
        commit(world.inst, {"mine.txt": "my change"}, "my own change")
    elif change == "branch":
        git(world.inst, "switch", "-q", "-c", "my-feature")
    else:
        (world.inst / ".yappr-update").unlink()
        world.release("v0.2.0")
    commit(world.up, {"a.txt": "x"}, "new upstream work")
    if change == "nofile":
        world.release("v0.3.0")
    before, head = snapshot(world.inst), git(world.inst, "rev-parse", "HEAD")
    found = updater.check(world.inst, world.data)
    assert found.status == "notify" and reason in found.reason
    assert snapshot(world.inst) == before and git(world.inst, "rev-parse", "HEAD") == head


def test_a_fork_without_changes_updates_from_the_original(world, tmp_path):
    fork = tmp_path / "fork.git"
    subprocess.run(["git", "clone", "-q", "--bare", str(world.up), str(fork)], check=True)
    mine = tmp_path / "fork-install"
    subprocess.run(["git", "clone", "-q", str(fork), str(mine)], check=True)  # origin is the fork
    (mine / ".yappr-update").write_text("main")
    c2 = commit(world.up, {"a.txt": "x"}, "upstream change")  # the fork hasn't synced
    found = updater.check(mine, world.data)
    assert (found.status, found.target) == ("update", c2)


def test_off_never_checks(world, monkeypatch):
    world.channel("off")
    monkeypatch.setenv("YAPPR_UPDATE_URL", str(world.tmp / "nowhere"))  # a fetch would fail
    assert updater.check(world.inst, world.data).status == "off"


def test_zip_download_gets_a_link(world, tmp_path):
    folder = tmp_path / "zip"
    folder.mkdir()
    world.release("v9.0.0")
    found = updater.check(folder, world.data)
    assert (found.status, found.label, found.link) == ("notify", "9.0.0", "https://example.invalid/r")
    assert "without git" in found.reason
    world.rel.write_text(json.dumps({"tag_name": "v0.0.1"}))
    assert updater.check(folder, world.data).status == "up-to-date"


def test_a_version_that_failed_is_not_tried_again(world):
    world.channel("main")
    c2 = commit(world.up, {"a.txt": "x"}, "broken")
    st = updater.state_dir(world.data, world.inst)
    st.mkdir(parents=True)
    (st / "bad-versions.json").write_text(json.dumps([c2]))
    assert updater.check(world.inst, world.data).status == "up-to-date"
    c3 = commit(world.up, {"a.txt": "y"}, "fixed")
    assert updater.check(world.inst, world.data).target == c3


# ---------------------------------------------------------------- the helper
def run_helper(world, new, branch="main", python=None, old=None, mutex=""):
    st = updater.state_dir(world.data, world.inst)
    st.mkdir(parents=True, exist_ok=True)
    plan = {"root": str(world.inst), "state_dir": str(st), "old": old or git(world.inst, "rev-parse", "HEAD"), "new": new,
            "branch": branch, "label": "next", "notes": "n", "python": python or sys.executable,
            "pythonw": sys.executable, "wait_pid": 0, "mutex": mutex}
    h = update_helper.Helper(plan)
    rc = h.run_update()
    h.logf.close()
    result = json.loads((st / "last-update.json").read_text())
    ran = (st / "ran.txt").read_text().split() if (st / "ran.txt").exists() else []
    return rc, result, ran, st


@pytest.fixture
def helper_env(monkeypatch, world):
    monkeypatch.setattr(update_helper, "HEALTHY_WAIT_S", 30)
    monkeypatch.setenv("STUB_STATE", str(updater.state_dir(world.data, world.inst)))


def test_helper_installs_and_starts_the_new_version(world, helper_env):
    c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "new version")
    git(world.inst, "fetch", "-q", "origin")
    rc, result, ran, _ = run_helper(world, c2)
    assert rc == 0 and result["ok"] and ran == ["new"]
    assert git(world.inst, "rev-parse", "HEAD") == c2
    assert git(world.inst, "symbolic-ref", "--short", "HEAD") == "main"  # still on main, fast-forwarded


@pytest.mark.parametrize("mode, why", [("badcheck", "self-check"), ("crash", "closed right after starting")])
def test_helper_goes_back_when_the_new_version_fails(world, helper_env, mode, why):
    c2 = commit(world.up, {"yappr/mode.txt": mode + "\n"}, "broken version")
    git(world.inst, "fetch", "-q", "origin")
    rc, result, ran, st = run_helper(world, c2)
    assert rc == 2 and not result["ok"] and result["rolled_back"] and why in result["reason"]
    assert git(world.inst, "rev-parse", "HEAD") == world.c1
    assert ran == ["good"]  # the old version is running again
    assert json.loads((st / "bad-versions.json").read_text()) == [c2]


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


def test_helper_never_touches_a_folder_edited_after_the_check(world, helper_env):
    c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "new version")
    git(world.inst, "fetch", "-q", "origin")
    (world.inst / "pyproject.toml").write_text("deps = my edit\n")
    rc, result, ran, st = run_helper(world, c2)
    assert rc == 1 and "local edits" in result["reason"] and result["skipped"]
    assert (world.inst / "pyproject.toml").read_text() == "deps = my edit\n"
    assert git(world.inst, "rev-parse", "HEAD") == world.c1 and ran == ["good"]
    assert not (st / "bad-versions.json").exists()  # a good release: tried again once the edit is gone


def test_helper_moves_a_detached_release_checkout(world, helper_env):
    world.release("v0.1.0")
    git(world.inst, "fetch", "-q", "--tags", "origin")
    git(world.inst, "checkout", "-q", "--detach", "v0.1.0")
    c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "next release")
    git(world.inst, "fetch", "-q", "origin")
    rc, _, ran, _ = run_helper(world, c2, branch="")
    assert rc == 0 and ran == ["new"] and git(world.inst, "rev-parse", "HEAD") == c2


# ---------------------------------------------------------------- never mid-use
class _Reader:
    active = False


def _bare_app():
    import threading
    from types import SimpleNamespace

    from yappr import app as app_mod

    a = object.__new__(app_mod.App)
    a.lock, a.meeting_lock, a.read_lock = threading.Lock(), threading.Lock(), threading.Lock()
    a.recording, a.pending, a.closing = False, 0, False
    a.meeting, a.meeting_busy, a.finishing = None, False, []
    a.reader = _Reader()
    a.window_proc = None
    a.store = SimpleNamespace(settings=SimpleNamespace(auto_update=True))
    return a


@pytest.mark.parametrize("state", ["recording", "pasting", "meeting", "notes", "reading"])
def test_update_never_begins_while_yappr_is_in_use(state):
    a = _bare_app()
    if state == "recording":
        a.recording = True
    elif state == "pasting":
        a.pending = 1
    elif state == "meeting":
        a.meeting = object()
    elif state == "notes":  # stopped, but its notes are still being written
        a.finishing = [type("M", (), {"wait": lambda self, t=None: False})()]
    else:
        a.reader.active = True
    assert a.busy()
    assert a.begin_update() is False and a.closing is False and a.meeting_busy is False


def test_once_an_update_begins_nothing_new_starts():
    a = _bare_app()
    assert not a.busy() and a.begin_update() is True
    a._start_dictation()  # a hotkey at the last moment
    assert a.recording is False
    with a.meeting_lock:
        assert a.meeting_busy  # a meeting start is refused while the update runs
    a.cancel_update()
    assert a.closing is False and a.meeting_busy is False


class _App:
    def __init__(self, data):
        from types import SimpleNamespace

        self.data = data
        self.store = SimpleNamespace(settings=SimpleNamespace(auto_update=True))
        self.notes = []

    def notify(self, title, text=""):
        self.notes.append(title)


def test_check_now_answers_even_while_a_background_check_runs(world):
    import threading

    world.channel("main")
    commit(world.up, {"a.txt": "x"}, "new")
    app = _App(world.data)
    u = updater.Updater(app, world.inst)
    u.lock.acquire()  # a background check is under way
    t = threading.Thread(target=u._check, args=(True,))
    t.start()
    t.join(0.5)
    u.lock.release()
    t.join(30)
    assert app.notes and app.notes[-1].endswith("is ready") and u.pending is not None and u.manual



def test_first_automatic_check_runs_soon_after_boot(tmp_path, monkeypatch):
    """time.monotonic() counts from boot on Windows: a PC on for minutes must still get its first check."""
    import threading

    monkeypatch.setattr(updater, "FIRST_CHECK_S", 0)
    monkeypatch.setattr(updater.time, "monotonic", lambda: 60.0)  # booted a minute ago
    app = _App(tmp_path)
    u = updater.Updater(app, tmp_path)
    checked = threading.Event()

    def fake_check(manual):
        app.store.settings.auto_update = False  # the loop goes quiet after this one check
        checked.set()

    u._check = fake_check
    u.start()
    assert checked.wait(5)

def test_helper_ends_a_new_version_that_hangs_and_goes_back(world, helper_env, monkeypatch):
    monkeypatch.setattr(update_helper, "HEALTHY_WAIT_S", 6)
    c2 = commit(world.up, {"yappr/mode.txt": "hang\n"}, "hangs on start")
    git(world.inst, "fetch", "-q", "origin")
    rc, result, ran, st = run_helper(world, c2)
    assert rc == 2 and "didn't finish starting" in result["reason"] and ran == ["good"]
    pid = (st / "hang.pid").read_text()
    alive = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/NH"], capture_output=True, text=True).stdout
    assert pid not in alive  # the hung process was ended, so it can't hold Yappr's single-instance lock


def test_tray_has_check_for_updates_now(monkeypatch):
    import pystray

    from yappr import app as app_mod

    made = {}

    class Icon:
        def __init__(self, name, img, title, menu):
            made["menu"] = menu

        def run_detached(self):
            pass

    monkeypatch.setattr(pystray, "Icon", Icon)
    a = _bare_app()
    calls = []
    a.updater = type("U", (), {"check_now": lambda self: calls.append("check")})()
    a.bar = None
    a.store.settings.show_bar = True
    app_mod.App._start_tray(a)
    items = {str(i.text): i for i in made["menu"].items if str(i.text)}
    assert "Check for updates now" in items
    items["Check for updates now"](None)
    assert calls == ["check"]


def test_helper_never_undoes_a_commit_made_after_the_check(world, helper_env):
    c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "new version")
    git(world.inst, "fetch", "-q", "origin")
    planned = git(world.inst, "rev-parse", "HEAD")
    mine = commit(world.inst, {"mine.txt": "my work"}, "my own work")  # between the check and the install
    rc, result, ran, st = run_helper(world, c2, old=planned)
    assert rc == 1 and result["skipped"] and "changed since" in result["reason"]
    assert git(world.inst, "rev-parse", "HEAD") == mine and (world.inst / "mine.txt").exists()
    assert not (st / "bad-versions.json").exists()


def _plan_like_the_app(world, found, monkeypatch):
    """The plan the app hands the helper (updater.start_helper), without starting it."""
    with monkeypatch.context() as m:  # subprocess is shared: only stub it while the plan is written
        m.setattr(updater.subprocess, "Popen", lambda *a, **k: None)
        m.setattr(updater, "_instance_name", lambda: "")
        updater.start_helper(world.inst, world.data, found)
    return json.loads((updater.state_dir(world.data, world.inst) / "plan.json").read_text())


@pytest.mark.parametrize("change", ["commit", "branch"])
def test_a_commit_or_branch_switch_after_the_check_is_left_alone(world, helper_env, monkeypatch, change):
    world.channel("main")
    c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "new version")
    found = updater.check(world.inst, world.data)
    assert found.status == "update" and found.head == world.c1
    if change == "commit":  # the update waits for Yappr to be idle; meanwhile the owner commits
        mine = commit(world.inst, {"mine.txt": "my work"}, "my own work")
    else:
        git(world.inst, "switch", "-q", "-c", "my-feature")
        mine = world.c1
    plan = _plan_like_the_app(world, found, monkeypatch)
    rc, result, ran, st = run_helper(world, c2, old=plan["old"], branch=plan["branch"])
    assert rc == 1 and result["skipped"]
    assert git(world.inst, "rev-parse", "HEAD") == mine  # nothing moved, nothing dropped
    if change == "branch":
        assert git(world.inst, "symbolic-ref", "--short", "HEAD") == "my-feature"
        assert git(world.inst, "rev-parse", "main") == world.c1
    assert not (st / "bad-versions.json").exists()


def test_going_forward_is_only_ever_a_fast_forward(world, helper_env):
    other = commit(world.up, {"a.txt": "x"}, "elsewhere")
    git(world.inst, "fetch", "-q", "origin")
    git(world.up, "reset", "-q", "--hard", world.c1)
    mine = commit(world.inst, {"mine.txt": "my work"}, "my own work")  # main has a commit the target lacks
    rc, result, ran, st = run_helper(world, other)
    assert rc == 1 and result["skipped"]
    assert git(world.inst, "rev-parse", "HEAD") == mine


def test_the_real_selfcheck_loads_every_module():
    root = Path(__file__).resolve().parents[1]
    r = subprocess.run([sys.executable, "-m", "yappr", "--selfcheck"], cwd=str(root), capture_output=True,
                       text=True, timeout=300)
    assert r.returncode == 0 and "selfcheck ok" in r.stdout, r.stderr[-2000:]


def test_helper_leaves_a_yappr_started_meanwhile_running(world, helper_env):
    import ctypes
    import uuid

    name = "Local\\yappr-test-" + uuid.uuid4().hex
    k32 = ctypes.WinDLL("kernel32")
    k32.CreateMutexW.restype = ctypes.c_void_p
    h = k32.CreateMutexW(None, False, name)  # stands in for a Yappr started from the Start Menu mid-update
    try:
        c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "new version")
        git(world.inst, "fetch", "-q", "origin")
        rc, result, ran, st = run_helper(world, c2, mutex=name)
    finally:
        k32.CloseHandle(ctypes.c_void_p(h))
    assert rc == 1 and result["skipped"] and git(world.inst, "rev-parse", "HEAD") == world.c1  # untouched
    assert ran == [] and not (st / "bad-versions.json").exists()  # no second copy, no rollback


def test_helper_keeps_a_yappr_started_during_the_install(world, helper_env, monkeypatch):
    calls = []

    def held(name):  # nobody when the helper starts; someone by the time it launches the new version
        calls.append(name)
        return len(calls) > 1

    monkeypatch.setattr(update_helper, "mutex_held", held)
    c2 = commit(world.up, {"yappr/mode.txt": "new\n"}, "new version")
    git(world.inst, "fetch", "-q", "origin")
    rc, result, ran, st = run_helper(world, c2, mutex="Local\\x")
    assert rc == 0 and result["ok"] and git(world.inst, "rev-parse", "HEAD") == c2
    assert ran == [] and not (st / "bad-versions.json").exists()


def test_version_numbers_compare_by_leading_digits():
    assert updater.version_tuple("v0.4.10-beta2") == (0, 4, 10)
    assert updater.version_tuple("0.5rc1") == (0, 5)
    assert updater.version_tuple("v1.2.3") > updater.version_tuple("1.2")
