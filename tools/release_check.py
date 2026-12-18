"""Before a release goes out: check the tag matches the version, and print that version's changelog notes.

    python tools/release_check.py v0.2.0 > notes.md

Fails (exit 1) when Cargo.toml (yappr.exe), pyproject.toml or yappr/__init__.py (the bridge that moves Python
installs over) say a different version, or CHANGELOG.md has no
"## 0.2.0" section. Zip downloads compare their version with the latest release, so the numbers must match.
Used by .github/workflows/release.yml; the notes become the release text that Yappr shows after updating.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main(tag: str) -> int:
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        print(f"Tag {tag!r} isn't like v1.2.3", file=sys.stderr)
        return 1
    version = tag[1:]
    py = re.search(r'^version\s*=\s*"([^"]+)"', (ROOT / "pyproject.toml").read_text(encoding="utf-8"), re.M)
    cargo = re.search(r'^version\s*=\s*"([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)
    init = re.search(r'^__version__\s*=\s*"([^"]+)"', (ROOT / "yappr" / "__init__.py").read_text(encoding="utf-8"), re.M)
    bad = [f"{name} says {m.group(1) if m else 'nothing'}" for name, m in
           (("Cargo.toml", cargo), ("pyproject.toml", py), ("yappr/__init__.py", init)) if not m or m.group(1) != version]
    if bad:
        print(f"The tag is {tag}, but " + " and ".join(bad) + ". Bump them all, commit, and tag again.", file=sys.stderr)
        return 1
    log = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    m = re.search(rf"^## {re.escape(version)}\b.*?\n(.*?)(?=^## |\Z)", log, re.M | re.S)
    if not m or not m.group(1).strip():
        print(f"CHANGELOG.md has no notes under '## {version}'.", file=sys.stderr)
        return 1
    sys.stdout.reconfigure(encoding="utf-8")  # the notes have arrows and dashes; Windows pipes default to cp1252
    print(m.group(1).strip())
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else ""))
