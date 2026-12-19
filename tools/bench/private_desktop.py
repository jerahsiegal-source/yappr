"""Run passive trials on an invisible Windows desktop, without switching desktops."""
import ctypes as c
import subprocess
import uuid
from ctypes import wintypes as w

u = c.WinDLL("user32",use_last_error=True)
k = c.WinDLL("kernel32",use_last_error=True)
u.CreateDesktopW.restype = w.HANDLE
u.GetThreadDesktop.restype = w.HANDLE


class Startup(c.Structure):
    _fields_ = [("cb",w.DWORD),("reserved",w.LPWSTR),("desktop",w.LPWSTR),("title",w.LPWSTR),
                ("coords",w.DWORD*8),("show",w.WORD),("size",w.WORD),("bytes",c.c_void_p),
                ("handles",w.HANDLE*3)]


class Process(c.Structure):
    _fields_ = [("process",w.HANDLE),("thread",w.HANDLE),("pid",w.DWORD),("tid",w.DWORD)]


class Passive:
    def __init__(self, cmd, cwd, env):
        self.name = "YapprBench"+uuid.uuid4().hex
        self.desktop = w.HANDLE(u.CreateDesktopW(self.name,None,None,0,0x1ff,None))
        if not self.desktop.value:
            raise c.WinError(c.get_last_error())
        si = Startup(cb=c.sizeof(Startup),desktop=self.name)
        pi = Process()
        block = c.create_unicode_buffer("".join(f"{key}={env[key]}\0" for key in sorted(env,key=str.upper))+"\0")
        args = c.create_unicode_buffer(subprocess.list2cmdline(cmd))
        if not k.CreateProcessW(None,args,None,None,False,0x08000404,block,cwd,c.byref(si),c.byref(pi)):
            err = c.get_last_error()
            u.CloseDesktop(self.desktop)
            raise c.WinError(err)
        self._handle = pi.process
        self.thread = w.HANDLE(pi.thread)
        self.pid = pi.pid

    def resume(self):
        if k.ResumeThread(self.thread)==-1:
            raise c.WinError(c.get_last_error())
        k.CloseHandle(self.thread)

    def verify(self, pids):
        found = []
        @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
        def visit(hwnd,_):
            pid = w.DWORD()
            u.GetWindowThreadProcessId(w.HWND(hwnd),c.byref(pid))
            if pid.value in pids:
                found.append(pid.value)
            return True
        u.EnumDesktopWindows(self.desktop,visit,0)
        if not found:
            raise RuntimeError("app absent from private desktop")
        return sorted(set(found))

    def kill(self):
        k.TerminateProcess(w.HANDLE(self._handle),1)

    def wait(self,timeout):
        handle = w.HANDLE(self._handle)
        if k.WaitForSingleObject(handle,timeout*1000)!=0:
            raise TimeoutError("app did not exit")
        k.CloseHandle(handle)
        u.CloseDesktop(self.desktop)
