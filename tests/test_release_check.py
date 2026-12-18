"""tools/release_check.py as the Windows release workflow runs it."""
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def check(tag):
    env = dict(os.environ, PYTHONIOENCODING="cp1252")  # what piped output uses on Windows
    return subprocess.run([sys.executable, str(ROOT / "tools" / "release_check.py"), tag], capture_output=True, env=env)


def version():
    return re.search(r'^version\s*=\s*"([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M).group(1)


def test_this_version_has_notes_and_they_print_on_windows():
    r = check(f"v{version()}")
    assert r.returncode == 0, r.stderr.decode(errors="replace")
    assert "→" in r.stdout.decode("utf-8")  # the notes use characters outside cp1252


def test_a_tag_for_another_version_is_refused():
    r = check("v99.0.0")
    assert r.returncode == 1 and b"Bump them all" in r.stderr
