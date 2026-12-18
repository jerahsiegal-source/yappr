"""Windows end-to-end benchmark. See README.md for the measurement protocol."""
import argparse
import ctypes
import hashlib
import json
import os
import platform
import re
import socket
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import winreg
import zipfile
from pathlib import Path
from time import perf_counter as now

import psutil
import soundfile as sf
from report import REPEATS as SUITES

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DATA = HERE / "data"
BASE = DATA / "base"
SOURCE = DATA / "source"
REV = "f8eef6011d798e5ab5ae55c688e68a4df790b0a6"
os.environ.update(YAPPR_TEST_VAULT=f"YapprFixture-{os.getpid()}", YAPPR_DATA_DIR=str(DATA), YAPPR_TEST_CHORD="alt+win")
sys.path.insert(0, str(BASE / "tools"))


def digest(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def installed():
    """Version folder of the scratch-installed release package (YAPPR_BENCH_INSTALL overrides the location)."""
    root = Path(os.environ.get("YAPPR_BENCH_INSTALL") or ROOT / "target/install")
    try:
        return root / "versions" / (root / "current.txt").read_text(encoding="utf-8-sig").strip()
    except FileNotFoundError:
        return root


def prepare():
    DATA.mkdir(exist_ok=True)
    if not (BASE / "yappr/app.py").exists():
        archive = DATA / "base.zip"
        subprocess.run(["git", "archive", "-o", archive, REV, "yappr", "tools"], cwd=ROOT, check=True)
        with zipfile.ZipFile(archive) as z:
            z.extractall(BASE)
    if not (SOURCE / "script.json").exists():
        subprocess.run([sys.executable, BASE / "tools/make_meeting.py", "8", SOURCE], check=True)
    mic, rate = sf.read(SOURCE / "mic.wav", frames=16000 * 12)
    sys_audio, _ = sf.read(SOURCE / "sys.wav", frames=len(mic))
    sf.write(DATA / "utterance.wav", mic + sys_audio, rate)
    sf.write(DATA / "silent.wav", mic * 0, rate)


def tracks(seconds):
    folder = DATA / str(seconds)
    folder.mkdir(exist_ok=True)
    for name in ("mic.wav", "sys.wav"):
        samples, rate = sf.read(SOURCE / name, dtype="int16")
        with sf.SoundFile(folder / name, "w", rate, 1, subtype="PCM_16") as out:
            left = seconds * rate
            while left:
                block = samples[:left]
                out.write(block)
                left -= len(block)
    return folder


def wait(fn, timeout=60, interval=.02):
    end = now() + timeout
    while now() < end:
        value = fn()
        if value:
            return value
        time.sleep(interval)
    raise TimeoutError(str(fn))


def desk_free():
    """Interactive trials need the keyboard. Wait until nobody has used it for 10 s."""
    class Last(ctypes.Structure):
        _fields_ = [("size",ctypes.c_uint),("tick",ctypes.c_uint)]
    last = Last(8)
    def idle():
        ctypes.windll.user32.GetLastInputInfo(ctypes.byref(last))
        return (ctypes.windll.kernel32.GetTickCount()-last.tick) % 2**32 > 10000
    wait(idle, 1800, .5)


def machine():
    c = psutil.cpu_times()
    return c.user + c.system


class Tree:
    """Job accounting includes exited processes. Enumerate current members for RAM."""
    def __init__(self, proc, row):
        self.k = ctypes.WinDLL("kernel32", use_last_error=True)
        self.k.CreateJobObjectW.restype = ctypes.c_void_p
        self.job = ctypes.c_void_p(self.k.CreateJobObjectW(None, None))
        # Win64 JOBOBJECT_EXTENDED_LIMIT_INFORMATION, LimitFlags at offset 16.
        limits = (ctypes.c_uint32 * 36)()
        limits[4] = 0x2000  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if not self.k.SetInformationJobObject(self.job, 9, ctypes.byref(limits), ctypes.sizeof(limits)):
            proc.kill()
            raise ctypes.WinError(ctypes.get_last_error())
        if not self.k.AssignProcessToJobObject(self.job, ctypes.c_void_p(int(proc._handle))):
            proc.kill()
            raise ctypes.WinError(ctypes.get_last_error())
        self.row = row
        self.row.setdefault("processes", {})
        self.row.setdefault("samples", [])
        self.done = threading.Event()
        self.error = None
        self.thread = threading.Thread(target=self.watch, daemon=True)
        self.thread.start()

    def query(self, kind, buffer):
        if not self.k.QueryInformationJobObject(self.job, kind, ctypes.byref(buffer),
                                                ctypes.sizeof(buffer), None):
            raise ctypes.WinError(ctypes.get_last_error())
        return buffer

    def cpu(self):
        return sum(self.query(1, (ctypes.c_longlong * 6)())[:2]) / 1e7

    def ram(self):
        ids = self.query(3, (ctypes.c_size_t * 257)())
        totals = [0, 0]
        for pid in ids[1:1 + (ids[0] >> 32)]:
            try:
                p = psutil.Process(pid)
                mem = p.memory_info()
                self.row["processes"][pid] = p.name()
                totals[0] += mem.rss
                totals[1] += mem.private
            except psutil.NoSuchProcess:
                continue
        if not totals[0]:
            raise RuntimeError("empty application job")
        return [round(x / 2**20, 3) for x in totals]

    def watch(self):
        try:
            while not self.done.is_set():
                self.row["samples"].append([round(now() - self.row["origin"], 3),
                                            *self.ram(), round(self.cpu(), 5)])
                self.done.wait(1 if self.row["suite"] == "idle" else .1)
        except Exception as exc:
            self.error = exc

    def close(self):
        self.done.set()
        self.thread.join()
        self.k.TerminateJobObject(self.job, 1)
        self.k.CloseHandle(self.job)
        if self.error:
            raise self.error


class Run:
    def __init__(self, suite, app, config, folder, server):
        self.suite, self.config, self.folder = suite, config, folder
        self.log = folder / config["log"]
        self.metrics = {}
        self.row = dict(suite=suite, app=app, metrics=self.metrics, machine=platform.node(),
                        os=platform.platform(), cores=psutil.cpu_count(), revision=REV if app=="baseline" else None,
                        input_sha256=digest(DATA / "utterance.wav"))
        self.env = {k:v for k,v in os.environ.items() if not k.startswith(("YAPPR_", "MURMUR_"))}
        self.env.update(YAPPR_TEST_VAULT=f"YapprFixture-{os.getpid()}", YAPPR_DATA_DIR=str(folder), YAPPR_TEST_CHORD="alt+win",
                        YAPPR_FAKE_MIC=str(DATA / "utterance.wav"), YAPPR_API_KEY="bench",
                        YAPPR_ANTHROPIC_API_KEY="bench", PYTHON_KEYRING_BACKEND="keyring.backends.null.Keyring",
                        APPDATA=str(folder), LOCALAPPDATA=str(folder), WEBVIEW2_USER_DATA_FOLDER=str(folder/"edge"),
                        PYTHONPATH=str(BASE), HF_HUB_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1",
                        CUDA_VISIBLE_DEVICES="-1", NO_PROXY="127.0.0.1,localhost")
        self.env[config["data_env"]] = str(folder)
        if suite not in ("rules","llm","back_to_back","interrupt","concurrent"):
            self.env["YAPPR_FAKE_MIC"] = str(DATA / "silent.wav")
            self.row["input_sha256"] = digest(DATA / "silent.wav")
        self.requests = DATA/f"requests-{server}.jsonl"
        self.before = self.requests.stat().st_size if self.requests.exists() else 0
        settings = dict(auto_update=False, llm_provider="openai", llm_model="bench",
                        llm_base_url=f"http://127.0.0.1:{server}/v1", use_llm_cleanup=suite=="llm",
                        # longer than the utterance, so the model is never dropped mid-dictation
                        stt_idle_unload_min=.5 if suite=="rules" else 10,
                        meetings_dir=str(folder/"notes"), read_speed=2.0 if suite in ("read20","stops") else 1.3)
        self.row["settings"] = settings
        (folder/"settings.json").write_text(json.dumps(settings))
        (folder/".onboarded").touch()
        if suite in ("window","meeting","long","concurrent"):
            self.env.update(YAPPR_TEST_OPEN_WINDOW="today", YAPPR_WINDOW_TEST_DIR=str(folder))
        if suite in ("meeting","long","concurrent"):
            seconds = 5410 if suite=="long" else 330
            source = tracks(seconds)
            self.row.update(seconds=seconds, speed=20, tracks=[digest(source/name) for name in ("mic.wav","sys.wav")])
            self.env.update(YAPPR_FAKE_MEETING=str(source), YAPPR_FAKE_MEETING_SPEED="20")

    def read(self):
        return self.log.read_text(encoding="utf8", errors="replace")[self.offset:] if self.log.exists() else ""

    def event(self, pattern, timeout=90):
        try:
            return wait(lambda: re.search(pattern, self.read()), timeout, .01)
        except TimeoutError:
            raise TimeoutError(pattern + " " + self.read()[-500:])

    def memory(self, name, peak=False):
        values = [max(x) for x in zip(*(s[1:3] for s in self.row["samples"][self.begin:]))] if peak else self.tree.ram()
        for measure, value in zip(("ws","private"), values, strict=True):
            self.metrics[f"{name}.{measure}_MiB"] = value

    def launch(self, phase):
        # Baseline migrates the legacy autorun value even with a test profile.
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run") as key:
            try:
                winreg.QueryValueEx(key, "Murmur")
            except FileNotFoundError:
                pass
            else:
                raise RuntimeError("legacy autorun migration possible")
        args = dict(base=BASE, root=ROOT, pythonw=Path(sys.executable).with_name("pythonw.exe"), installed=installed())
        cmd = [s.format(**args) for s in self.config["command"]]
        self.row["exe_sha256"] = digest(cmd[0])
        if self.row["app"]!="baseline":
            tag = args["installed"]/"tag"
            self.row["revision"] = tag.read_text(encoding="utf-8-sig").strip() if tag.exists() else None
        self.offset = 0
        self.offset = len(self.read())
        busy = machine()
        t = now()
        self.row.setdefault("origin", t)
        passive = self.suite in ("idle","window","meeting","long")
        cwd = self.config["cwd"].format(**args)
        if passive:
            from private_desktop import Passive
            proc = Passive(cmd,cwd,self.env)
        else:
            proc = subprocess.Popen(cmd, cwd=cwd, env=self.env, creationflags=subprocess.CREATE_NO_WINDOW)
        self.tree = Tree(proc, self.row)
        try:
            if passive:
                proc.resume()
            self.event("Yappr started")
            if self.suite=="startup":
                self.metrics[phase+".started_s"] = now()-t
                from desktop import probe
                probe(self)
                self.metrics[phase+".hotkeys_s"] = now()-t
            else:
                self.event("voice model loaded in ")
                time.sleep(1)
                if passive:
                    self.row["desktop_pids"] = proc.verify(self.row["processes"])
                if "hotkey " in self.read():
                    raise RuntimeError("unexpected hotkey before workload")
                self.begin = len(self.row["samples"])
                cpu = self.tree.cpu()
                start = now()
                if self.suite=="idle":
                    self.memory("ready")
                    time.sleep(600)
                else:
                    from desktop import workload
                    workload(self)
                self.metrics["cpu_s"] = self.tree.cpu()-cpu
                self.row["work_s"] = now()-start
        finally:
            try:
                elapsed = now()-t
                cpu = self.tree.cpu()
                self.row.setdefault("load", {})[phase] = dict(wall_s=elapsed, cpu_s=cpu,
                    other_cpu_pct=100*(machine()-busy-cpu)/elapsed/psutil.cpu_count())
                if self.suite=="startup":
                    self.metrics[phase+".cpu_s"] = cpu
            finally:
                if self.suite in ("rules", "llm", "back_to_back", "interrupt", "concurrent"):
                    time.sleep(1.3)  # allow the app's one-second clipboard restoration
                self.tree.close()
                proc.wait(10)
            self.row.setdefault("events", {})[phase] = [line for line in self.read().splitlines()
                if re.search(r"INFO yappr(?:\.(app|tts|stt|meeting))?: (Yappr started|hotkey |voice model|STT model|meeting chunk|read |dictation |window opened)",line)]


def run(suite, app, config, out, i, port):
    if suite not in ("idle","window","meeting","long"):
        desk_free()
    folder = Path(tempfile.mkdtemp(dir=DATA))
    obj = Run(suite, app, config, folder, port)
    obj.row.update(started=time.strftime("%Y-%m-%dT%H:%M:%S%z"), iteration=i)
    print(obj.row["started"], suite, app, i, flush=True)
    try:
        if suite=="startup":
            import desktop  # import dependencies outside the timed path
            # Touch and hash 512 MiB of unrelated data immediately before launch.
            hashlib.sha256(bytearray(b"x") * (512 << 20)).digest()
            obj.launch("cold")
            obj.launch("warm")
        else:
            obj.launch(suite)
        if suite!="startup":
            expected = {
                "rules":["start","stop"], "llm":["start","stop"],
                "back_to_back":["start","stop"]*2, "concurrent":["start","stop"],
                "interrupt":["read","start","stop"],
                "read13":["read","read_pause","read_pause","read"],
                "read20":["read","read_pause","read_pause","read"],
                "stops":["read","read_pause","read_pause","read"]*12,
            }
            if re.findall(r"hotkey (\w+) \(",obj.read())!=expected.get(suite,[]):
                raise RuntimeError("unexpected desktop hotkey sequence")
        requests = []
        if obj.requests.exists():
            with obj.requests.open("rb") as log:
                log.seek(obj.before)
                requests = [json.loads(line)["bytes"] for line in log]
        obj.row["fake_request_bytes"] = requests
        if len(requests)!=int(suite in ("llm","long","meeting","concurrent")):
            raise RuntimeError("unexpected fake LLM request count")
    except Exception as exc:
        traceback.print_exc()
        obj.row["error"] = type(exc).__name__ + ": " + str(exc)[:600]
    finally:
        obj.row.pop("origin", None)
        path = out / app
        path.mkdir(exist_ok=True, parents=True)
        (path/f"{suite}-{i:02}.json").write_text(json.dumps(obj.row, indent=1), encoding="utf8")
        print(obj.metrics, flush=True)
    return "error" not in obj.row


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("suites", nargs="+", choices=[*SUITES,"all"])
    parser.add_argument("--apps", nargs="+", default=["baseline"])
    parser.add_argument("--runs", type=int)
    parser.add_argument("--start", type=int, default=1)
    parser.add_argument("--out", type=Path, default=ROOT/"loop/evidence/bench")
    args = parser.parse_args()
    configs = json.loads((HERE/"apps.json").read_text())
    prepare()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1",0))
        port = sock.getsockname()[1]
    server = subprocess.Popen([sys.executable, BASE/"tools/fake_llm.py", str(port), DATA/f"requests-{port}.jsonl"],
                              creationflags=subprocess.CREATE_NO_WINDOW)
    missing = []
    try:
        def listening():
            with socket.socket() as client:
                return client.connect_ex(("127.0.0.1",port)) == 0 and server.poll() is None
        wait(listening, 15)
        for suite in SUITES if "all" in args.suites else args.suites:
            for i in range(args.start, args.start+(args.runs or SUITES[suite])):
                for app in args.apps:
                    # A shared desktop disturbs some trials. Keep each failure on
                    # record and repeat the trial, at most five times.
                    for attempt in range(6):
                        if run(suite, app, configs[app], args.out, i, port):
                            break
                        bad = args.out/"rejected"
                        bad.mkdir(exist_ok=True, parents=True)
                        (args.out/app/f"{suite}-{i:02}.json").replace(
                            bad/f"{app}-{suite}-{i:02}-{time.time_ns()}.json")
                    else:
                        missing.append(f"{app} {suite} {i}")
    finally:
        server.terminate()
        server.wait()
    print("missing trials:", missing)
    return bool(missing)


if __name__=="__main__":
    sys.exit(main())
