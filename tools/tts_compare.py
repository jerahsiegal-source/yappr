"""Interleave fresh processes. Set LONG_SECONDS=1200 for full reads."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import psutil
from read_bench import SHORT, long_reply, run_read, tts, RealTimeSink

def python():
    v = tts.Voice(Path(os.environ["YAPPR_DATA_DIR"]))
    t = time.monotonic()
    v.ensure_loaded()
    elapsed = time.monotonic()-t
    m = psutil.Process().memory_info()
    print(json.dumps(dict(model_load_s=elapsed,python_ws=m.rss,python_private=m.private)),flush=True)
    for job in json.load(sys.stdin):
        r = tts.Reader(v,lambda:"af_heart",lambda:job["speed"],output=RealTimeSink)
        run_read(r,job["text"],job["label"],job["limit"],[])

def measure(engine, model, i, jobs):
    cmd = [sys.executable,__file__,"child"] if engine=="python" else [str(Path("target/release/examples/read_bench.exe").resolve()),"bench"]
    ctx = dict(engine=engine,model=model,iteration=i,cpu_before=psutil.cpu_percent(.5),available=psutil.virtual_memory().available)
    with subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,env=dict(os.environ,KOKORO_MODEL=f"onnx/{model}.onnx")) as p:
        load = json.loads(p.stdout.readline())
        tree = psutil.Process(p.pid)
        memory = [proc.memory_info() for proc in [tree,*tree.children(recursive=True)]]
        print(json.dumps(dict(**ctx,**load,ws=sum(x.rss for x in memory),private=sum(x.private for x in memory))),flush=True)
        data,_ = p.communicate(json.dumps(jobs).encode())
        assert p.returncode==0
        for line in data.splitlines():
            print(json.dumps(dict(**ctx,**json.loads(line))),flush=True)

if __name__=="__main__":
    if "child" in sys.argv:
        python()
    else:
        jobs=[dict(speed=s,label=k,text=t,limit=limit) for s in (1.3,2.) for k,t,limit in
              [("short",SHORT,60),("long",long_reply(),float(os.getenv("LONG_SECONDS","12")))]]
        if "precision" in sys.argv:
            for model in ("model_quantized","model_fp16","model"):
                measure("rust",model,0,jobs[:1])
        else:
            for i in range(5):
                for engine in (["python","rust"] if i%2==0 else ["rust","python"]):
                    measure(engine,"model_quantized",i,jobs)
