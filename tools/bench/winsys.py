"""Small Win32 helpers for the benchmark harness (ctypes only; no `yappr` import).

- `snapshot()`: one NtQuerySystemInformation call -> every process's pid, parent, name, CPU times,
  working set and private bytes. psutil.process_iter() is far too slow on this machine (it falls back to
  a full system query for every process it may not open), so machine-load sampling uses this instead.
- `system_times()`: idle/kernel/user time for the whole machine (GetSystemTimes).
- Keyboard: `key()`, `chord()` (SendInput, untagged, like a person typing).
- Windows: `windows_of(pids)`, `focus()`, `foreground_pid()`, `post_click()`.
"""
from __future__ import annotations

import ctypes
import struct
import time
from ctypes import wintypes

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
ntdll = ctypes.WinDLL("ntdll")

ULONG_PTR = ctypes.c_size_t

# --------------------------------------------------------------------------- processes

_SPI = 5  # SystemProcessInformation
ntdll.NtQuerySystemInformation.argtypes = [ctypes.c_ulong, ctypes.c_void_p, ctypes.c_ulong, ctypes.POINTER(ctypes.c_ulong)]
ntdll.NtQuerySystemInformation.restype = ctypes.c_long
import threading

_tls = threading.local()  # one buffer per thread: the monitor thread and the main thread both take snapshots


class Proc(tuple):
    """(pid, ppid, name, cpu_s, ws, private, create_time_100ns)"""
    __slots__ = ()
    pid = property(lambda s: s[0])
    ppid = property(lambda s: s[1])
    name = property(lambda s: s[2])
    cpu_s = property(lambda s: s[3])
    ws = property(lambda s: s[4])
    private = property(lambda s: s[5])
    created = property(lambda s: s[6])


def snapshot() -> dict[int, Proc]:
    """All processes, in one system call. x64 SYSTEM_PROCESS_INFORMATION offsets."""
    buf = getattr(_tls, "buf", None)
    if buf is None:
        buf = _tls.buf = ctypes.create_string_buffer(4 << 20)
    need = ctypes.c_ulong(0)
    while True:
        st = ntdll.NtQuerySystemInformation(_SPI, buf, len(buf), ctypes.byref(need))
        if st == 0:
            break
        if st & 0xFFFFFFFF == 0xC0000004:  # STATUS_INFO_LENGTH_MISMATCH
            buf = _tls.buf = ctypes.create_string_buffer(max(need.value + (1 << 20), len(buf) * 2))
            continue
        raise OSError(f"NtQuerySystemInformation failed: {st & 0xFFFFFFFF:#x}")
    raw = buf.raw
    base = ctypes.addressof(buf)
    out: dict[int, Proc] = {}
    off = 0
    while True:
        nxt = struct.unpack_from("<I", raw, off)[0]
        created, user, kern = struct.unpack_from("<qqq", raw, off + 32)
        nlen = struct.unpack_from("<H", raw, off + 56)[0]
        nptr = struct.unpack_from("<Q", raw, off + 64)[0]
        pid, ppid = struct.unpack_from("<QQ", raw, off + 80)
        ws = struct.unpack_from("<Q", raw, off + 144)[0]
        private = struct.unpack_from("<Q", raw, off + 184)[0]  # PagefileUsage = private bytes
        if nptr and nlen:
            name = raw[nptr - base: nptr - base + nlen].decode("utf-16-le", "replace")
        else:
            name = "System Idle Process" if pid == 0 else ""
        out[pid] = Proc((pid, ppid, name, (user + kern) / 1e7, ws, private, created))
        if not nxt:
            break
        off += nxt
    return out


def descendants(snap: dict[int, Proc], root: int, root_created: int | None = None) -> set[int]:
    """root and every process below it (parent links checked against creation time, so a reused
    parent pid can't adopt unrelated processes)."""
    kids: dict[int, list[Proc]] = {}
    for p in snap.values():
        kids.setdefault(p.ppid, []).append(p)
    if root not in snap or (root_created is not None and snap[root].created != root_created):
        return set()
    out, todo = {root}, [snap[root]]
    while todo:
        par = todo.pop()
        for c in kids.get(par.pid, []):
            if c.pid not in out and c.pid != par.pid and c.created >= par.created:
                out.add(c.pid)
                todo.append(c)
    return out


class _FT(ctypes.Structure):
    _fields_ = [("lo", wintypes.DWORD), ("hi", wintypes.DWORD)]


def system_times() -> tuple[float, float, float]:
    """(idle, kernel, user) seconds since boot, all cores summed. kernel includes idle."""
    i, k, u = _FT(), _FT(), _FT()
    kernel32.GetSystemTimes(ctypes.byref(i), ctypes.byref(k), ctypes.byref(u))
    f = lambda t: ((t.hi << 32) | t.lo) / 1e7  # noqa: E731
    return f(i), f(k), f(u)


def cpu_count() -> int:
    import os
    return os.cpu_count() or 1


# --------------------------------------------------------------------------- keyboard

class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD), ("dwFlags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("dwExtraInfo", ULONG_PTR)]


class _U(ctypes.Union):
    _fields_ = [("ki", KEYBDINPUT), ("pad", ctypes.c_byte * 32)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("u", _U)]


VK = {"lctrl": 0xA2, "lshift": 0xA0, "lalt": 0xA4, "x": 0x58, "p": 0x50, "a": 0x41, "]": 0xDD, "[": 0xDB,
      "esc": 0x1B, "neutral": 0xE8}


def key(vk: int, up: bool = False) -> None:
    i = INPUT(type=1)
    i.u.ki = KEYBDINPUT(wVk=vk, wScan=0, dwFlags=2 if up else 0, time=0, dwExtraInfo=0)
    user32.SendInput(1, ctypes.byref(i), ctypes.sizeof(INPUT))


def chord(*vks: int, hold: float = 0.06) -> None:
    for vk in vks:
        key(vk)
        time.sleep(0.03)
    time.sleep(hold)
    for vk in reversed(vks):
        key(vk, True)
        time.sleep(0.02)


def key_down(vk: int) -> bool:
    return bool(user32.GetAsyncKeyState(vk) & 0x8000)


# --------------------------------------------------------------------------- windows

user32.GetForegroundWindow.restype = wintypes.HWND
user32.WindowFromPoint.restype = wintypes.HWND
user32.ChildWindowFromPointEx.restype = wintypes.HWND
user32.ChildWindowFromPointEx.argtypes = [wintypes.HWND, wintypes.POINT, wintypes.UINT]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.GetClientRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user32.MapWindowPoints.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.POINTER(wintypes.POINT), wintypes.UINT]
EnumProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def window_pid(hwnd) -> int:
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    return pid.value


def title(hwnd) -> str:
    n = user32.GetWindowTextLengthW(hwnd)
    buf = ctypes.create_unicode_buffer(n + 1)
    user32.GetWindowTextW(hwnd, buf, n + 1)
    return buf.value


def rect(hwnd) -> tuple[int, int, int, int]:
    r = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(r))
    return r.left, r.top, r.right, r.bottom


def windows_of(pids: set[int], visible: bool = True) -> list[int]:
    """Top-level windows belonging to any of `pids`."""
    found: list[int] = []

    @EnumProc
    def cb(h, _):
        if (not visible or user32.IsWindowVisible(h)) and window_pid(h) in pids:
            found.append(h)
        return True

    user32.EnumWindows(cb, 0)
    return found


def find_window(title_text: str, pid: int | None = None) -> int:
    """Visible top-level window with this exact title, owned by `pid` or any process below it (a venv
    python.exe is a launcher: the real interpreter, which owns the window, is its child)."""
    found: list[int] = []
    pids = descendants(snapshot(), pid) if pid is not None else None

    @EnumProc
    def cb(h, _):
        if user32.IsWindowVisible(h) and title(h) == title_text and (pids is None or window_pid(h) in pids):
            found.append(h)
        return True

    user32.EnumWindows(cb, 0)
    return found[0] if found else 0


def foreground() -> int:
    return user32.GetForegroundWindow() or 0


def focus(hwnd: int, tries: int = 20) -> bool:
    """Bring our own window to the front. Windows lets only the foreground app hand focus over, so tap
    an unassigned key first (Alt would open menus)."""
    for i in range(tries):
        if foreground() == hwnd:
            return True
        key(VK["neutral"])
        key(VK["neutral"], True)
        user32.ShowWindow(hwnd, 9)  # SW_RESTORE
        if i % 2:
            # second way: join the foreground window's input queue for a moment, so Windows treats our
            # SetForegroundWindow as coming from the active app (no keys reach the other app)
            fg = foreground()
            me = kernel32.GetCurrentThreadId()
            other = user32.GetWindowThreadProcessId(fg, None) if fg else 0
            attached = bool(other and other != me and user32.AttachThreadInput(me, other, True))
            user32.BringWindowToTop(hwnd)
            user32.SetForegroundWindow(hwnd)
            if attached:
                user32.AttachThreadInput(me, other, False)
        else:
            user32.SetForegroundWindow(hwnd)
        time.sleep(0.15)
    return foreground() == hwnd


WM_LBUTTONDOWN, WM_LBUTTONUP, MK_LBUTTON = 0x0201, 0x0202, 0x0001


def post_click(hwnd: int, x: int, y: int) -> int:
    """Click at client point (x, y) of top-level `hwnd` by posting mouse messages to the window under
    it (a child, for Tk's canvas). Never moves the real mouse and can't land on another app's window."""
    pt = wintypes.POINT(x, y)
    child = user32.ChildWindowFromPointEx(hwnd, pt, 0x0001) or hwnd  # CWP_SKIPINVISIBLE
    if child != hwnd:
        pts = (wintypes.POINT * 1)(wintypes.POINT(x, y))
        user32.MapWindowPoints(hwnd, child, pts, 1)
        x, y = pts[0].x, pts[0].y
    lp = (y & 0xFFFF) << 16 | (x & 0xFFFF)
    user32.PostMessageW(child, WM_LBUTTONDOWN, MK_LBUTTON, lp)
    time.sleep(0.08)
    user32.PostMessageW(child, WM_LBUTTONUP, 0, lp)
    return child


def client_size(hwnd: int) -> tuple[int, int]:
    r = wintypes.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(r))
    return r.right - r.left, r.bottom - r.top


def dpi_scale(hwnd: int) -> float:
    try:
        user32.GetDpiForWindow.restype = wintypes.UINT
        return (user32.GetDpiForWindow(hwnd) or 96) / 96.0
    except Exception:
        return 1.0


def make_dpi_aware() -> None:
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(2)
    except Exception:
        pass
