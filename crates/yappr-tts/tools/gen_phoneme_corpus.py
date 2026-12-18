"""Reference phonemes from the Python app's G2P (kokoro-onnx 0.6.1 Tokenizer.phonemize, en-us) for
tests/fixtures/phonemes_corpus.json. Inputs are what the app actually feeds the voice: chunks of
cleaned text (from the speech_text corpus) plus hand-written prose, questions, names and numbers.

    PYTHONPATH=<worktree> python crates/yappr-tts/tools/gen_phoneme_corpus.py
"""
import json
from pathlib import Path

from kokoro_onnx.tokenizer import Tokenizer

from yappr.speech_text import chunks, clean_for_speech

PROSE = [
    "The quick brown fox jumps over the lazy dog.",
    "Can you send me the report by Friday afternoon?",
    "I'm not sure we'll make it, but let's try anyway.",
    "She said, \"Don't worry about it,\" and walked away.",
    "Dr. Smith arrived at 10:30 a.m. on Tuesday, March 3rd, 2026.",
    "The invoice totals $1,299.99, including 8.5% tax.",
    "Call me at 555-0123 or email jane.doe@example.com.",
    "Siobhan, Nguyen, Joaquin and Xiaoling met in Reykjavik.",
    "Wait... are you serious?! That's incredible.",
    "We read the book; then we read it again (twice, actually).",
    "The CPU runs at 3.2 GHz with 16 GB of RAM.",
    "Version 2.0.1 fixes 47 bugs and adds 12 features.",
    "He lives at 221B Baker Street, London.",
    "The meeting is on 12/17/2026 at 3 PM.",
    "It's a well-known, state-of-the-art, end-to-end system.",
    "Yes. No. Maybe. I don't know!",
    "Read the record, then record the read.",
    "The lead singer was hit by a lead pipe.",
    "I live in Tucson, but I'd like to live in Worcester.",
    "Approximately 1 in 3 people prefer tea over coffee.",
    "The temperature dropped to -5 degrees overnight.",
    "Who, what, when, where, why, and how?",
    "Please don't touch that — it's hot.",
    "Our Q3 revenue grew 23% year-over-year to $4.2M.",
    "NASA and the FBI both use AI and ML tools.",
    "Mr. and Mrs. O'Brien visited St. Petersburg in 1999.",
    "The 1st, 2nd, 3rd and 4th place winners got prizes.",
    "Is it pronounced tomato or tomato?",
    "Let me think about that for a second, okay?",
    "Here's the plan: first, we test; second, we ship.",
    "What time is it? It's half past seven.",
    "Thank you so much for your help yesterday!",
    "The results were inconclusive, so we ran the experiment again.",
    "I can't believe it's already December.",
    "Honestly, I think the second option is better.",
    "Turn left at the light, then right onto Main Street.",
    "The password must be at least 8 characters long.",
    "Kokoro is an open-weight text-to-speech model.",
    "Yappr reads highlighted text aloud using a local voice.",
    "Press Ctrl+Alt+X to start reading.",
]


def main() -> None:
    tok = Tokenizer()
    corpus = json.loads((Path(__file__).resolve().parents[1] / "tests" / "fixtures" / "speech_text_corpus.json")
                        .read_text(encoding="utf-8"))
    texts: list[str] = []
    seen = set()

    def add(t: str) -> None:
        if t and t not in seen:
            seen.add(t)
            texts.append(t)

    for p in PROSE:
        for c in chunks(clean_for_speech(p)):
            add(c.text)
        add(p)
    for case in corpus:
        for c in case["chunks"]:
            add(c[0])
        if len(texts) >= 900:
            break
    out = [{"text": t, "phonemes": tok.phonemize(t, "en-us"), "phonemes_gb": tok.phonemize(t, "en-gb")} for t in texts]
    p = Path(__file__).resolve().parents[1] / "tests" / "fixtures" / "phonemes_corpus.json"
    p.write_text(json.dumps(out, ensure_ascii=False, indent=0), encoding="utf-8")
    print(len(out), "->", p)


if __name__ == "__main__":
    main()
