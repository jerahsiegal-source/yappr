"""Run from workspace root after extracting f8eef60 under target/base."""
import subprocess
import sys
from pathlib import Path
import soundfile as sf

root = Path("target/meeting")
if not (root / "mic.wav").exists():
    subprocess.run([sys.executable, "target/base/tools/make_meeting.py", "8", str(root)], check=True)
a, sr = sf.read(root / "mic.wav", dtype="float32")
b, _ = sf.read(root / "sys.wav", dtype="float32")
assert sr == 16000 and a.any() and b.any()
mix = a + b
out = Path("target/corpus")
out.mkdir(exist_ok=True)
for i, seconds in enumerate([1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,22,25,30,45,60,300]):
    start = 0 if seconds == 300 else i * 13 * sr
    clip = mix[start:start + seconds * sr]
    assert len(clip) == seconds * sr and clip.any()
    clip.tofile(out / f"{seconds:03}.f32")
