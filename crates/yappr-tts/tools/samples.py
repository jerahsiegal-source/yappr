"""Read-aloud listening samples: Python baseline vs Rust candidate, loudness-matched, with ASR WER.

    python samples.py baseline <texts_dir> <out_dir>     # Python pipeline (needs PYTHONPATH with the
                                                       # Python `yappr` package): raw_baseline_*.wav
    (candidate: tts_tool render <text> --speed S --out <out_dir>/raw_candidate_<name>_<S>.wav)
    python samples.py finish <texts_dir> <out_dir>       # loudness-match, WER (Parakeet), index.md

Baseline = what the Python app plays (kokoro-onnx + espeak G2P, Python chunking and pauses).
Loudness: every file is scaled to the same RMS over its voiced samples (-20 dBFS), 16-bit PCM.
WER: Parakeet TDT 0.6B v2 int8 through onnx_asr, as yappr/stt.py, against the cleaned text.
"""
from __future__ import annotations

import json
import re
import sys
import wave
from pathlib import Path

import numpy as np

SR = 24000
SPEEDS = (1.0, 1.3)
TARGET_DBFS = -20.0


def texts(d: Path) -> dict[str, str]:
    return {p.stem: p.read_text(encoding="utf-8") for p in sorted(d.iterdir()) if p.suffix in (".txt", ".md")}


def write_wav(path: Path, audio: np.ndarray) -> None:
    pcm = (np.clip(audio, -1, 1) * 32767).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def read_wav(path: Path) -> np.ndarray:
    with wave.open(str(path), "rb") as w:
        n, width, sr = w.getnframes(), w.getsampwidth(), w.getframerate()
        raw = w.readframes(n)
    assert sr == SR, (path, sr)
    if width == 4:  # hound float32 wav: wave can't parse WAVE_FORMAT_IEEE_FLOAT headers, see read_any
        return np.frombuffer(raw, "<f4").astype(np.float32)
    return np.frombuffer(raw, "<i2").astype(np.float32) / 32768


def read_any(path: Path) -> np.ndarray:
    try:
        return read_wav(path)
    except wave.Error:  # float WAV (format 3): parse the data chunk by hand
        b = path.read_bytes()
        i = b.index(b"data")
        n = int.from_bytes(b[i + 4:i + 8], "little")
        return np.frombuffer(b[i + 8:i + 8 + n], "<f4").astype(np.float32)


def baseline(tdir: Path, out: Path) -> None:
    from yappr import tts
    from yappr.speech_text import chunks, clean_for_speech

    v = tts.Voice(Path.home() / ".cache" / "yappr-samples")
    v.ensure_loaded()
    out.mkdir(parents=True, exist_ok=True)
    for name, text in texts(tdir).items():
        cleaned = clean_for_speech(text)
        for sp in SPEEDS:
            parts = []
            for ch in chunks(cleaned):
                parts.append(v.synth(ch.text, "af_heart", sp))
                parts.append(np.zeros(int(SR * ch.pause / max(sp, 0.5)), np.float32))
            a = np.concatenate(parts)
            write_wav(out / f"raw_baseline_{name}_{sp}.wav", a)
            print(name, sp, f"{len(a) / SR:.1f}s")


def voiced_rms(a: np.ndarray) -> float:
    frames = a[: len(a) // 480 * 480].reshape(-1, 480)
    e = np.sqrt((frames ** 2).mean(axis=1))
    voiced = frames[e > 10 ** (-45 / 20)]
    return float(np.sqrt((voiced ** 2).mean())) if len(voiced) else 1e-9


def to16k(a: np.ndarray) -> np.ndarray:
    """24 kHz -> 16 kHz: windowed-sinc low-pass at 7.2 kHz, then linear interpolation."""
    n = np.arange(-64, 65)
    h = np.sinc(2 * 7200 / SR * n) * np.hamming(len(n))
    lp = np.convolve(a, h / h.sum(), mode="same")
    t = np.arange(0, len(a) - 1, SR / 16000)
    return np.interp(t, np.arange(len(a)), lp).astype(np.float32)


def wer(ref: str, hyp: str) -> tuple[int, int]:
    norm = lambda s: re.sub(r"[^a-z0-9' ]+", " ", s.lower().replace("-", " ")).split()
    r, h = norm(ref), norm(hyp)
    d = list(range(len(h) + 1))
    for i in range(1, len(r) + 1):
        prev, d[0] = d[0], i
        for j in range(1, len(h) + 1):
            prev, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, prev + (r[i - 1] != h[j - 1]))
    return d[len(h)], len(r)


def finish(tdir: Path, out: Path) -> None:
    from yappr.speech_text import clean_for_speech
    from yappr.stt import Transcriber

    stt = Transcriber("nemo-parakeet-tdt-0.6b-v2")
    target = 10 ** (TARGET_DBFS / 20)
    rows = []
    for name, text in texts(tdir).items():
        ref = clean_for_speech(text)
        for sp in SPEEDS:
            for kind in ("baseline", "candidate"):
                raw = out / f"raw_{kind}_{name}_{sp}.wav"
                a = read_any(raw)
                a = a * (target / voiced_rms(a))
                dst = out / f"{kind}_{name}_{sp}.wav"
                write_wav(dst, a)
                raw.unlink()
                a16 = to16k(a)
                if len(a16) > 16000 * 20:
                    hyp = " ".join(t for _, _, t in stt.transcribe_segments(a16))
                else:
                    hyp = stt.transcribe(a16)
                e, n = wer(ref, hyp)
                rows.append({"name": name, "speed": sp, "kind": kind, "file": dst.name, "dur_s": round(len(a) / SR, 2),
                             "errors": e, "words": n, "wer": round(e / n, 4), "asr": hyp})
                print(name, sp, kind, f"{len(a) / SR:.1f}s", f"WER {e}/{n}")
    (out / "wer.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False), encoding="utf-8")
    lines = ["# Read-aloud samples: baseline (Python app) vs candidate (Rust yappr-tts default)", "",
             "- Voice af_heart. Baseline: Python app pipeline (kokoro-onnx 0.6.1, espeak-ng en-us G2P, Python chunking).",
             "- Candidate: Rust `yappr-tts` as shipped: misaki G2P (lexicons + rules, espeak fallback), natural opener, same model (onnx/model_quantized.onnx).",
             "- Rendered offline: chunks synthesized back to back with the reader's pauses (pause / speed).",
             f"- Loudness-matched: every file scaled to the same voiced RMS ({TARGET_DBFS:.0f} dBFS), 16-bit PCM, 24 kHz mono.",
             "- WER: Parakeet TDT 0.6B v2 (int8, onnx_asr, as yappr/stt.py) vs the cleaned text, lowercase, punctuation dropped.", "",
             "| text | speed | baseline | dur s | WER | candidate | dur s | WER |", "|---|---|---|---|---|---|---|---|"]
    by = {(r["name"], r["speed"], r["kind"]): r for r in rows}
    tot = {"baseline": [0, 0], "candidate": [0, 0]}
    for name in texts(tdir):
        for sp in SPEEDS:
            b, c = by[(name, sp, "baseline")], by[(name, sp, "candidate")]
            for r in (b, c):
                tot[r["kind"]][0] += r["errors"]
                tot[r["kind"]][1] += r["words"]
            lines.append(f"| {name} | {sp} | {b['file']} | {b['dur_s']} | {b['wer']:.1%} | {c['file']} | {c['dur_s']} | {c['wer']:.1%} |")
    lines += ["", f"Total WER: baseline {tot['baseline'][0]}/{tot['baseline'][1]} = {tot['baseline'][0] / tot['baseline'][1]:.2%}, "
              f"candidate {tot['candidate'][0]}/{tot['candidate'][1]} = {tot['candidate'][0] / tot['candidate'][1]:.2%}", "",
              "ASR transcripts per file: wer.json.", "", "## Texts (as written; both pipelines clean them the same way first)", ""]
    for name, text in texts(tdir).items():
        lines += [f"### {name}", "", "```", text.strip(), "```", ""]
    (out / "index.md").write_text("\n".join(lines), encoding="utf-8")


if __name__ == "__main__":
    cmd, tdir, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    {"baseline": baseline, "finish": finish}[cmd](tdir, out)
