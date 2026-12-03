"""Read text from other apps through Windows UI Automation (the accessibility API screen readers use).

Used for two things only: noticing when the user respells a word in text Yappr just pasted, and (if the
user turned it on) finding names and email addresses in the window they are dictating into. Password
fields are never read. Nothing here stores text or sends it anywhere; callers decide what to keep.
"""
from __future__ import annotations

import ctypes
import logging
import threading
import time

log = logging.getLogger(__name__)

TEXT_PATTERN, VALUE_PATTERN = 10014, 10002
P_NAME, P_VALUE, P_IS_PASSWORD, P_CONTROL_TYPE, P_PID = 30005, 30045, 30019, 30003, 30002
TREE_SCOPE_DESCENDANTS = 4
DOCUMENT = 50030
# window furniture, not content: browser tabs (titles of other pages), toolbars, menus, title bars
CHROME_TYPES = {50018, 50019, 50021, 50010, 50011, 50009, 50037}  # Tab, TabItem, ToolBar, MenuBar, MenuItem, Menu, TitleBar
MAX_TEXT = 200_000

_local = threading.local()
_U = None
_gen_lock = threading.Lock()  # comtypes writes its generated module on first use: one thread at a time


def _api():
    """The UI Automation object for this thread (COM objects can't be shared across threads)."""
    global _U
    a = getattr(_local, "uia", None)
    if a is not None:
        return a
    import comtypes
    import comtypes.client

    try:
        comtypes.CoInitializeEx(comtypes.COINIT_MULTITHREADED)
    except OSError:
        pass  # this thread already initialised COM another way; that works too
    with _gen_lock:
        if _U is None:
            comtypes.client.GetModule("UIAutomationCore.dll")
            from comtypes.gen import UIAutomationClient as U

            _U = U
    a = comtypes.client.CreateObject(_U.CUIAutomation, interface=_U.IUIAutomation)
    _local.uia = a
    return a


def available() -> bool:
    try:
        _api()
        return True
    except Exception as e:  # not Windows, or UI Automation missing
        log.info("UI Automation unavailable: %s", e)
        return False


def focused():
    """The element that has keyboard focus, or None."""
    try:
        return _api().GetFocusedElement()
    except Exception:
        return None


def same(a, b) -> bool:
    if a is None or b is None:
        return False
    try:
        return bool(_api().CompareElements(a, b))
    except Exception:
        return False


def is_password(el) -> bool:
    try:
        return bool(el.CurrentIsPassword)
    except Exception:
        return True  # can't tell: treat it as private


def element_text(el, limit: int = MAX_TEXT) -> str | None:
    """All text in an editable element (a text box, an email body, a document), or None.

    Never reads a password field."""
    if el is None or is_password(el):
        return None
    try:
        p = el.GetCurrentPattern(TEXT_PATTERN)
        if p:
            tp = p.QueryInterface(_U.IUIAutomationTextPattern)
            return tp.DocumentRange.GetText(limit)
    except Exception:
        pass
    try:
        p = el.GetCurrentPattern(VALUE_PATTERN)
        if p:
            return p.QueryInterface(_U.IUIAutomationValuePattern).CurrentValue
    except Exception:
        pass
    return None


user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.GetForegroundWindow.restype = ctypes.c_void_p
user32.GetClassNameW.argtypes = (ctypes.c_void_p, ctypes.c_wchar_p, ctypes.c_int)


def _is_chromium(hwnd) -> bool:
    buf = ctypes.create_unicode_buffer(64)
    user32.GetClassNameW(hwnd, buf, 64)
    return buf.value.startswith("Chrome_WidgetWin")


def window_text(hwnd: int | None = None, budget_s: float = 1.5, limit: int = 300_000) -> str:
    """The visible text of one top-level window (the foreground one by default).

    When the window shows documents (a web page, an email, a Word document), only their text is read, so
    a browser's other tabs, bookmarks and address bar are left out. Otherwise everything except tabs,
    toolbars and menus. Password fields are always skipped. Stops collecting once `budget_s` is used up,
    so a huge page can't hold anything up."""
    a = _api()
    hwnd = hwnd or user32.GetForegroundWindow()
    if not hwnd:
        return ""
    t0 = time.monotonic()
    root = a.ElementFromHandle(ctypes.c_void_p(hwnd))
    cache = a.CreateCacheRequest()
    for pid in (P_NAME, P_VALUE, P_IS_PASSWORD, P_CONTROL_TYPE):
        cache.AddProperty(pid)
    is_doc = a.CreatePropertyCondition(P_CONTROL_TYPE, DOCUMENT)
    docs = root.FindAllBuildCache(TREE_SCOPE_DESCENDANTS, is_doc, cache)
    if not (docs and docs.Length) and _is_chromium(hwnd):
        # Chrome, Edge and Electron apps (Slack, Teams) only build their page tree once something asks, so the
        # first read sees just the window frame: the address bar and title. Give it a moment, and never fall
        # back to the frame for them.
        time.sleep(0.3)
        docs = root.FindAllBuildCache(TREE_SCOPE_DESCENDANTS, is_doc, cache)
        if not (docs and docs.Length):
            return ""
    scopes = [docs.GetElement(i) for i in range(docs.Length)] if docs and docs.Length else [root]
    out, total, seen = [], 0, set()
    for scope in scopes:
        els = scope.FindAllBuildCache(TREE_SCOPE_DESCENDANTS, a.CreateTrueCondition(), cache)
        for i in range(els.Length if els else 0):
            if time.monotonic() - t0 > budget_s or total > limit:
                return "\n".join(out)
            e = els.GetElement(i)
            try:
                if e.CachedIsPassword or e.CachedControlType in CHROME_TYPES:
                    continue
                for s in (e.CachedName, e.GetCachedPropertyValue(P_VALUE)):
                    if isinstance(s, str) and s and s not in seen:
                        seen.add(s)
                        out.append(s)
                        total += len(s)
            except Exception:
                continue
    return "\n".join(out)
