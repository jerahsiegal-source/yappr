"""Reference audio from the Python app's Voice (kokoro-onnx, model_quantized, 6 threads) for the
Rust/Python audio comparison: `tts_tool compare-audio <out_dir>`.

    PYTHONPATH=<worktree> python crates/yappr-tts/tools/py_ref_audio.py <out_dir> [n]
"""
import json
import sys
from pathlib import Path

import numpy as np

from yappr import tts


def main() -> None:
    out = Path(sys.argv[1])
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 60
    out.mkdir(parents=True, exist_ok=True)
    corpus = json.loads((Path(__file__).resolve().parents[1] / "tests" / "fixtures" / "phonemes_corpus.json")
                        .read_text(encoding="utf-8"))
    texts = [c["text"] for c in corpus if any(ch.isalpha() for ch in c["text"])][:n]
    import os
    if os.environ.get("YAPPR_KOKORO_MODEL"):
        tts.MODEL_FILE = os.environ["YAPPR_KOKORO_MODEL"]  # fp32 control run
    v = tts.Voice(out / "cache")
    v.ensure_loaded()
    rows = []
    voices = ["af_heart", "bm_george", "am_michael", "bf_emma"]
    for i, t in enumerate(texts):
        voice = voices[i % len(voices)]
        speed = [1.0, 1.3, 2.0, 0.8][(i // len(voices)) % 4]
        a = v.synth(t, voice, speed)
        f = f"{i:04d}.f32"
        a.astype(np.float32).tofile(out / f)
        rows.append({"text": t, "voice": voice, "speed": speed, "file": f, "samples": int(len(a))})
    (out / "index.json").write_text(json.dumps(rows, ensure_ascii=False, indent=1), encoding="utf-8")
    print(len(rows), "clips ->", out)


if __name__ == "__main__":
    main()
