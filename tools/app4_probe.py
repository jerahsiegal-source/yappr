"""Run one installed probe in a non-inheritable Windows kill-on-close job."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import hashlib
import os
import subprocess
import sys
import time

kernel = c.WinDLL("kernel32", use_last_error=True)
kernel.CreateJobObjectW.restype = w.HANDLE
job = w.HANDLE(kernel.CreateJobObjectW(None, None))


def check(ok):
    if not ok:
        raise c.WinError(c.get_last_error())


def members():
    # JOBOBJECT_BASIC_PROCESS_ID_LIST header and ULONG_PTR entries (Windows x64)
    buf = (c.c_size_t * 1025)()
    check(kernel.QueryInformationJobObject(job, 3, buf, c.sizeof(buf), None))
    return list(buf[1:1 + (buf[0] >> 32)])


def clear_fixture_key(profile):
    from keyring.backends.Windows import WinVaultKeyring
    assert profile.parent == Path("target").resolve() and profile.name.startswith("trial-")
    service = "YapprFixture-" + hashlib.sha1(str(profile.resolve()).lower().encode()).hexdigest()[:10]
    vault = WinVaultKeyring()
    key = vault.get_password(service, "llm-api-key")
    if key is not None:
        assert key in ("synthetic-app4", "synthetic-app4-replaced")
        vault.delete_password(service, "llm-api-key")
    assert vault.get_password(service, "llm-api-key") is None
    print("scratch provider credential absent", flush=True)


def main():
    check(job)
    limits = c.create_string_buffer(144)  # JOBOBJECT_EXTENDED_LIMIT_INFORMATION, x64
    w.DWORD.from_buffer(limits, 16).value = 0x2000
    check(kernel.SetInformationJobObject(job, 9, limits, c.sizeof(limits)))
    scratch = Path("target").resolve()
    profile = scratch / ("trial-" + str(time.time_ns()))
    install = scratch / "install"
    app = install / "versions" / (install / "current.txt").read_text().strip() / "yappr.exe"
    assert app.is_file() and app.resolve().is_relative_to(install)
    env = {k: v for k, v in os.environ.items() if not k.startswith(("YAPPR_", "MURMUR_"))
           and k not in ("ESPEAK_DIR", "ORT_DYLIB_PATH", "PORTAUDIO_DLL")}
    env.update(YAPPR_TEST_VAULT="YapprFixture-" + hashlib.sha1(str(profile.resolve()).lower().encode()).hexdigest()[:10],
               YAPPR_DATA_DIR=str(profile), YAPPR_RUN_FILE=str(scratch / "run"),
               YAPPR_START_MENU=str(scratch / "menu"), YAPPR_TEST_CHORD="alt+win",
               YAPPR_EVIDENCE=os.environ.get("PROBE_EVIDENCE") or ("loop/evidence/app5" if "--app5" in sys.argv else "loop/evidence/app4"),
               YAPPR_INSTALL_DIR=str(install), YAPPR_EXE=str(app),
               PYTHONPATH=str(scratch / "base"), HF_HUB_OFFLINE="1",
               PYTHONUTF8="1", PYTHON_KEYRING_BACKEND="keyring.backends.null.Keyring")
    if any(flag in sys.argv for flag in ("--fixes1","--mme","--mic-long","--summary-quit")):
        env["YAPPR_EVIDENCE"]="loop/evidence/fixes1"
    if "--fixes2" in sys.argv:
        env["YAPPR_EVIDENCE"]="loop/evidence/fixes2"
        env["YAPPR_TEST_NOTICES"]="1"
        env["YAPPR_DEBUG"]="1"
        env["YAPPR_UPDATE_POLL_S"]="0.5"
    # Gate all imports and child creation until job assignment succeeds.
    driver = "tools/app3_update.py" if "--updates" in sys.argv else "crates/app/examples/real_probe.py"
    if "--launch-install" in sys.argv:
        driver = "tools/app5_launch.py"
    # Use the actual interpreter so the venv redirector cannot spawn a
    # second Python process before assignment. Restore the venv search path.
    code = ("import sys,runpy; assert sys.stdin.buffer.read(1)==b'1';"
            f"sys.executable={sys.executable!r};sys.path.extend({sys.path!r});"
            f"runpy.run_path({driver!r},run_name='__main__')")
    proc = subprocess.Popen([sys._base_executable, "-S", "-c", code, *sys.argv[1:]],
                            stdin=subprocess.PIPE, env=env)
    print(profile.name, sys.argv[1:], proc.pid, flush=True)
    try:
        check(kernel.AssignProcessToJobObject(job, w.HANDLE(proc._handle)))
        assert proc.pid in members()
        proc.communicate(b"1", timeout=420)
        return proc.returncode
    finally:
        print("job before cleanup", members(), flush=True)
        check(kernel.TerminateJobObject(job, 1))
        if proc.poll() is None:
            proc.kill()
        proc.wait(timeout=10)
        deadline = time.monotonic() + 15
        while members() and time.monotonic() < deadline:
            time.sleep(.1)
        print("job survivors", members(), flush=True)
        assert not members()
        kernel.CloseHandle(job)
        if "--migration" in sys.argv:
            from keyring.backends.Windows import WinVaultKeyring
            vault = WinVaultKeyring()
            service = "YapprFixture-" + hashlib.sha1(str(profile.resolve()).lower().encode()).hexdigest()[:10]
            for name in (service, service+"-legacy"):
                for user in ("llm-api-key", "anthropic-api-key"):
                    while (value := vault.get_password(name, user)) is not None:
                        assert value in ("synthetic-old", "synthetic-kept", "synthetic-extra")
                        vault.delete_password(name, user)
                    assert vault.get_password(name, user) is None
            print("both scratch migration services empty", flush=True)
        if "--credentials" in sys.argv or "--fixes2" in sys.argv:
            clear_fixture_key(profile)


if __name__ == "__main__":
    sys.exit(main())
