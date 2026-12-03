"""The privacy rules in yappr/uia.py, on fake UI Automation elements (no real windows are read)."""
from yappr import uia

DOC, TAB, EDIT = uia.DOCUMENT, 50019, 50004


class El:
    def __init__(self, name="", ctype=EDIT, password=False, kids=()):
        self.CachedName, self.CachedControlType, self.CachedIsPassword = name, ctype, password
        self.CurrentIsPassword = password
        self.kids = list(kids)

    def GetCachedPropertyValue(self, pid):
        return None

    def all(self):
        for k in self.kids:
            yield k
            yield from k.all()

    def FindAllBuildCache(self, scope, cond, cache):
        found = [e for e in self.all() if cond == "all" or e.CachedControlType == cond]
        return type("Found", (), {"Length": len(found), "GetElement": lambda self, i: found[i]})()


class Api:
    def __init__(self, root):
        self.root = root

    def ElementFromHandle(self, h):
        return self.root

    def CreateCacheRequest(self):
        return type("C", (), {"AddProperty": lambda self, p: None})()

    def CreatePropertyCondition(self, pid, value):
        return value

    def CreateTrueCondition(self):
        return "all"


def _read(monkeypatch, root, chromium=False):
    monkeypatch.setattr(uia, "_api", lambda: Api(root))
    monkeypatch.setattr(uia, "_is_chromium", lambda h: chromium)
    monkeypatch.setattr(uia.time, "sleep", lambda s: None)
    return uia.window_text(hwnd=1)


def test_a_password_box_is_never_read():
    assert uia.element_text(El("hunter2", password=True)) is None

    class Unknown:
        @property
        def CurrentIsPassword(self):
            raise OSError("gone")

    assert uia.element_text(Unknown()) is None  # can't tell: treated as private


def test_only_the_page_is_read_not_tabs_address_bar_or_passwords(monkeypatch):
    page = El(ctype=DOC, kids=[El("Bryan Kim"), El("Zebrafish-SECRET", password=True)])
    root = El(kids=[El("Other tab title", TAB), El("file:///C:/Users/<you>/secret-url"), page])
    text = _read(monkeypatch, root)
    assert "Bryan Kim" in text
    for leaked in ("Zebrafish", "Other tab", "secret-url"):
        assert leaked not in text


def test_a_browser_without_its_page_tree_yet_gives_nothing_not_the_frame(monkeypatch):
    root = El(kids=[El("file:///C:/Users/<you>/secret-url"), El("Other tab title", TAB)])
    assert _read(monkeypatch, root, chromium=True) == ""
    # other apps (Notepad) have no Document: their text is read, still without tabs
    text = _read(monkeypatch, root, chromium=False)
    assert "secret-url" in text and "Other tab" not in text
