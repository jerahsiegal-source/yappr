"""Record the Python app's transcripts for the yappr-asr fixtures (the parity oracle).

usage (from the repo root, baseline venv):  set PYTHONPATH=. & set HF_HUB_OFFLINE=1
    python crates/yappr-asr/tools/python_reference.py crates/yappr-asr/tests/data
Uses yappr.stt.Transcriber exactly as the app does (int8, 4 threads, same session options).
"""
import json
import sys
import wave
from pathlib import Path

import numpy as np

from yappr.audio import trim_silence
from yappr.stt import Transcriber

SR = 16000


def read(p):
    with wave.open(str(p), "rb") as f:
        return np.frombuffer(f.readframes(f.getnframes()), "<i2").astype(np.float32) / 32768.0


def long5(fx):
    """~5-minute meeting chunk: (meeting, dictation, short) x3 + dictation, 1 s of zeros between."""
    order = ["meeting", "dictation", "short"] * 3 + ["dictation"]
    gap = np.zeros(SR, np.float32)
    out = []
    for i, k in enumerate(order):
        if i:
            out.append(gap)
        out.append(fx[k])
    return np.concatenate(out)


def main():
    data = Path(sys.argv[1])
    fx = {k: read(data / f"{k}.wav") for k in ("short", "dictation", "meeting")}
    fx["long5"] = long5(fx)
    t = Transcriber("nemo-parakeet-tdt-0.6b-v2", "int8", 4, 10)
    model = t.ensure_loaded()
    exp = {}
    for k, x in fx.items():
        tr = trim_silence(x)
        off = (tr.__array_interface__["data"][0] - x.__array_interface__["data"][0]) // 4 if len(tr) else 0
        e = {"samples": len(x), "trim": [int(off), int(off + len(tr))]}
        if k != "long5":
            e["transcribe"] = t.transcribe(x)
            e["raw"] = model.recognize(x, sample_rate=SR)
        if k in ("meeting", "long5"):
            e["segments"] = [list(s) for s in t.transcribe_segments(x)]
        exp[k] = e
        print(k, json.dumps(e, ensure_ascii=False)[:300])
    (data / "expected.json").write_text(json.dumps(exp, indent=1, ensure_ascii=False), encoding="utf-8")

    # features of the raw short clip from onnx-asr's NumPy NeMo preprocessor: [128, T] f32 LE
    pre = model.asr._preprocessor
    feats, lens = pre(fx["short"][None, :], np.array([len(fx["short"])], np.int64))
    f = np.ascontiguousarray(feats[0], dtype="<f4")
    print("features", f.shape, int(lens[0]), type(pre).__name__)
    f.tofile(data / "short_features.f32")


if __name__ == "__main__":
    main()
