"""Reference misaki phonemes (Kokoro KPipeline style) for a list of texts.

Run with a venv that has misaki[en]==0.9.4 + spaCy en_core_web_sm:
    python misaki_ref.py texts.json out.json
Writes [{"us": .., "gb": ..}] in the same order, like `tts_tool misaki-file`.
"""
import json, sys
from misaki import en, espeak

def make(british):
    fb = espeak.EspeakFallback(british=british)
    return en.G2P(trf=False, british=british, fallback=fb, unk='')

def to_ps(g2p, text):
    _, tokens = g2p(text)
    return ''.join((t.phonemes or '') + (' ' if t.whitespace else '') for t in tokens).strip()

texts = json.load(open(sys.argv[1], encoding='utf-8'))
us, gb = make(False), make(True)
out = [{"us": to_ps(us, t), "gb": to_ps(gb, t)} for t in texts]
json.dump(out, open(sys.argv[2], 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
