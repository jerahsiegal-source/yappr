import json, os
from pathlib import Path
from time import perf_counter
import numpy as np
import psutil
from yappr.stt import Transcriber

def memory():
    m = psutil.Process().memory_info()
    return [m.rss, m.private, m.peak_wset, m.peak_pagefile]

t = Transcriber("nemo-parakeet-tdt-0.6b-v2", idle_unload_min=0)
result = {"before":memory()}
start = perf_counter()
t.ensure_loaded()
result["load"] = perf_counter() - start
for path in sorted(Path("target/corpus").glob("*.f32")):
    if os.getenv("BENCH") and path.stem not in ("005","030","300"): continue
    x = np.fromfile(path, np.float32)
    start = perf_counter()
    text = t.transcribe_segments(x) if path.stem == "300" else t.transcribe(x)
    result[path.stem] = [perf_counter()-start, text]
del x
t.unload()
result["after"] = memory()
print(json.dumps(result))
