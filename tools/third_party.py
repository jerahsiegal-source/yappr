"""Write THIRD-PARTY-NOTICES.md: every crate compiled into yappr.exe, with its licence, plus the models and
programs Yappr downloads at install time (not shipped inside it).

    python tools/third_party.py            # rewrites THIRD-PARTY-NOTICES.md
    python tools/third_party.py --check    # exit 1 if the file is out of date or a licence isn't allowed

Uses `cargo metadata` for the dependency graph of the yappr binary on Windows (normal dependencies only).
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "THIRD-PARTY-NOTICES.md"
# Permissive licences only, for what is compiled in. (GPL code such as espeak-ng is downloaded separately.)
ALLOWED = {"MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0", "Unicode-DFS-2016",
           "BSL-1.0", "0BSD", "CC0-1.0", "MPL-2.0", "Unlicense", "CDLA-Permissive-2.0", "OFL-1.1", "MIT-0"}

DOWNLOADED = """\
## Shipped next to yappr.exe or downloaded at install time (not compiled into yappr.exe)

| What | Used for | Licence | Source |
|---|---|---|---|
| Parakeet TDT 0.6B v2 (int8 ONNX export) | speech-to-text | CC-BY-4.0 (NVIDIA) | huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx |
| Silero VAD (ONNX) | finding speech in meetings | MIT | huggingface.co/istupakov/silero-vad-onnx |
| Kokoro 82M v1.0 (ONNX) and its voices | read-aloud | Apache-2.0 | huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX |
| misaki pronunciation lexicons (gold and silver, US and UK), converted to `lexicons/*.lex` | read-aloud pronunciation | Apache-2.0 | github.com/hexgrad/misaki |
| espeak-ng (from the espeakng_loader 0.2.4 wheel on PyPI) | pronunciation of words not in the dictionary | GPL-3.0-or-later | github.com/espeak-ng/espeak-ng |

espeak-ng is a separate program that Yappr loads at run time; it is downloaded from its own package, not
bundled in Yappr's release, the same way the Python version of Yappr installed it.
"""


def allowed(expr: str) -> bool:
    """An SPDX expression is fine if, for some choice, every part is allowed."""
    expr = (expr or "").replace("/", " OR ").replace("(", " ").replace(")", " ")
    for alt in expr.split(" OR "):
        parts = [p.strip() for p in alt.split(" AND ") if p.strip()]
        if parts and all(p.replace(" WITH LLVM-exception", "") in ALLOWED for p in parts):
            return True
    return False


def crates() -> list[dict]:
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=ROOT, capture_output=True, text=True, check=True).stdout)
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next(p["id"] for p in meta["packages"] if p["name"] == "yappr")
    seen, todo = set(), [root]
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if any(k["kind"] in (None, "normal") for k in d["dep_kinds"]):
                todo.append(d["pkg"])
    ours = {"yappr", "yappr-core", "yappr-asr", "yappr-tts", "yappr-win"}
    out = [pkgs[i] for i in seen if pkgs[i]["name"] not in ours]
    return sorted(out, key=lambda p: (p["name"], p["version"]))


def render(pkgs: list[dict]) -> str:
    lines = ["# Third-party notices", "",
             "Yappr is MIT-licensed (see LICENSE). yappr.exe includes the following open-source crates, each under its own",
             "licence. ONNX Runtime (onnxruntime.dll, MIT, Microsoft) and the Microsoft Visual C++ runtime (msvcp140*.dll,", "vcruntime140*.dll, under Microsoft's redistribution terms) are unmodified files next to yappr.exe.", "",
             "## Compiled into yappr.exe", "", "| Crate | Version | Licence | Source |", "|---|---|---|---|"]
    for p in pkgs:
        lines.append(f"| {p['name']} | {p['version']} | {p.get('license') or 'see source'} | {p.get('repository') or ''} |")
    lines += ["", DOWNLOADED]
    return "\n".join(lines)


def main() -> int:
    pkgs = crates()
    bad = [f"{p['name']} {p['version']}: {p.get('license')}" for p in pkgs if not allowed(p.get("license") or "")]
    text = render(pkgs)
    if "--check" in sys.argv:
        stale = not OUT.exists() or OUT.read_text(encoding="utf-8") != text
        for b in bad:
            print("licence not on the allowed list:", b)
        if stale:
            print("THIRD-PARTY-NOTICES.md is out of date: run python tools/third_party.py")
        return 1 if bad or stale else 0
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"{len(pkgs)} crates; {len(bad)} need a look")
    for b in bad:
        print("  ", b)
    return 0


if __name__ == "__main__":
    sys.exit(main())
