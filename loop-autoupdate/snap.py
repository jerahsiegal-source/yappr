"""python loop-autoupdate/snap.py <folder>: one hash over every file (not .git/.venv/__pycache__) + git state."""
import hashlib, subprocess, sys
from pathlib import Path
root = Path(sys.argv[1]); h = hashlib.sha256(); n = 0
for p in sorted(root.rglob("*")):
    rel = p.relative_to(root)
    if p.is_file() and not ({".git", ".venv", "__pycache__"} & set(rel.parts)) and rel.parts[0] != "yappr.egg-info":
        h.update(str(rel).encode()); h.update(p.read_bytes()); n += 1
g = lambda *a: subprocess.run(["git", "-C", str(root), *a], capture_output=True, text=True).stdout.strip()
print(f"files={n} sha256={h.hexdigest()[:16]} head={g('rev-parse', '--short', 'HEAD') or '-'} status={g('status', '--porcelain', '--untracked-files=no')!r}")
