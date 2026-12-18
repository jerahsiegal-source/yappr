"""Make the benchmark's input clips from the synthetic speech in the repository (no real person's voice).

    python tools/bench/make_inputs.py <out dir> [--long-min 90]

Writes short.wav, dictation30.wav, call\\{mic,sys}.wav (one 76 s call) and long\\{mic,sys}.wav (a call of --long-min
minutes: the same speech again and again, the speakers swapping sides each time), all 16 kHz 16-bit mono."""
import argparse
import shutil
import wave
from pathlib import Path

DATA = Path(__file__).resolve().parents[2] / "crates" / "yappr-asr" / "tests" / "data"


def read(p: Path) -> bytes:
    with wave.open(str(p)) as w:
        assert (w.getframerate(), w.getnchannels(), w.getsampwidth()) == (16000, 1, 2), p
        return w.readframes(w.getnframes())


def writer(p: Path) -> wave.Wave_write:
    p.parent.mkdir(parents=True, exist_ok=True)
    w = wave.open(str(p), "wb")
    w.setframerate(16000); w.setnchannels(1); w.setsampwidth(2)
    return w


ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("--long-min", type=float, default=90)
a = ap.parse_args()
out = Path(a.out)
out.mkdir(parents=True, exist_ok=True)
shutil.copyfile(DATA / "short.wav", out / "short.wav")
shutil.copyfile(DATA / "dictation.wav", out / "dictation30.wav")
x = read(DATA / "meeting.wav")
half = len(x) // 4 * 2
first, second, gap = x[:half], x[half:], bytes(2 * 16000 * 2)  # 2 s of quiet between turns
for name, secs in (("call", 0), ("long", a.long_min * 60)):
    tracks = [writer(out / name / "mic.wav"), writer(out / name / "sys.wav")]
    n = 0
    while True:
        one, other = tracks if n % 2 == 0 else tracks[::-1]
        one.writeframes(first + gap); other.writeframes(bytes(len(first)) + gap)
        one.writeframes(bytes(len(second)) + gap); other.writeframes(second + gap)
        n += 1
        if one.tell() / 16000 >= secs:
            break
    print(name, f"{one.tell() / 16000 / 60:.1f} min, {n} rounds")
    for t in tracks:
        t.close()
