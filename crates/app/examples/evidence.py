"""Windows proof harness only. Use the baseline interpreter and an archived f8eef60."""
from pathlib import Path
import ctypes as c, os, subprocess, sys, time, json
from ctypes import wintypes as w
from PIL import Image, ImageGrab
import psutil
root = Path(os.environ["YAPPR_DATA_DIR"])
import hashlib
os.environ["YAPPR_TEST_VAULT"] = "YapprFixture-" + hashlib.sha1(str(root.resolve()).lower().encode()).hexdigest()[:10]
sys.path.insert(0, str(root / "base"))
out = Path("loop/evidence/platform")
out.mkdir(parents=True,exist_ok=True)
c.windll.shcore.SetProcessDpiAwareness(2)
u = c.windll.user32
exe = Path("target/release/examples/platform.exe").resolve()
states = ["idle","listening","handsfree","processing","meeting","countdown"]
def capture(h, label):
    rect = w.RECT()
    assert u.GetWindowRect(h,c.byref(rect))
    box = rect.left,rect.top,rect.right,rect.bottom
    assert 80 < box[2]-box[0] < 1200 and 30 < box[3]-box[1] < 250,box
    img = ImageGrab.grab(bbox=box,all_screens=True)
    img.save(out/(label+".png"))
    print(label,img.size,flush=True)
def python_bar():
    import tkinter as tk
    from yappr.ui import Bar
    app=tk.Tk()
    app.withdraw()
    b=Bar(app,lambda:None,lambda:None,lambda:None)
    b.levels=[(0.04*12)**0.6]*12
    for label in states:
        b.meeting_started=time.monotonic()-10
        b.state=label if label!="countdown" else "idle"
        if label=="countdown": b.next_meeting=lambda:dict(title="Design sync",in_min=5)
        b.render()
        app.update()
        time.sleep(.3)
        app.update()
        capture(u.GetParent(b.win.winfo_id()) or b.win.winfo_id(),"python-"+label)
    app.destroy()
def rust_bar():
    with subprocess.Popen([exe,"bar"],stdout=subprocess.PIPE,text=True) as p:
        for line in p.stdout:
            label=line.strip()
            if label not in states or (len(sys.argv)>2 and label!=sys.argv[2]): continue
            h=u.FindWindowW("YapprBar","YapprBar")
            pid=w.DWORD()
            u.GetWindowThreadProcessId(h,c.byref(pid))
            assert pid.value==p.pid
            capture(h,"rust-"+label)
        assert p.wait()==0
    for label in states:
        imgs=[Image.open(out/(name+"-"+label+".png")) for name in ("python","rust")]
        pair=Image.new("RGB",(sum(i.width for i in imgs)+8,max(i.height for i in imgs)),"white")
        pair.paste(imgs[0]);pair.paste(imgs[1],(imgs[0].width+8,0));pair.save(out/(label+".png"))
def idle():
    with subprocess.Popen([exe,"idle"]) as p:
        proc=psutil.Process(p.pid)
        time.sleep(3)
        proc.cpu_percent()
        psutil.cpu_percent()
        time.sleep(60)
        data=dict(seconds=60,cpu_percent_one_core=proc.cpu_percent(),system_cpu_percent=psutil.cpu_percent(),working_set=proc.memory_info().rss,private=proc.memory_info().private)
        print(data,flush=True)
        (out/"idle.json").write_text(json.dumps(data,indent=2))
        assert p.wait()==0
if sys.argv[1]=="idle": idle()
else:
    if len(sys.argv)==2: python_bar()
    rust_bar()
