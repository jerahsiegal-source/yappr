"""Offline Parakeet word errors on exactly the listening WAVs."""
import json
import os
import re
import wave
from pathlib import Path

import numpy as np
import onnx_asr
import onnxruntime as rt
from yappr.speech_text import clean_for_speech

assert os.environ["YAPPR_DATA_DIR"]
options = rt.SessionOptions()
options.intra_op_num_threads = 4
model = onnx_asr.load_model("nemo-parakeet-tdt-0.6b-v2", quantization="int8", sess_options=options)

def words(s):
    # Canonicalize equivalent written/spoken forms symmetrically.
    s = s.lower().replace("dr.", "doctor").replace("$42.50", "42 dollars and 50 cents")
    s = s.replace("11/23/2026", "november 23rd 2026").replace("9:05", "9 oh 5")
    s = s.replace("a.m.", "am").replace(" km", " kilometers").replace("a p i", "api")
    s = s.replace(" dot ", " ").replace("forty-two", "42").replace("fifty", "50")
    s = s.replace("twenty-first", "21st").replace("twenty-third", "23rd").replace("twelve", "12")
    return re.findall("[a-z0-9]+",s)

def distance(a,b):
    row = list(range(len(b)+1))
    for i,x in enumerate(a,1):
        nxt = [i]
        for j,y in enumerate(b,1):
            nxt.append(min(row[j]+1,nxt[-1]+1,row[j-1]+(x!=y)))
        row = nxt
    return row[-1]

def recognize(path):
    with wave.open(path) as f:
        x = np.frombuffer(f.readframes(f.getnframes()),"<i2").astype(np.float32)/32768
    parts = []
    while len(x)>24*24000:
        # Split near the center of a quiet region, once per 16-23 seconds.
        energy = (x[16*24000:23*24000].reshape(-1,240)**2).mean(axis=1)
        cut = 16*24000 + (np.argmin(np.convolve(energy,np.ones(18),"valid"))+9)*240
        parts.append(x[:cut])
        x = x[cut:]
    return " ".join(model.recognize(p,sample_rate=24000) for p in [*parts,x])

for row in json.loads(Path(os.environ.get("TTS_EVIDENCE", "loop/evidence/tts"), "index.json").read_text()):
    ref = clean_for_speech(row["text"])
    hyp = recognize(row["file"])
    errors = distance(words(ref),words(hyp))
    print(json.dumps(dict(file=row["file"],reference=ref,transcript=hyp,errors=errors,words=len(words(ref)))),flush=True)
