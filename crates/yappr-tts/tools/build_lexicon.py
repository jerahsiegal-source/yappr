"""Convert misaki's lexicons (us/gb gold + silver JSON, Apache-2.0, hexgrad/misaki) into the compact
sorted, memory-mappable form `misaki::Lexicon` reads (data/lexicon/{us,gb}_{gold,silver}.lex).

`Lexicon.grow_dictionary` (capitalised / lower-case variants) is applied here, so the Rust side does
plain exact lookups.

File format (little endian):
    b"YLEX1\\0\\0\\0"  u32 count  u32 offsets[count + 1]  data
    entry = key utf-8, 0x00, value
    value = phonemes utf-8                                (plain entry)
          | 0x01 (tag 0x02 phonemes-or-0x04 0x03)*        (entry by part-of-speech tag; 0x04 = None)
          | 0x05                                          (key present, value None)
Entries are sorted by key bytes, so lookups are a binary search over the mapped file.

    python crates/yappr-tts/tools/build_lexicon.py <misaki/data dir>
(the misaki wheel from PyPI, or https://github.com/hexgrad/misaki/tree/main/misaki/data)
"""
import json
import struct
import sys
from pathlib import Path


def grow_dictionary(d):
    e = {}
    for k, v in d.items():
        if len(k) < 2:
            continue
        if k == k.lower():
            if k != k.capitalize():
                e[k.capitalize()] = v
        elif k == k.lower().capitalize():
            e[k.lower()] = v
    return {**e, **d}


def encode(v):
    if v is None:
        return b"\x05"  # key present with value None (e.g. "n't"): is_known() but no phonemes
    if isinstance(v, str):
        return v.encode("utf-8")
    out = b"\x01"
    for tag, ps in v.items():
        out += tag.encode("utf-8") + b"\x02" + (b"\x04" if ps is None else ps.encode("utf-8")) + b"\x03"
    return out


def build(src: Path, name: str, out: Path) -> None:
    d = grow_dictionary(json.loads((src / f"{name}.json").read_text(encoding="utf-8")))
    items = sorted(((k.encode("utf-8"), encode(v)) for k, v in d.items()), key=lambda kv: kv[0])
    offsets, blob = [], bytearray()
    for k, v in items:
        offsets.append(len(blob))
        blob += k + b"\x00" + v
    offsets.append(len(blob))
    with open(out / f"{name}.lex", "wb") as f:
        f.write(b"YLEX1\x00\x00\x00")
        f.write(struct.pack("<I", len(items)))
        f.write(struct.pack(f"<{len(offsets)}I", *offsets))
        f.write(blob)
    print(name, len(items), "entries", (out / f"{name}.lex").stat().st_size, "bytes")


def main() -> None:
    src = Path(sys.argv[1])
    out = Path(__file__).resolve().parents[1] / "data" / "lexicon"
    out.mkdir(parents=True, exist_ok=True)
    for name in ("us_gold", "us_silver", "gb_gold", "gb_silver"):
        build(src, name, out)


if __name__ == "__main__":
    main()
