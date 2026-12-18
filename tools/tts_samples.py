"""From repository root with PYTHONPATH pointing to extracted f8eef60 and baseline environment."""
import json, os, subprocess, sys, wave
from pathlib import Path
import numpy as np
from yappr import tts, speech_text

folder = Path(os.environ.get("TTS_FOLDER", "target/tts-samples"))
folder.mkdir(parents=True, exist_ok=True)
evidence = Path(os.environ.get("TTS_EVIDENCE", "loop/evidence/tts"))
evidence.mkdir(parents=True, exist_ok=True)
scripts = {
    "prose": "When the rain finally stopped, we walked down to the river. In the distance, a little boy was flying a red kite, and his sister was trying to catch its shadow.",
    "questions": "Are you still there? Did you find what you were looking for, or should we try another way? What if we started again tomorrow?",
    "names": "Dr. Maya Patel met George Washington and Maria Garcia in New York. James and Elizabeth took the train from London to Oxford.",
    "numbers": "The total was $42.50 on 11/23/2026. Your train leaves at 9:05 AM on the 21st. The next stop is 12 km away.",
    "technical": r"""## What changed
I updated "C:\Projects\demo\settings.json" and checked https://www.python.org/downloads/.
- **Next step**: run the API test.
- See [the guide](https://example.org/guide) for details.""",
    "sustained": "\n\n".join(f"""On {day} morning, the first boat left the harbor just as the sun came up. I was standing on the wooden bridge with a cup of coffee in my hand. The air smelled of salt and fresh bread. Across the water, a line of birds rose from the reeds and turned toward the hills. For a few minutes, I forgot about the train I had to catch. {detail} By the time I reached the station, the town was wide awake.""" for day, detail in zip(
        "Monday Tuesday Wednesday Thursday Friday Saturday Sunday".split(),
        ["A dog ran past me with a stick.", "Someone waved from the deck.", "The baker opened his blue door.", "Two children raced down the path.", "I heard music from an open window.", "The market was already crowded.", "I decided to walk home instead."])),
}
def run(action):
    jobs, index = [], []
    v = tts.Voice(folder)
    for speed in map(float, os.environ.get("TTS_SPEEDS", "1 1.3").split()):
        for key, text in scripts.items():
            pair = [folder/f"{key}-{speed}-{engine}.raw" for engine in ("python","rust")]
            if action == "python":
                pieces = []
                for c in speech_text.chunks(speech_text.clean_for_speech(text)):
                    pieces.extend((v.synth(c.text,"af_heart",speed),np.zeros(int(tts.SR*c.pause/speed),np.float32)))
                np.concatenate(pieces).tofile(pair[0])
            elif action == "rust":
                jobs.append(dict(text=text,speed=speed,file=str(pair[1])))
            elif action == "match":
                audio = [np.fromfile(p,np.float32) for p in pair]
                rms = [np.sqrt(np.mean(x*x)) for x in audio]
                target = min(.07, *(.96*r/np.max(abs(x)) for r,x in zip(rms,audio)))
                for p,x,r in zip(pair,audio,rms):
                    with wave.open(str(p.with_suffix(".wav")), "wb") as w:
                        w.setparams((1,2,24000,0,"NONE",""))
                        w.writeframes((x*(target/r)*32767).astype("<i2").tobytes())
                    index.append(dict(text=text,file=str(p.with_suffix(".wav")),seconds=len(x)/24000,rms=float(target)))
    if jobs:
        subprocess.run([str(Path("target/release/examples/read_bench.exe").resolve()),"render"],input=json.dumps(jobs).encode(),check=True)
    if index:
        (evidence/"index.json").write_text(json.dumps(index,indent=2))

if __name__ == "__main__":
    assert os.environ["YAPPR_DATA_DIR"]
    for action in sys.argv[1:]:
        run(action)
