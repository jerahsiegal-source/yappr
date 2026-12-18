"""Print parity rows with neither a test nor running-app evidence (first view), or neither app evidence (--app)."""
import re, sys
from pathlib import Path
sys.stdout.reconfigure(encoding="utf-8")
NONE = ("none", "no ", "-", "—")
def rows():
    for f in sorted(Path(__file__).parent.glob("[A-D]-mapped.md")):
        for l in f.read_text(encoding="utf-8").splitlines():
            if re.match(r"\| [A-D]\d{3} \|", l):
                c = [x.strip() for x in re.split(r"(?<!\\)\|", l.strip())[1:-1]]
                if len(c) == 7:
                    yield c
empty = lambda s: not s or s.lower().startswith(NONE) or s.lower() == "no"
if __name__ == "__main__":
    for r in rows():
        if empty(r[5]) and ("--app" in sys.argv or empty(r[4])):
            print(r[0], r[2][:170], "||", r[6][:60])
