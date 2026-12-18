"""Interleave fresh processes. All times in seconds, memory in bytes."""
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time
import psutil

out = Path("loop/evidence/stt")
out.mkdir(parents=True,exist_ok=True)
commands = {"python":[sys.executable,"crates/stt/tests/reference.py"],
            "rust":[str(Path("target/release/examples/compare.exe").resolve())]}
os.environ["HF_HUB_OFFLINE"]="1"
os.environ["PYTHONPATH"]=str(Path("target/base").resolve())
os.environ["YAPPR_DATA_DIR"]=str(Path("target/scratch").resolve())

def compare(a,b):
    ids = [k for k in a if k.isdigit() and k!="300"]
    mismatches = [k for k in ids if a[k][1]!=b[k][1]]
    left,right = a["300"][1],b["300"][1]
    bad = [i for i,(x,y) in enumerate(zip(left,right)) if x[2]!=y[2] or
           max(abs(x[j]-y[j]) for j in (0,1))>0.01]
    print(len(ids),"clips, mismatches",mismatches,"segments",len(left),len(right),"mismatches",bad,flush=True)
    return not (mismatches or bad or len(left)!=len(right))

def run(name,i):
    load=psutil.cpu_percent(interval=0.5)
    start=time.time()
    r=json.loads(subprocess.check_output(commands[name]))
    r.update(cpu_before_pct=load,cpu_during_pct=psutil.cpu_percent(),start=start)
    (out/f"{name}{i}.json").write_text(json.dumps(r,indent=2))
    print(name,i,r["load"],r["005"][0],r["030"][0],r["300"][0],r["after"],flush=True)
    return r

if __name__=="__main__":
    runs = {k:[] for k in commands}
    valid=True
    for i in range(5):
        if i: os.environ["BENCH"]="1"
        else: os.environ.pop("BENCH",None)
        for name in commands:
            runs[name].append(json.loads((out/"python0.json").read_text()) if i==0 and name=="python" and "--resume" in sys.argv else run(name,i))
        valid &= compare(runs["python"][-1],runs["rust"][-1])
    for name,rows in runs.items():
        print(name)
        for key in ["load","005","030","300","before","after"]:
            values=[r[key][0] if key.isdigit() else r[key] for r in rows]
            for series in zip(*values) if isinstance(values[0],list) else [values]:
                print(key,"median",statistics.median(series),"nearest-rank p95",max(series))
    sys.exit(int(not valid))
