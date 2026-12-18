"""Rust vs Python audio similarity for the clips written by `tts_tool compare-audio <dir>`
(py: NNNN.f32 from py_ref_audio.py, rs: rs_NNNN.f32). Reports waveform correlation (phase-sensitive),
log-mel spectrogram correlation (what the ear compares), duration difference and max |diff|.

    python crates/yappr-tts/tools/audio_similarity.py <dir>
"""
import json
import sys
from pathlib import Path

import numpy as np

SR = 24000


def mel_fb(n_fft=1024, n_mels=80):
    def hz2mel(f):
        return 2595 * np.log10(1 + f / 700)

    def mel2hz(m):
        return 700 * (10 ** (m / 2595) - 1)

    pts = mel2hz(np.linspace(hz2mel(0), hz2mel(SR / 2), n_mels + 2))
    bins = np.floor((n_fft + 1) * pts / SR).astype(int)
    fb = np.zeros((n_mels, n_fft // 2 + 1))
    for i in range(1, n_mels + 1):
        a, b, c = bins[i - 1], bins[i], bins[i + 1]
        for k in range(a, b):
            fb[i - 1, k] = (k - a) / max(b - a, 1)
        for k in range(b, c):
            fb[i - 1, k] = (c - k) / max(c - b, 1)
    return fb


FB = mel_fb()


def logmel(x, n_fft=1024, hop=256):
    if len(x) < n_fft:
        x = np.pad(x, (0, n_fft - len(x)))
    frames = np.lib.stride_tricks.sliding_window_view(x, n_fft)[::hop] * np.hanning(n_fft)
    spec = np.abs(np.fft.rfft(frames, axis=1)) ** 2
    return np.log10(FB @ spec.T + 1e-8)


def main():
    d = Path(sys.argv[1])
    rows = json.loads((d / "index.json").read_text(encoding="utf-8"))
    wc, mc, dd, md = [], [], [], []
    for r in rows:
        py = np.fromfile(d / r["file"], np.float32)
        rs = np.fromfile(d / ("rs_" + r["file"]), np.float32)
        m = min(len(py), len(rs))
        wc.append(np.corrcoef(py[:m], rs[:m])[0, 1])
        md.append(float(np.abs(py[:m] - rs[:m]).max()))
        a, b = logmel(py[:m]), logmel(rs[:m])
        mc.append(np.corrcoef(a.ravel(), b.ravel())[0, 1])
        dd.append(abs(len(py) - len(rs)) / SR * 1000)
    q = lambda v, p: float(np.percentile(v, p))
    print(json.dumps({
        "clips": len(rows),
        "same_length": int(sum(x == 0 for x in dd)),
        "duration_diff_ms_max": round(max(dd), 1),
        "waveform_corr": {"median": round(q(wc, 50), 4), "p10": round(q(wc, 10), 4), "min": round(min(wc), 4)},
        "logmel_corr": {"median": round(q(mc, 50), 4), "p10": round(q(mc, 10), 4), "min": round(min(mc), 4)},
        "max_abs_diff": {"median": round(q(md, 50), 4), "max": round(max(md), 4)},
    }, indent=1))


if __name__ == "__main__":
    main()
