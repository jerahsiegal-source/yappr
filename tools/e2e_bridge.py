"""Run with baseline .venv/Scripts/python.exe and a fresh scratch directory."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import uuid
import zipfile

installed = "--installed" in sys.argv

import keyring

repo = Path(__file__).resolve().parents[1]
work = Path(sys.argv[1]).resolve()
if sys.prefix == sys.base_prefix:
    raise SystemExit("Use the baseline virtual environment's Python to copy its installed packages")
if work.exists() and any(work.iterdir()):
    raise SystemExit("Choose an empty scratch directory")
clone = work / "clone"
base = "f8eef6011d798e5ab5ae55c688e68a4df790b0a6"
data = work / "profile"
menu = work / "menu"
run = work / "run"
install = work / "install"
state = data / "update" / hashlib.sha1(str(clone).lower().encode()).hexdigest()[:10]
for d in (state, menu, clone):
    d.mkdir(exist_ok=True, parents=True)
os.environ.update(YAPPR_TEST_VAULT=f"YapprFixture-{os.getpid()}", YAPPR_DATA_DIR=str(data), YAPPR_START_MENU=str(menu), YAPPR_RUN_FILE=str(run),
                  YAPPR_INSTALL_DIR=str(install), YAPPR_TEST_CHORD="alt+win",
                  YAPPR_UPDATE_RELEASES_URL=(work / "latest.json").as_uri(),
                  YAPPR_UPDATE_HEALTHY_WAIT_S="90", BRIDGE_STATE=str(state))


def git(*args):
    return subprocess.check_output(["git", "-C", clone, *args]).decode().strip()


git("init", "-qb", "main")
git("fetch", "-q", "--no-tags", str(repo), base)
git("checkout", "-B", "main", "FETCH_HEAD")
assert git("rev-parse", "HEAD") == base
venv = clone / ".venv"
shutil.copytree(sys.prefix, venv, ignore=shutil.ignore_patterns("__editable__*", "__pycache__"))
py = venv / "Scripts/python.exe"
pyw = py.with_name("pythonw.exe")
subprocess.run([py, "-m", "pip", "install", "--disable-pip-version-check",
                "-e", clone, "--no-deps"], cwd=clone, check=True)
helper = state / "old-helper.py"
helper.write_bytes(subprocess.check_output(["git", "-C", repo, "show", "f8eef60:yappr/update_helper.py"]))
print("helper SHA256", hashlib.sha256(helper.read_bytes()).hexdigest(), flush=True)
# Keep rollback's real Python entry point out of the live desktop and real registry.
# Run its selfcheck in place of starting tray/hotkeys, then report to the old helper.
(venv / "Lib/site-packages/sitecustomize.py").write_text("""
import os,sys,subprocess,pathlib
nonce = os.environ.get("YAPPR_UPDATE_NONCE")
if nonce and pathlib.Path('yappr/__main__.py').is_file() and 'from .app import main' in pathlib.Path('yappr/__main__.py').read_text():
    os.environ.pop("YAPPR_UPDATE_NONCE")
    st = pathlib.Path(os.environ["BRIDGE_STATE"])
    rc = subprocess.call([sys.executable,"-m","yappr","--selfcheck"])
    (st/"python-selfcheck").write_text(str(rc))
    if not rc:
        (st/("healthy-"+nonce)).write_text("ok")
    os._exit(rc)
""")
(clone / ".yappr-update").write_text("releases")
for name in ["install.ps1", "Cargo.toml", "pyproject.toml", "yappr/__init__.py",
             "yappr/__main__.py", "yappr/update_helper.py"]:
    shutil.copyfile(repo / name, clone / name)
    git("add", name)
git("-c", "user.name=test", "-c", "user.email=test@localhost", "commit", "-qm", "native handoff")
new = git("rev-parse", "HEAD")
git("reset", "--keep", base)
plan = dict(root=str(clone), state_dir=str(state), old=base, new=new, branch="main", label="0.2.0",
            python=str(py), pythonw=str(pyw), wait_pid=0, mutex="")
(state / "plan.json").write_text(json.dumps(plan))
profile = {"settings.json": {"retention_days": 31, "meetings_dir": str(work / "notes")},
           "dictionary.json": ["Yappr"], "history.jsonl": {"text": "fixture"},
           "usage.jsonl": {"seconds": 12}}
for name, value in profile.items():
    (work / name).write_text(json.dumps(value))
    shutil.copyfile(work / name, data / name)
run.write_text(f'"{pyw}" -m yappr')
old = run.read_text()
service = "native-migration-test-" + uuid.uuid4().hex
keyring.set_password(service, "test", "fixture")
try:
    for broken in [True, False]:
        mode = "badcheck" if broken else "native"
        cmd = """
if (!$env:BRIDGE_NATIVE) { . ./tools/e2e_update_rust.ps1 -Work $env:BRIDGE_WORK -FixturesOnly }
$s=(New-Object -ComObject WScript.Shell).CreateShortcut("$env:YAPPR_START_MENU\\Yappr.lnk")
$s.TargetPath=$env:BRIDGE_PY
$s.Arguments='-m yappr'
$s.Save()
if (!$env:BRIDGE_NATIVE) { Publish-Fixture 'v0.2.0' $env:BRIDGE_MODE }"""
        if (work / "v0.2.0").exists():
            (work / "v0.2.0").rename(work / uuid.uuid4().hex)
        if installed:
            archive = repo / "dist/yappr-windows-x64.zip"
            if broken:
                bad = work / archive.name
                with zipfile.ZipFile(archive) as src, zipfile.ZipFile(bad, "w") as dest:
                    for n in src.namelist():
                        if n != "onnxruntime.dll":
                            dest.writestr(n, src.read(n))
                archive = bad
            digest = work / (archive.name + ".sha256")
            digest.write_text(hashlib.sha256(archive.read_bytes()).hexdigest())
            assets = [dict(name=f.name, browser_download_url=f.as_uri()) for f in (archive, digest)]
            (work / "latest.json").write_text(json.dumps(dict(tag_name="v0.2.0", assets=assets)))
            (data / ".onboarded").touch()
            os.environ.update(BRIDGE_NATIVE="1", YAPPR_API_KEY="fixture-key",
                              YAPPR_FAKE_MIC=str(work / "missing.wav"))
        subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", cmd],
                       cwd=repo, check=True, env=dict(os.environ, BRIDGE_MODE=mode, BRIDGE_WORK=str(work), BRIDGE_PY=str(pyw)))
        rc = subprocess.call([py, "-I", helper, state / "plan.json"], cwd=state)
        print((state / "helper.log").read_text(), flush=True)
        result = json.loads((state / "last-update.json").read_text())
        assert all((data / n).read_bytes() == (work / n).read_bytes() for n in profile)
        assert keyring.get_password(service, "test") == "fixture"
        target = subprocess.check_output(["powershell", "-NoProfile", "-Command",
            '(New-Object -ComObject WScript.Shell).CreateShortcut("$env:YAPPR_START_MENU\\Yappr.lnk").TargetPath']).decode().strip()
        if broken:
            assert rc == 2 and result["rolled_back"] and git("rev-parse", "HEAD") == base
            assert "self-check" in result["reason"] and (state / "python-selfcheck").read_text() == "0"
            assert run.read_text() == old and Path(target) == pyw
        else:
            assert rc == 0 and result["ok"] and git("rev-parse", "HEAD") == new
            if installed:
                assert "Yappr started" in (data / "yappr.log").read_text(encoding="utf8")
                end = time.monotonic() + 90
                while "notification: Yappr updated to" not in (data / "yappr.log").read_text(encoding="utf8"):
                    assert time.monotonic() < end, "the new app did not report the update"
                    time.sleep(.25)
                print("PASS update notice after leaving Python", flush=True)
            else:
                assert (data / "ran").read_text() == "native"
            assert run.read_text() == f'"{install / "yappr.exe"}"' and Path(target) == install / "yappr.exe"
        print("PASS", mode, "settings dictionary history usage credential shortcut Run", flush=True)
finally:
    keyring.delete_password(service, "test")
    if installed:
        import psutil
        for proc in psutil.process_iter(["name"]):
            try:
                if proc.info["name"] == "yappr.exe" and Path(proc.exe()).is_relative_to(install):
                    proc.terminate()
            except psutil.Error:
                pass
