"""Run from repo root using the baseline interpreter, with a new YAPPR_DATA_DIR."""
import os, sys, json, subprocess, time, shutil, socket, ctypes as c
import hashlib
from ctypes import wintypes as w
from pathlib import Path
import psutil, numpy as np, soundfile as sf
from PIL import ImageGrab
root=Path(os.environ['YAPPR_DATA_DIR']).resolve()
import hashlib
os.environ["YAPPR_TEST_VAULT"] = "YapprFixture-" + hashlib.sha1(str(root.resolve()).lower().encode()).hexdigest()[:10]
root.mkdir(parents=True,exist_ok=False)
out=Path('loop/evidence/app')
out.mkdir(parents=True,exist_ok=True)
u=c.windll.user32
u.SetProcessDPIAware()
exe=Path('target/release/yappr.exe').resolve()
driver=root/'driver'
driver.mkdir()
notes=root/'Meetings'
with socket.socket() as s:
    s.bind(('127.0.0.1',0))
    port=s.getsockname()[1]
env=dict(os.environ,YAPPR_TEST_CHORD='ctrl+shift',YAPPR_FAKE_STT='This is a test.',YAPPR_FAKE_MIC=str(root/'mic.wav'),YAPPR_FAKE_MEETING=str(root),YAPPR_API_KEY='fixture-key',YAPPR_WINDOW_TEST_DIR=str(driver))
(root/'settings.json').write_text(json.dumps(dict(meetings_dir=str(notes),llm_provider='openai',llm_base_url=f'http://127.0.0.1:{port}/v1',use_llm_cleanup=False)))
for k in ['mic','sys']:
    sf.write(root/(k+'.wav'),np.sin(np.arange(80000)*.1)*.2,16000)
def wait(f,seconds=35):
    end=time.time()+seconds
    while time.time()<end:
        v=f()
        if v:return v
        time.sleep(.15)
    raise TimeoutError(f)
def window(pid):
    found=[]
    @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
    def each(h,_):
        n=w.DWORD()
        u.GetWindowThreadProcessId(h,c.byref(n))
        if n.value==pid and u.IsWindowVisible(h) and u.GetWindowTextLengthW(h):found.append(h)
        return True
    u.EnumWindows(each,0)
    return next(iter(found),None)
def snap(h,name):
    r=w.RECT()
    u.GetWindowRect(h,c.byref(r))
    if u.GetForegroundWindow()==h:
        ImageGrab.grab((r.left+10,r.top+10,r.right-10,r.bottom-10),all_screens=True).save(out/(name+'.png'))
def js(script):
    p=driver/(str(time.time_ns())+'.js')
    tmp=p.with_suffix('.tmp')
    tmp.write_text(script)
    tmp.rename(p)
    q=p.with_suffix('.out')
    wait(q.exists)
    time.sleep(.1)
    def read():
        try:return json.loads(q.read_text(encoding='utf8'))
        except (OSError,ValueError):return None
    return wait(read).get('value')
def rpc(name,*args):
    js("window.probe=null;window.pywebview.api.call("+json.dumps(name)+","+json.dumps(args)+").then(v=>window.probe={result:v},e=>window.probe={error:String(e)});true")
    r=wait(lambda:js("window.probe"))
    assert 'error' not in r,r
    return r['result']
def start():
    global proc,h
    proc=subprocess.Popen([exe],env=env)
    child=wait(lambda:next(iter(psutil.Process(proc.pid).children()),None))
    h=wait(lambda:window(child.pid))
    wait(lambda:js("document.readyState==='complete' && !!window.pywebview && !!document.querySelector('#welcome')"))
def stop():
    if proc.poll() is None:
        for child in psutil.Process(proc.pid).children():
            child.terminate()
        proc.terminate()
        proc.wait()
def log(*args):
    print(*args,flush=True)
    with (out/'probe.txt').open('a',encoding='utf8') as f:print(*args,file=f)
def keys(*seq):
    for k in seq:
        if isinstance(k,float):time.sleep(k)
        else:u.keybd_event(abs(k),0,2 if k<0 else 0,0)
        time.sleep(.05)
def pad():
    name='yappr-fixture-'+str(time.time_ns())+'.txt'
    file=root/name
    file.write_text('')
    subprocess.Popen(['notepad.exe',file])
    def focused():
        h=u.GetForegroundWindow()
        t=c.create_unicode_buffer(512)
        u.GetWindowTextW(h,t,512)
        return h if name[:-4] in t.value else 0
    def activate():
        @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
        def find(target,_):
            title=c.create_unicode_buffer(512)
            u.GetWindowTextW(target,title,512)
            if name[:-4] in title.value and u.IsWindowVisible(target):
                u.ShowWindow(target,9)
                # Windows foreground lock clears after an Alt tap.
                u.keybd_event(164,0,0,0)
                u.keybd_event(164,0,2,0)
                u.SetForegroundWindow(target)
                return False
            return True
        if not focused():u.EnumWindows(find,0)
        return focused()
    hwnd=wait(activate,25)
    time.sleep(.5)
    def clipboard():
        # Compare locally. Never print, hash to disk or retain the user's text.
        wait(lambda:u.OpenClipboard(None))
        try:
            u.GetClipboardData.restype=c.c_void_p
            k=c.windll.kernel32
            k.GlobalLock.restype=c.c_void_p
            handle=c.c_void_p(u.GetClipboardData(13))
            if not handle:return None
            ptr=k.GlobalLock(handle)
            try:return c.wstring_at(ptr)
            finally:k.GlobalUnlock(handle)
        finally:u.CloseClipboard()
    before=clipboard()
    keys(162,160,1.0,-160,-162)
    wait(lambda:rpc('last_dictation'))
    time.sleep(1.6)
    log('hold clipboard restored',before==clipboard())
    wait(activate,5)
    keys(162,160,32,-32,-160,-162,1.0,162,160,-160,-162)
    wait(lambda:len(rpc('dictations'))>=2)
    time.sleep(1.6)
    log('hands-free clipboard restored',before==clipboard())
    wait(activate,5)
    keys(164,160,90,-90,-160,-164,1.6)
    wait(activate,5)
    keys(162,83,-83,-162,.6)
    text=file.read_text(encoding='utf-8-sig')
    log('Notepad fixture copies',text.count('This is a test.'),'history',rpc('dictations'),'re-paste clipboard restored',before==clipboard())
    assert before==clipboard()
    assert text=='This is a test.'*3
    r=w.RECT()
    u.GetWindowRect(hwnd,c.byref(r))
    if focused():ImageGrab.grab((r.left+12,r.top+77,r.left+420,r.top+180),all_screens=True).save(out/'notepad.png')
    wait(activate,5)
    keys(162,160,.6)
    try:
        u.ShowWindow(hwnd,6)
        u.SetForegroundWindow(h)
        wait(lambda:u.GetForegroundWindow()!=hwnd,3)
    finally:keys(-160,-162)
    time.sleep(1.)
    history=rpc('dictations')
    log('changed focus',history[0])
    assert len(history)==3 and not history[0]['pasted']
    u.ShowWindow(hwnd,9)
    u.SetForegroundWindow(hwnd)
    if focused():keys(162,87,-87,-162)
llm=subprocess.Popen([sys.executable,'tools/fake_llm.py',str(port),root/'llm.jsonl'])
try:
    log("binary sha256",hashlib.sha256(exe.read_bytes()).hexdigest())
    start()
    if '--pad' in sys.argv:
        wait(lambda:js("document.querySelector('#welcome').innerText.length>0"))
        pad()
        shutil.copy(root/'yappr.log',out/'hold.log')
        shutil.copy(root/'history.jsonl',out/'history.jsonl')
        sys.exit(0)
    log('welcome',wait(lambda:js("document.querySelector('#welcome').innerText.slice(0,160)")))
    snap(h,'welcome')
    state=rpc('state')
    assert not state['onboarded']
    assert subprocess.run([exe],env=env,timeout=20).returncode==0
    log('second instance exited',proc.poll() is None)
    for m in ['today','meetings','dictations','usage','google_status','last_dictation']:
        log(m,rpc(m))
    assert rpc('add_word','Yappr','yapper')[0]['word']=='Yappr'
    assert not rpc('remove_word','Yappr')
    assert not rpc('save_settings',{'retention_days':0})['ok']
    assert rpc('save_settings',{'read_speed':2.4})['settings']['read_speed']==2
    assert rpc('finish_onboarding')
    assert rpc('state')['onboarded']
    rpc('toggle_meeting')
    wait(lambda:rpc('state')['meeting_active'])
    time.sleep(2)
    rpc('toggle_meeting')
    row=wait(lambda:next((m for m in rpc('meetings') if m['ready']),None))
    log('notes',rpc('meeting',row['id']))
    folder=notes/row['id']
    assert not (folder/'audio').exists()
    assert 'fake summary' in (folder/'summary.md').read_text()
    shutil.copytree(folder,out/'meeting',dirs_exist_ok=True)
    state_file=folder/'state.json'
    metadata=json.loads(state_file.read_text())
    metadata['event']={'attendees':[{'name':'Sam','email':'sam@example.com'}],'calendar_link':'https://calendar.google.com/event','meet_link':'https://meet.google.com/abc'}
    state_file.write_text(json.dumps(metadata))
    assert rpc('resummarize',row['id'])
    refreshed=rpc('meeting',row['id'])
    assert refreshed['with']=='Sam' and refreshed['call']==metadata['event']['meet_link']
    shutil.copy(folder/'summary.md',out/'resummarized.md')
    assert not rpc('open_link','https://meet.google.com.example.org/')
    rpc('toggle_meeting')
    wait(lambda:rpc('state')['meeting_active'])
    time.sleep(2)
    stop()
    env['YAPPR_TEST_OPEN_WINDOW']='notes'
    start()
    recovered=wait(lambda:next((p.parent for p in notes.glob('*/state.json') if json.loads(p.read_text()).get('recovered')),None))
    log('recovered',recovered.name,(recovered/'transcript.md').read_text())
    shutil.copytree(recovered,out/'recovered',dirs_exist_ok=True)
    for page in ['today','words','settings','notes']:
        js(f"window.pageDone=false;go('{page}').then(()=>window.pageDone=true);true")
        wait(lambda:js('window.pageDone'))
        time.sleep(.5)
        body=js("document.body.innerText.slice(0,160)")
        assert "Something went wrong" not in body
        log(page,body)
        snap(h,page)
    for name in ['llm.jsonl','yappr.log']:shutil.copy(root/name,out/name)
    pad()
    shutil.copy(root/'yappr.log',out/'yappr.log')
finally:
    stop()
    llm.terminate()

