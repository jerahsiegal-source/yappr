"""Exercise the real WebView on each page with the platform demo's fixture RPC."""
from pathlib import Path
import ctypes, json, os, subprocess, time, sys
from ctypes import wintypes
import psutil
u = ctypes.windll.user32
root = Path(os.environ["YAPPR_DATA_DIR"])
import hashlib
os.environ["YAPPR_TEST_VAULT"] = "YapprFixture-" + hashlib.sha1(str(root.resolve()).lower().encode()).hexdigest()[:10]
for page in sys.argv[1:] or ("today","notes","words","settings","welcome"):
    folder = root / ("window-"+page+str(time.time_ns()))
    folder.mkdir(parents=True)
    env = dict(os.environ,YAPPR_WINDOW_TEST_DIR=str(folder))
    with subprocess.Popen([Path(os.environ.get("YAPPR_DEMO","target/debug/examples/platform.exe")).resolve(),"window",page],env=env) as p:
        try:
            deadline = time.monotonic()+40
            answer = ""
            while time.monotonic()<deadline and p.poll() is None:
                stem = folder/str(time.time_ns())
                query = "document.body.innerText.slice(0,400)"
                if page=="welcome":
                    query = "document.querySelector('#welcome').innerText.slice(0,400)"
                stem.with_suffix(".js").write_text(query)
                output = stem.with_suffix(".out")
                while not output.exists() and time.monotonic()<deadline and p.poll() is None:
                    time.sleep(.1)
                if not output.exists(): break
                try:
                    result = json.loads(output.read_text(encoding="utf-8"))
                except json.JSONDecodeError:
                    time.sleep(.1)
                    continue
                answer = result.get("value","")
                if len(answer)>80: break
                time.sleep(.3)
            print(page,ascii(answer),flush=True)
            assert len(answer)>80 and "Something went wrong" not in answer, page
        finally:
            if p.poll() is None:
                children=psutil.Process(p.pid).children()
                @ctypes.WINFUNCTYPE(wintypes.BOOL,wintypes.HWND,wintypes.LPARAM)
                def close(hwnd,_):
                    pid=wintypes.DWORD()
                    u.GetWindowThreadProcessId(hwnd,ctypes.byref(pid))
                    if pid.value in [c.pid for c in children] and u.IsWindowVisible(hwnd):
                        u.PostMessageW(hwnd,0x10,0,0)
                    return True
                u.EnumWindows(close,0)
                try: p.wait(4)
                except subprocess.TimeoutExpired:
                    for c in children:
                        if c.is_running(): c.terminate()
                    p.terminate()
