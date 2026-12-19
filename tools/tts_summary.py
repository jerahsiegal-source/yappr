"""Summarize retained JSON lines. For n=5, nearest-rank p95 is the maximum."""
from pathlib import Path
from statistics import median
import json
import math
import wave

import numpy as np

root = Path("loop/evidence/tts")

def rows(name):
    return [json.loads(line) for line in (root/name).read_text(encoding="utf-8-sig").splitlines()]

def stats(xs):
    xs = sorted(xs)
    return dict(n=len(xs),median=median(xs),p95=xs[math.ceil(.95*len(xs))-1])

for engine in ("python","rust"):
    bench = [row for row in rows("bench.jsonl") if row["engine"]==engine]
    loads = [x for x in bench if "model_load_s" in x]
    # Earlier Windows launcher-only readings are invalid. Sum the interpreter
    # and launcher exactly once when child counters were recorded separately.
    mem = [x for x in loads if x["ws"]>10_000_000 or "python_ws" in x]
    def mib(x, key):
        return (x[key]+(x.get("python_"+key,0) if x["ws"]<10_000_000 else 0))/2**20
    print(json.dumps(dict(engine=engine,load=stats(x["model_load_s"] for x in loads),
                          ws_mib=stats(mib(x,"ws") for x in mem),private_mib=stats(mib(x,"private") for x in mem))))
    for speed in (1.3,2.0):
        for label in ("short","long"):
            rs=[x for x in bench if x.get("label")==label and round(x["speed"],1)==speed]
            print(json.dumps(dict(engine=engine,speed=speed,label=label,
                 audio=stats(x["first_audio_s"] for x in rs),synth=stats(x["first_synth_s"] for x in rs),
                 gaps=sum(x["gaps"] for x in rs),gap_s=sum(x["gap_s"] for x in rs))))
    scores=[x for x in rows("wer.jsonl") if x["file"].endswith(engine+".wav")]
    assert len(scores)==12
    errors=sum(x["errors"] for x in scores)
    words=sum(x["words"] for x in scores)
    print(json.dumps(dict(engine=engine,errors=errors,words=words,wer=errors/words)))

def rms(path):
    with wave.open(path) as f:
        x = np.frombuffer(f.readframes(f.getnframes()),"<i2").astype(float)/32768
    assert np.max(abs(x))<1
    return np.sqrt(np.mean(x*x))

pairs = json.loads((root/"index.json").read_text())
assert len(pairs)==24
print(json.dumps(dict(max_pair_delta_db=max(abs(20*math.log10(rms(a["file"])/rms(b["file"])))
           for a,b in zip(pairs[::2],pairs[1::2])))))
