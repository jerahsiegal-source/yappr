"""Real desktop and file observations shared by both executables."""
import ctypes
import hashlib
import json
import re
import subprocess
import sys
import threading
import time
from contextlib import contextmanager
from pathlib import Path
from time import perf_counter as now

from e2e_read import ALT, CTRL, P, X, Loopback, key

WIN = 0x5B  # Alt+Win: other apps on a shared desktop react to Ctrl+Shift
from __main__ import wait, digest

user = ctypes.WinDLL("user32")
user.FindWindowW.restype = user.GetForegroundWindow.restype = ctypes.c_void_p


def activate(hwnd):
    """Windows denies focus to a new window while another app had the last input.
    A neutral key (as in tools/focus_window.py) lifts that without side effects."""
    def attempt():
        if user.GetForegroundWindow()==hwnd:
            return True
        key(0xE8)
        key(0xE8, True)
        user.SetForegroundWindow(ctypes.c_void_p(hwnd))
        return user.GetForegroundWindow()==hwnd
    wait(attempt, 5, .1)


@contextmanager
def editor(run, read=False):
    if read:
        passage = "\n".join(f"Step {i}. When will the new train arrive? We expect it on Friday morning. "
            "Please ask Dana to check the schedule and call us before lunch." for i in range(1, 91))
        (run.folder/"passage.txt").write_text(passage, encoding="utf8")
        run.row["passage_sha256"] = digest(run.folder/"passage.txt")
    with subprocess.Popen([sys.executable, Path(__file__).with_name("target.py"), run.folder,
                           "read" if read else "empty"], creationflags=subprocess.CREATE_NO_WINDOW) as proc:
        try:
            hwnd = wait(lambda: user.FindWindowW(None, run.folder.name), 20)
            activate(hwnd)
            time.sleep(.35)
            def focused():
                if user.GetForegroundWindow()!=hwnd:
                    raise RuntimeError("editor lost focus")
            focused()
            yield focused
        finally:
            proc.terminate()


def press(*keys, hold=.03, before_release=None):
    down = []
    try:
        for vk in keys:
            t = now()
            key(vk)
            down.append(vk)
            if vk!=keys[-1]:
                time.sleep(.015)
        time.sleep(hold)
        if before_release:
            before_release()
        return t, now()
    finally:
        for vk in reversed(down):
            key(vk, True)


def probe(run):
    # A short tap is cancelled, but logs the initial press.
    for _ in range(100):
        press(ALT, WIN, hold=.008)
        time.sleep(.025)
        if "hotkey start (" in run.read():
            return
    raise TimeoutError("hook did not respond")


def dictate(run, count=1, focused=None):
    releases = []
    for i in range(count):
        if i:
            time.sleep(.15)
        focused()
        _, released = press(ALT, WIN, hold=12.35, before_release=focused)
        releases.append(released)
        focused()
    path = run.folder/"changes"
    def changes():
        if path.exists():
            rows = [json.loads(line) for line in path.read_text().splitlines() if line.endswith("]")]
            return [r for r in rows if r[0]>=releases[0] and r[1]]
        return []
    wait(lambda: len(changes())>=count, 35)
    pattern = r"dictation ([\d.]+)s audio -> ready in ([\d.]+)s \(stt ([\d.]+)s, (\w+)\)"
    wait(lambda: len(re.findall(pattern,run.read()))>=count, 20)
    events = re.findall(pattern,run.read())
    rows = changes()
    run.row.update(pastes=rows, releases=releases, dictations=events)
    history = [json.loads(line) for line in (run.folder/"history.jsonl").read_text(encoding="utf8").splitlines()]
    if len(rows)!=count or len(events)!=count or len(history)!=count:
        raise ValueError("unexpected paste count")
    expected = ""
    for i, (event,row,release) in enumerate(zip(events,rows,releases)):
        expected += history[i]["text"]
        if not history[i]["pasted"] or hashlib.sha256(expected.encode()).hexdigest()!=row[2]:
            raise ValueError("editor content differs from dictation history")
        if not 12<=float(event[0])<=12.9:
            raise ValueError("wrong audio duration")
        if event[-1]!=("llm" if run.suite=="llm" else "rules") or row[0]<release:
            raise ValueError("wrong cleanup path or paste ordering")
        run.metrics[("paste" if not i else "back_to_back")+ "_s"] = row[0]-release


def loud(lb, since):
    return [t for t,r in lb.window(since, now()) if r>.002]


def sound(lb, since):
    return wait(lambda: next(iter(loud(lb,since)),None), 15, .01)


def quiet(lb, since):
    time.sleep(1)
    times = loud(lb, since)
    if times and times[-1]-since>.6:
        raise RuntimeError("sound persisted after pause/stop")
    return times[-1]-since if times else 0.


def playback(run):
    with editor(run, True) as focused:
        lb = Loopback()
        try:
            time.sleep(.8)
            if loud(lb, now()-.7):
                raise RuntimeError("other sound detected")
            focused()
            t, _ = press(CTRL,ALT,X)
            run.metrics["first_audio_s"] = sound(lb,t)-t
            run.event(r"hotkey read \(", 3)
            time.sleep(4)
            focused()
            if run.suite=="interrupt":
                # Keep selection. Dictation replaces its contents.
                start = now()
                dictate(run,1,focused)
                tail = loud(lb,start)
                if tail and tail[-1]-start>.8:
                    raise RuntimeError("reading continued during dictation")
                run.metrics["interrupt_s"] = tail[-1]-start if tail else 0
            else:
                sound(lb,now())
                pause,_ = press(CTRL,ALT,P)
                run.metrics["pause_s"] = quiet(lb,pause)
                focused()
                resume,_ = press(CTRL,ALT,P)
                run.metrics["resume_s"] = sound(lb,resume)-resume
                time.sleep(12)
                sound(lb,now())
                focused()
                stop,_ = press(CTRL,ALT,X)
                run.metrics["stop_s"] = quiet(lb,stop)
                if run.read().count("hotkey read_pause (")!=2:
                    raise ValueError("missing pause/resume events")
            match = run.event(r"read stopped at ([\d.]+)x: (\d+) chars, (\d+) chunks, first audio ([\d.]+)s "
                              r"\(first synth (.*?)s\), gaps (\d+) \(([\d.]+)s\), device underflows (\d+)", 8)
            speed, chars, chunks, first, synth, gaps, seconds, underflows = match.groups()
            if float(speed)!=run.row["settings"]["read_speed"] or int(chars)<5000:
                raise ValueError("wrong speed or selection")
            run.metrics.update(gaps=int(gaps), gap_s=float(seconds), device_underflows=int(underflows))
            run.memory("peak",True)
        finally:
            lb.s.close()
            lb.pa.terminate()


STOPS = 12


def stops(run):
    """Pause and stop at many seeded positions in the speech. One stop per trial, as in
    read13/read20, lands on the same word each time and so also measures that word."""
    import random
    delays = random.Random(1)
    with editor(run, True) as focused:
        lb = Loopback()
        taken = dict(pause=[], stop=[])
        run.row["latencies_s"] = taken
        try:
            for _ in range(STOPS):
                time.sleep(.8)
                focused()
                t, _ = press(CTRL,ALT,X)
                sound(lb,t)
                for name, vk in (("pause",P),("stop",X)):
                    time.sleep(delays.uniform(1.5,4))
                    focused()
                    sound(lb,now())
                    t, _ = press(CTRL,ALT,vk)
                    taken[name].append(quiet(lb,t))
                    if name=="pause":
                        focused()
                        t, _ = press(CTRL,ALT,P)
                        sound(lb,t)
            for name, values in taken.items():
                run.metrics[name+"_median_s"] = sorted(values)[len(values)//2]
                run.metrics[name+"_worst_s"] = max(values)
        finally:
            lb.s.close()
            lb.pa.terminate()


def js(run, code, retries=5):
    p = run.folder/f"{time.time_ns()}.js"
    tmp = p.with_suffix(".tmp")
    tmp.write_text(code)
    tmp.replace(p)
    out = p.with_suffix(".out")
    # Python writes the reply, then removes the request. Rust removes the request first.
    wait(lambda: not p.exists() and out.exists(),30)
    result = json.loads(out.read_text())
    if not result["ok"]:
        if retries and "Permission denied" in result["value"] and p.name in result["value"]:
            # Driver could not read the file, so the operation did not run.
            time.sleep(.3)
            return js(run,code,retries-1)
        raise RuntimeError(result["value"])
    return result.get("value")  # Rust omits an undefined result, Python sends null


def window(run):
    run.event("window opened")
    wait(lambda: js(run,"Boolean(window.pywebview && window.pywebview.api && document.querySelector('#mt'))"), 35,.2)
    time.sleep(2)
    if not any(name.lower()=="msedgewebview2.exe" for name in run.row["processes"].values()):
        raise RuntimeError("missing WebView2 in measured tree")
    run.memory("open")


LOOP = """
import time
while True:
    t = time.perf_counter()
    sum(i*i%7 for i in range(300000))
    end = time.perf_counter()
    print(t, end, flush=True)
"""


def meeting(run):
    window(run)
    folder = run.folder
    timing = folder/"foreground"
    with timing.open("w") as f, subprocess.Popen([sys.executable,"-u","-c",LOOP],stdout=f,
                                                  creationflags=subprocess.CREATE_NO_WINDOW) as loop:
        try:
            wait(lambda: timing.stat().st_size>0,30)
            time.sleep(2)
            js(run,"void api('toggle_meeting')")
            state = wait(lambda: next((folder/"notes").glob("*/state.json"),None))
            start = now()
            if run.suite=="long":
                trace = []
                run.row["chunk_trace"] = trace

                def observe():
                    # A new file means the previous 300 s are complete.
                    # One row per boundary, including queueing under load.
                    boundaries = {}
                    while not run.tree.done.wait(.1):
                        t = now()-start
                        for p in (state.parent/"audio").glob("mic_*.flac"):
                            i = int(p.stem.split("_")[1])-1
                            if i>=0:
                                boundaries.setdefault(i,t)
                        log = run.read()
                        while f"meeting chunk {len(trace)} transcribed" in log:
                            i = len(trace)
                            boundary = boundaries.get(i)
                            trace.append(dict(chunk=i, boundary_s=boundary, done_s=t,
                                              latency_s=t-boundary if boundary is not None else None))
                        if len(trace)>=18:
                            return

                observer = threading.Thread(target=observe, daemon=True)
                observer.start()
            next_file = state.parent/"audio/mic_0001.flac"
            def first_chunk():
                wait(next_file.exists, 90)
                boundary = now()
                run.begin = max(0,len(run.row["samples"])-1)
                chunk_cpu = run.tree.cpu()
                run.event("meeting chunk 0 transcribed", 1200)
                done = now()
                run.metrics["chunk_cpu_s"] = run.tree.cpu()-chunk_cpu
                run.metrics["chunk_s"] = done-boundary
                run.memory("chunk_peak",True)
                return boundary,done

            if run.suite=="concurrent":
                from concurrent.futures import ThreadPoolExecutor
                with ThreadPoolExecutor(1) as worker:
                    observed = worker.submit(first_chunk)
                    with editor(run) as focused:
                        dictate(run,1,focused)
                    boundary,done = observed.result()
            else:
                boundary,done = first_chunk()
        finally:
            loop.terminate()
    stamps = [tuple(map(float,line.split())) for line in timing.read_text().splitlines(keepends=True)
              if line.endswith("\n") and len(line.split())==2]
    run.row["throughput_batches"] = [sum(a<=x<y<=b for x,y in stamps)
                                     for a,b in ((start-1.5,start-.3),(boundary,done))]
    def throughput(a,b):
        inside = [y-x for x,y in stamps if a<=x<y<=b]
        return len(inside)/sum(inside)
    before, during = throughput(start-1.5,start-.3), throughput(boundary,done)
    run.row.update(idle_loops_s=before, chunk_loops_s=during)
    run.metrics["foreground_loss_pct"] = 100*(1-during/before)
    time.sleep(max(0, start+run.row["seconds"]/run.row["speed"]+1-now()))
    stop = now()
    final_cpu = run.tree.cpu()
    js(run,"void api('toggle_meeting')")
    def finalized():
        try:
            data = json.loads(state.read_text(encoding="utf8"))
            return data if data.get("finished") else None
        except (ValueError,PermissionError):
            return None
    status = wait(finalized,10800 if run.suite=="long" else 1200,.1)
    run.metrics["finalize_s"] = now()-stop
    run.metrics["finalize_cpu_s"] = run.tree.cpu()-final_cpu
    run.row.update(recording_s=stop-start,status=status)
    chunks = re.findall(r"meeting chunk (\d+) transcribed \((\d+)\+(\d+) segments\)",run.read())
    run.row["chunks"] = chunks
    if run.suite=="long":
        observer.join(2)
        if len(trace)<18 or any(r["latency_s"] is None for r in trace[:18]):
            raise RuntimeError("incomplete chunk trace")
        latencies = sorted(r["latency_s"] for r in trace[:18])
        run.metrics["within_call_median_s"] = sum(latencies[8:10])/2
        run.metrics["within_call_p95_s"] = latencies[-1]
    run.row["transcript_sha256"] = digest(state.parent/"transcript.md")
    if (status.get("error") or status["failed_chunks"] or len(chunks)!=run.row["seconds"]//300+1
            or any(not int(a) or not int(b) for _,a,b in chunks[:-1])
            or not (state.parent/"summary.md").exists()):
        raise RuntimeError("incomplete meeting")
    run.memory("session_peak",True)


def workload(run):
    if run.suite=="window":
        window(run)
    elif run.suite=="stops":
        stops(run)
    elif run.suite in ("long","meeting","concurrent"):
        meeting(run)
    elif run.suite in ("rules","llm","back_to_back"):
        run.memory("ready")
        with editor(run) as focused:
            dictate(run,2 if run.suite=="back_to_back" else 1,focused)
        run.memory("peak",True)
        run.metrics["active_cpu_s"] = run.tree.cpu()-run.row["samples"][run.begin][3]
        if run.suite=="rules":
            run.event(r"dictation [^\n]+ -> ready in [^\n]+\n[\s\S]*STT model unloaded \(idle\)",90)
            time.sleep(1)
            run.memory("unloaded")
    else:
        playback(run)
