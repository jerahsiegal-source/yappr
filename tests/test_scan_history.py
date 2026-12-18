"""tools/scan_history.py: what must never reach GitHub is caught, and only named test files are let through."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import scan_history as scan  # noqa: E402


def found(path, text):
    out = []
    scan.scan_text(path, text, out)
    return [name for name, _, _ in out]


def test_user_paths_are_caught_with_either_slash():
    name = "jo" + "doe"
    for p in (f"C:\\Users\\{name}", f"C:\\\\Users\\\\{name}", f"c:/Users/{name}/x"):
        assert found("notes.md", p) == ["Windows user path"], p
    for p in ("C:\\Users\\<you>", "C:\\Users\\you\\x", "%USERPROFILE%\\x"):
        assert found("notes.md", p) == [], p


def test_made_up_addresses_pass_only_in_their_own_file():
    ics = "crates/yappr-core/tests/fixtures/calendar/google.ics"
    made_up, real = "oneoff@" + "google.com", "someone@" + "google.com"
    assert found(ics, made_up) == []
    assert found(ics, real) == ["email address"]
    assert found("README.md", made_up) == ["email address"]
    assert "Google API key" in found(ics, "AIza" + "x" * 35)  # keys are looked for everywhere


def test_only_the_named_recordings_pass():
    for p in scan.OK_FILES:
        assert (Path(__file__).resolve().parents[1] / p).is_file(), f"{p} is gone: take it off the list"
    assert scan.BAD_FILES.search("crates/yappr-asr/tests/data/other.wav") and "crates/yappr-asr/tests/data/other.wav" not in scan.OK_FILES
