"""Build the yappr-asr test fixtures from Windows SAPI sentence WAVs (see tools/sapi.ps1).

usage: python make_fixtures.py <parts_dir> <out_dir>
All output is 16 kHz mono PCM16 with a little deterministic background noise (~-60 dBFS).
"""
import sys
import wave
from pathlib import Path

import numpy as np

SR = 16000


def read(p):
    with wave.open(str(p), "rb") as f:
        assert f.getframerate() == SR and f.getnchannels() == 1 and f.getsampwidth() == 2
        return np.frombuffer(f.readframes(f.getnframes()), "<i2").astype(np.float32) / 32768.0


def write(p, x):
    q = np.clip(np.round(x * 32768.0), -32768, 32767).astype("<i2")
    with wave.open(str(p), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(SR)
        f.writeframes(q.tobytes())


def sil(s):
    return np.zeros(int(s * SR), np.float32)


def main():
    parts, out = Path(sys.argv[1]), Path(sys.argv[2])
    p = [read(parts / f"part{i:02d}.wav") for i in range(12)]
    rng = np.random.default_rng(1234)

    def noisy(x):
        return x + rng.normal(0, 0.001, len(x)).astype(np.float32)

    write(out / "short.wav", noisy(np.concatenate([sil(0.6), p[0], sil(0.8)])))
    write(out / "dictation.wav", noisy(np.concatenate([sil(0.4), p[1], sil(1.0)])))
    pauses = [0.5, 1.2, 0.7, 2.5, 0.9, 1.6, 0.6, 3.0, 1.1, 0.8]
    seq = [sil(1.0)]
    for x, gap in zip(p[2:], pauses):
        seq += [x, sil(gap)]
    write(out / "meeting.wav", noisy(np.concatenate(seq)))


if __name__ == "__main__":
    main()
