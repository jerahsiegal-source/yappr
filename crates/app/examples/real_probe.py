"""Run from repo root using the baseline interpreter, with a new YAPPR_DATA_DIR."""
import os, sys, json, subprocess, time, shutil, socket, ctypes as c
import hashlib
from ctypes import wintypes as w
from pathlib import Path
import psutil, numpy as np, soundfile as sf

root=Path(os.environ['YAPPR_DATA_DIR']).resolve()
os.environ["YAPPR_TEST_VAULT"] = "YapprFixture-" + hashlib.sha1(str(root.resolve()).lower().encode()).hexdigest()[:10]
root.mkdir(parents=True,exist_ok=False)
out=Path(os.getenv('YAPPR_EVIDENCE','loop/evidence/app3'))
out.mkdir(parents=True,exist_ok=True)
u=c.windll.user32
u.SetProcessDPIAware()
exe=Path(os.getenv('YAPPR_EXE','target/release/yappr.exe')).resolve()
driver=root/'driver'
driver.mkdir()
notes=root/'Meetings'
with socket.socket() as s:
    s.bind(('127.0.0.1',0))
    port=s.getsockname()[1]
env=dict(os.environ,YAPPR_TEST_CHORD='alt+win',YAPPR_FAKE_MIC=str(root/'mic.wav'),YAPPR_FAKE_MEETING=str(root),YAPPR_API_KEY='fixture-key',YAPPR_WINDOW_TEST_DIR=str(driver))
(root/'settings.json').write_text(json.dumps(dict(meetings_dir=str(notes),llm_provider='openai',llm_base_url=f'http://127.0.0.1:{port}/v1',use_llm_cleanup=False)))
if '--fixes1' in sys.argv:
    env['YAPPR_FAKE_STT']='Recovered fixture words.'
if '--mme' in sys.argv:
    env['YAPPR_TEST_FAIL_WASAPI']='1'
if '--credentials' in sys.argv or '--no-key' in sys.argv:
    env.pop('YAPPR_API_KEY')
if '--migration-fail' in sys.argv:
    env['YAPPR_TEST_MIGRATION']='1'
    old=root/'legacy-fixture'
    old.mkdir()
    (root/'settings.json').rename(old/'settings.json')
    locked=old/'unreadable'
    locked.write_text('fixture')
    kernel=c.windll.kernel32
    kernel.CreateFileW.restype=w.HANDLE
    lock=kernel.CreateFileW(str(locked),0x80000000,0,None,3,0,None)
    assert lock and lock!=w.HANDLE(-1).value
if '--migration' in sys.argv:
    env['YAPPR_TEST_MIGRATION']='1'
    old=root/'legacy-fixture'
    (old/'nested').mkdir(parents=True)
    (old/'nested'/'data').write_text('keep legacy')
    (old/'murmur.log').write_text('legacy log line\n')
    (old/'collision').write_text('old')
    (root/'collision').write_text('new')
    (root/'settings.json').rename(old/'settings.json')
    original_files={f.relative_to(old):f.read_bytes() for f in old.rglob('*') if f.is_file()}
    from keyring.backends.Windows import WinVaultKeyring
    vault=WinVaultKeyring()
    service='YapprFixture-'+hashlib.sha1(str(root).lower().encode()).hexdigest()[:10]
    for target,user,key in [(service+'-legacy','llm-api-key','synthetic-old'),(service+'-legacy','anthropic-api-key','synthetic-extra'),(service,'anthropic-api-key','synthetic-kept')]:
        assert vault.get_password(target,user) is None
        vault.set_password(target,user,key)
if '--retention' in sys.argv:
    env['YAPPR_TEST_OPEN_WINDOW']='today'
    if '--app5' in sys.argv:env['YAPPR_TEST_PURGE']='1'
    (root/'history.jsonl').write_text('{"ts":"2000-01-01T00:00:00+00:00","text":"expired"}\n')
    (notes/'unrelated').mkdir(parents=True)
    (notes/'unrelated'/'keep').write_text('untouched')
    if '--app5' in sys.argv:
        for n,marker in [('recent','.yappr-meeting'),('old','.yappr-meeting'),('fallback','.murmur-meeting'),('legacy','.murmur-meeting')]:
            folder=notes/n
            folder.mkdir()
            stamp=folder/marker
            stamp.write_text('2000-01-01T00:00:00+00:00' if n!='recent' else '2090-01-01T00:00:00+00:00')
            if n=='fallback':
                stamp.write_text('bad')
                os.utime(stamp,(946684800,946684800))
            if n=='recent':os.utime(stamp,(946684800,946684800))
        print('retention before',sorted(x.name for x in notes.iterdir()))
if '--tray' in sys.argv:
    from datetime import datetime, timedelta, timezone
    start_time=datetime.now(timezone.utc)+timedelta(minutes=1)
    feed=root/'calendar.ics'
    feed.write_text('BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:demo\n'
        f'DTSTART:{start_time:%Y%m%dT%H%M%SZ}\nDTEND:{start_time+timedelta(hours=1):%Y%m%dT%H%M%SZ}\n'
        'SUMMARY:Planning fixture\nURL:https://meet.google.com/abc-defg-hij\nEND:VEVENT\nEND:VCALENDAR\n')
    settings=json.loads((root/'settings.json').read_text())
    settings.update(calendar_ics_url=feed.as_uri(),calendar_prompt_min_before=5)
    if '--refresh' not in sys.argv:
        (root/'settings.json').write_text(json.dumps(settings))
for k in ['mic','sys']:
    x,sr=sf.read('target/speech.wav')
    sf.write(root/(k+'.wav'),np.interp(np.arange(0,len(x),sr/16000),np.arange(len(x)),x),16000)
if '--chunks' in sys.argv:
    env['YAPPR_FAKE_MEETING_SPEED']='30'
    speech,sr=sf.read(root/'mic.wav')
    track=np.zeros(365*sr,dtype=np.float32)
    for offset in range(0,295,12):track[offset*sr:offset*sr+len(speech)]=speech
    sf.write(root/'mic.wav',track,sr)
    sf.write(root/'sys.wav',np.zeros_like(track),sr)
if '--fixes2' in sys.argv:
    import runpy
    fixes=runpy.run_path('tools/fixes2_probe.py')
    fixes['prepare'](globals())
def wait(f,seconds=30):
    end=time.time()+seconds
    while time.time()<end:
        if proc is not None and proc.poll() is not None:
            raise RuntimeError(f'host exited with {proc.returncode}')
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
def snap(name):
    (out/(name+'.txt')).write_text(js('document.body.innerText'),encoding='utf8')
def js(script,retries=5):
    p=driver/(str(time.time_ns())+'.js')
    tmp=p.with_suffix('.tmp')
    tmp.write_text(script)
    tmp.rename(p)
    q=p.with_suffix('.out')
    wait(q.exists)
    def read():
        try:return json.loads(q.read_text(encoding='utf8'))
        except (OSError,ValueError):return None
    result=wait(read)
    if result.get('ok') is False:
        if retries and 'Permission denied' in str(result) and p.name in str(result):
            return js(script,retries-1)
        raise RuntimeError(result['value'])
    return result.get('value')
def rpc(name,*args):
    js("window.probe=null;window.pywebview.api.call("+json.dumps(name)+","+json.dumps(args)+").then(v=>window.probe={result:v},e=>window.probe={error:String(e)});true")
    r=wait(lambda:js("window.probe"))
    assert 'error' not in r,r
    return r['result']
proc=None
def start():
    global proc,h
    if '--baseline' in sys.argv:
        base=Path('target/base').resolve()
        env.update(PYTHONPATH=str(base),APPDATA=str(root),LOCALAPPDATA=str(root),PYTHON_KEYRING_BACKEND='keyring.backends.null.Keyring',YAPPR_ANTHROPIC_API_KEY='fixture-key')
        code="from yappr import settings_ui,config; settings_ui.RUN_KEY=r'Software\\\\YapprApp3Scratch'; config.KEYRING_SERVICE='YapprApp3Scratch'; from yappr.app import main;main()"
        proc=subprocess.Popen([Path(sys.executable).with_name('pythonw.exe'),'-c',code],cwd=base,env=env)
    else:
        if '--fixes2' in sys.argv:
            with (root/'debug.txt').open('wb') as trace:
                proc=subprocess.Popen([exe],env=env,stderr=trace)
        else:
            proc=subprocess.Popen([exe],env=env)
    def visible():
        return next((hwnd for p in psutil.Process(proc.pid).children() if (hwnd:=window(p.pid))),None)
    h=wait(visible)
    if '--fixes2' in sys.argv:
        log('visible after launch',round(time.monotonic()-launch,3),'topmost',bool(u.GetWindowLongW(h,-20)&8))
        if '--trace2' in sys.argv:
            shown=time.monotonic()
            wait(lambda:not u.GetWindowLongW(h,-20)&8,5)
            log('topmost cleared after visible',round(time.monotonic()-shown,3))
    log("host",proc.pid,"window",h)
    wait(lambda:js("document.readyState==='complete' && !!window.pywebview && !!document.querySelector('#welcome')"))
def stop():
    if proc and proc.poll() is None:
        tree=psutil.Process(proc.pid).children(recursive=True)
        proc.terminate()
        proc.wait(timeout=10)
        for child in tree:
            try:child.terminate()
            except psutil.NoSuchProcess:pass
        _,alive=psutil.wait_procs(tree,timeout=10)
        if alive and ('--app5' in sys.argv or '--mme' in sys.argv or '--fixes1' in sys.argv or '--mic-long' in sys.argv or '--fixes2' in sys.argv):
            log('remaining descendants for supervising Job Object',[p.pid for p in alive])
        else:assert not alive,alive
def log(*args):
    print(*args,flush=True)
    with (out/'probe.txt').open('a',encoding='utf8') as f:print(*args,file=f)
def clipboard():
    wait(lambda:u.OpenClipboard(None))
    try:
        u.GetClipboardData.restype=c.c_void_p
        kernel=c.windll.kernel32
        kernel.GlobalLock.restype=c.c_void_p
        handle=c.c_void_p(u.GetClipboardData(13))
        if not handle:return None
        ptr=kernel.GlobalLock(handle)
        try:return c.wstring_at(ptr)
        finally:kernel.GlobalUnlock(handle)
    finally:u.CloseClipboard()
def menu_actions(bar):
    def menu():
        handles=[]
        @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
        def inspect(hwnd,_):
            pid=w.DWORD()
            u.GetWindowThreadProcessId(hwnd,c.byref(pid))
            if pid.value==proc.pid:
                name=c.create_unicode_buffer(64)
                u.GetClassNameW(hwnd,name,64)
                if name.value=='#32768' and u.IsWindowVisible(hwnd):
                    handles.append(hwnd)
            return True
        u.EnumWindows(inspect,0)
        return next(iter(handles),None)
    def choose(label, moved=False,bar_menu=False):
        tray=label and not bar_menu
        assert u.PostMessageW(bar,0x800a if tray else 0x205,0,0x205 if tray else 0)
        popup=wait(menu,8)
        u.SendMessageW.restype=c.c_ssize_t
        handle=w.HANDLE(u.SendMessageW(popup,0x1e1,0,0))
        labels=[]
        for index in range(u.GetMenuItemCount(handle)):
            buf=c.create_unicode_buffer(96)
            u.GetMenuStringW(handle,index,buf,96,0x400)
            labels.append(buf.value)
        if not label:
            disabled=u.GetMenuState(handle,len(labels)-1,0x400)&3
            assert u.PostMessageW(bar,0x1f,0,0)
            wait(lambda:not menu(),5)
            log('bar menu',labels,'disabled',disabled)
            assert disabled and labels==['Open Yappr','Hide the bar']+(['Move it back to the middle'] if moved else [])+['','Drag the bar to move it']
            return
        log('tray menu' if tray else 'bar action menu',labels)
        index=labels.index(label)
        rect=w.RECT()
        assert u.GetMenuItemRect(None,handle,index,c.byref(rect))
        pt=w.POINT((rect.left+rect.right)//2,(rect.top+rect.bottom)//2)
        old=w.POINT()
        assert u.GetCursorPos(c.byref(old))
        try:
            assert u.SetCursorPos(pt.x,pt.y)
            assert u.WindowFromPoint(pt)==popup and menu()==popup
            for flag in (2,4):
                u.mouse_event(flag,0,0,0,0)
            wait(lambda:not menu(),6)
        finally:
            u.SetCursorPos(old.x,old.y)
    return choose

def sample(speed=1.0,voice='af_heart'):
    log('sample',voice,speed,'cpu before',psutil.cpu_percent(interval=.5),
        'available MiB',psutil.virtual_memory().available//1048576)
    import pyaudiowpatch as pa
    p=pa.PyAudio()
    d=p.get_default_wasapi_loopback()
    sr=int(d['defaultSampleRate'])
    n=d['maxInputChannels']
    buf=[]
    def save(data,*args):
        buf.append(data)
        return None,pa.paContinue
    count=(root/'yappr.log').read_text(encoding='utf8').count('read finished')
    with p.open(format=pa.paFloat32,channels=n,rate=sr,input=True,input_device_index=d['index'],stream_callback=save) as stream:
        assert rpc('hear_sample',voice,speed)
        wait(lambda:(root/'yappr.log').read_text(encoding='utf8').count('read finished')>count,90)
        wait(lambda:bool(buf),3)
    p.terminate()
    x=np.frombuffer(b''.join(buf),dtype='f').reshape(-1,n).mean(axis=1)
    log('cpu during',psutil.cpu_percent(),'available MiB',psutil.virtual_memory().available//1048576)
    log('loopback frames',len(x),'rate',sr,'rms',float(np.mean(x*x)**.5))
    assert np.max(abs(x))>.001
    if '--speed' in sys.argv or '--voices' in sys.argv:
        return len(x)/sr
    for name in ['mic','sys']:
        sf.write(root/(name+'.wav'),np.interp(np.arange(0,len(x),sr/16000),np.arange(len(x)),x),16000)
    return len(x)/sr
llm=subprocess.Popen([sys.executable,'tools/fake_llm.py',str(port),root/'llm.jsonl','--fixture-contract',*(['--capture-synthetic'] if '--trace2' in sys.argv else []),*(['--reject-fixture'] if '--fixes2' in sys.argv else []),*(['--slow-first'] if '--finish2' in sys.argv or '--summary-quit' in sys.argv or '--fixes1' in sys.argv or '--queue' in sys.argv or '--notices' in sys.argv else [])])
try:
    log("trial",sys.argv[1:],time.strftime("%H:%M:%S"),"cpu",psutil.cpu_percent(interval=.5),"available MiB",psutil.virtual_memory().available//1048576)
    if '--baseline' not in sys.argv:log("binary sha256",hashlib.sha256(exe.read_bytes()).hexdigest())
    launch=time.monotonic()
    start()
    if '--fixes2' in sys.argv:
        fixes['run'](globals())
        sys.exit(0)
    if '--mme' in sys.argv:
        assert (exe.parent/'libportaudio64bit.dll').is_file(), 'F5 missing fallback'
        sample(1.8)
        assert 'backend MME' in (root/'yappr.log').read_text()
        log('F5 MME playback verified')
        sys.exit(0)
    if '--migration-fail' in sys.argv:
        kernel.CloseHandle(w.HANDLE(lock))
        lines=(root/'yappr.log').read_text().splitlines()
        failed=next(l for l in lines if 'carried over from Murmur: migration failed:' in l)
        assert any('Yappr started' in l for l in lines)
        assert not (root/'.migrated-from-murmur').exists()
        log('locked legacy file',failed.replace(str(root),'<fixture>'),'started, marker absent')
        sys.exit(0)
    if '--migration' in sys.argv:
        assert {f.relative_to(old):f.read_bytes() for f in old.rglob('*') if f.is_file()}==original_files
        assert (root/'collision').read_text()=='new'
        assert (root/'nested'/'data').read_text()=='keep legacy'
        assert (root/'.migrated-from-murmur').read_text()=='Copied from Murmur. The Murmur files were left in place.\n'
        assert vault.get_password(service,'llm-api-key')=='synthetic-old'
        assert vault.get_password(service,'anthropic-api-key')=='synthetic-kept'
        assert vault.get_password(service+'-legacy','anthropic-api-key')=='synthetic-extra'
        lines=(root/'yappr.log').read_text().splitlines()
        assert lines[0]=='legacy log line'
        log('legacy tree unchanged, collision preserved, both credential policies passed',[l for l in lines if 'carried over from Murmur:' in l])
        stop()
        (old/'second').touch()
        (root/'settings.json').unlink()
        start()
        assert not (root/'second').exists()
        log('marker prevented a second migration after removing destination settings')
        sys.exit(0)
    if '--net' in sys.argv:
        import threading,ipaddress
        finished=threading.Event()
        samples=[]
        def monitor():
            host=psutil.Process(proc.pid)
            while not finished.is_set():
                for process in [host,*host.children(recursive=True)]:
                    try:
                        for conn in process.net_connections(kind='inet'):
                            samples.append((process.pid,process.name(),conn.status,
                                'local' if not conn.raddr or ipaddress.ip_address(conn.raddr.ip).is_loopback else 'external'))
                        samples.append((process.pid,process.name(),'sample',''))
                    except psutil.NoSuchProcess:pass
                finished.wait(.12)
        observer=threading.Thread(target=monitor,daemon=True)
        observer.start()
    if '--retention' in sys.argv:
        assert rpc('state')['onboarded']
        wait(lambda:'retention purge:' in (root/'yappr.log').read_text(),10)
        assert (root/'history.jsonl').read_text()==''
        assert (notes/'unrelated'/'keep').read_text()=='untouched'
        if '--app5' in sys.argv:
            remaining=sorted(x.name for x in notes.iterdir())
            log('retention after',remaining,'migration marker',(root/'.migrated-from-murmur').exists())
            assert remaining==['recent','unrelated'] and not (root/'.migrated-from-murmur').exists()
            (root/'history.jsonl').write_text('{"ts":"2000-01-01T00:00:00+00:00","text":"expired again"}\n')
            wait(lambda:(root/'yappr.log').read_text().count('retention purge:')>=2,8)
            assert (root/'history.jsonl').read_text()==''
            log('second expired row gone', [x for x in (root/'yappr.log').read_text().splitlines() if 'retention purge:' in x])
        log('expired history purged on startup and unmarked folder intact')
        sys.exit(0)
    log('welcome',wait(lambda:js("document.querySelector('#welcome').innerText.slice(0,160)")))
    snap('welcome')
    if any(mode in sys.argv for mode in ('--tray','--bar','--quit','--app5')):
        def bars():
            found=[]
            @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
            def each(hwnd,_):
                pid=w.DWORD()
                u.GetWindowThreadProcessId(hwnd,c.byref(pid))
                if pid.value==proc.pid:
                    name=c.create_unicode_buffer(128)
                    u.GetClassNameW(hwnd,name,128)
                    if name.value=='YapprBar' and u.IsWindowVisible(hwnd):
                        r=w.RECT()
                        u.GetWindowRect(hwnd,c.byref(r))
                        found.append((r.bottom-r.top,hwnd))
                return True
            u.EnumWindows(each,0)
            return sorted(found)
        if '--app5' in sys.argv:
            from PIL import ImageGrab
            bar=wait(bars)[0][1]
            def frame(name):
                assert u.IsWindowVisible(bar)
                image=ImageGrab.grab(window=bar)
                assert 20 <= image.height <= 180 and image.width < 1800
                ink=image.getcolors(100000)
                assert any(color==(42,24,16) and count>100 for count,color in ink)
                image.save(out/(name+'.png'))
                return image
        if '--quit' in sys.argv or '--app5' in sys.argv:
            bar=wait(bars)[0][1]
            choose=menu_actions(bar)
        if '--quit' in sys.argv:
            if '--summary-quit' in sys.argv:
                folder=notes/'sample'
                folder.mkdir(parents=True)
                (folder/'transcript.md').write_text('# Call\n\nFixture\n\n[00:00] **Me:** Test.')
                js("window.pywebview.api.call('resummarize',['sample']);true")
                wait(lambda:(root/'llm.jsonl').exists())
                choose('Quit Yappr')
                assert not (folder/'summary.md').exists()
                assert proc.wait(timeout=25)==0 and 'fake summary' in (folder/'summary.md').read_text()
                log('F1 quit waited for in-flight summary')
                sys.exit(0)
            if '--menu' in sys.argv:
                choose('Hide the bar')
                wait(lambda:not bars() and not rpc('state')['settings']['show_bar'],6)
                choose('Show the bar')
                wait(lambda:bars() and rpc('state')['settings']['show_bar'],6)
                choose('Check for updates now')
                wait(lambda:'Updates are off' in (root/'yappr.log').read_text(),8)
                js("$('#skip1').click();true")
                wait(lambda:js("!!$('#skip2')"))
                js("$('#skip2').click();true")
                wait(lambda:js("!!$('#done')"))
                js("$('#done').click();true")
                wait(lambda:js("$('#welcome').hidden"))
                choose('Meeting notes')
                wait(lambda:js("!!document.querySelector('[data-mode=dictations]')"),8)
                choose('Settings')
                wait(lambda:js("!!$('#prov')"),8)
                log('tray visibility, check, notes and settings routes passed')
                wait(lambda:'voice model loaded' in (root/'yappr.log').read_text())
                assert rpc('hear_sample','af_heart',.8)
                wait(lambda:rpc('state')['settings']['read_speed']==.8)
                choose('Stop reading aloud')
                wait(lambda:'read stopped' in (root/'yappr.log').read_text(),8)
                log('tray stopped playback')
                sys.exit(0)
            choose('Take meeting notes')
            wait(lambda:rpc('state')['meeting_active'])
            wait(lambda:any(notes.glob('*/audio/*.flac')),10)
            recorded=time.monotonic()
            wait(lambda:time.monotonic()-recorded>sf.info(root/'mic.wav').duration)
            choose('Quit Yappr')
            assert proc.wait(timeout=150)==0 and not u.IsWindow(h)
            folder=next(notes.iterdir())
            assert 'report' in (folder/'transcript.md').read_text()
            assert 'fake summary' in (folder/'summary.md').read_text()
            log('tray quit finished meeting and closed window')
            sys.exit(0)
        if '--restart-hidden' in sys.argv:
            choose('Hide the bar',bar_menu=True)
            wait(lambda:not bars() and not rpc('state')['settings']['show_bar'])
            stop()
            start()
            wait(lambda:js("!!$('#try')"))
            assert not bars() and not rpc('state')['settings']['show_bar']
            assert u.GetForegroundWindow()==h
            original=clipboard()
            js("$('#try').focus();true")
            try:
                u.keybd_event(91,0,0,0)
                u.keybd_event(164,0,0,0)
                time.sleep(2.8)
            finally:
                u.keybd_event(164,0,2,0)
                u.keybd_event(91,0,2,0)
            wait(lambda:js("$('#try').value==='Please send the report today.'"),10)
            wait(lambda:clipboard()==original)
            assert not bars()
            log('bar hidden by menu, still hidden after restart, hotkey pasted and clipboard restored')
            sys.exit(0)
        if '--geometry' in sys.argv:
            window_pid=w.DWORD()
            u.GetWindowThreadProcessId(h,c.byref(window_pid))
            assert window_pid.value in [p.pid for p in psutil.Process(proc.pid).children()]
            size=(w.POINT*5)()
            u.SendMessageW(h,0x24,0,c.byref(size))
            log('geometry host, child, initial viewport, minimum tracking size',proc.pid,window_pid.value,js('[document.title,innerWidth,innerHeight]'),size[3].x,size[3].y)
            assert u.SetWindowPos(h,0,0,0,size[3].x,size[3].y,6)
            wait(lambda:js('innerWidth<900'))
            log('narrow viewport',js('[innerWidth,innerHeight,matchMedia("(max-width:900px)").matches,getComputedStyle(document.body).backgroundColor]'))
            def focus_own_window():
                if u.GetForegroundWindow()!=h:
                    u.keybd_event(164,0,0,0)
                    u.keybd_event(164,0,2,0)
                    u.SetForegroundWindow(h)
                return u.GetForegroundWindow()==h
            wait(focus_own_window,6)
            u.keybd_event(9,0,0,0)
            u.keybd_event(9,0,2,0)
            time.sleep(.2)
            log('keyboard focus',js('[document.activeElement.tagName,getComputedStyle(document.activeElement).outline]'))
            u.PostMessageW(h,16,0,0)
            wait(lambda:not psutil.pid_exists(window_pid.value))
            log('window process gone, host live',proc.poll() is None)
            sys.exit(0)
        if '--bar' in sys.argv:
            bar=wait(bars)[0][1]
            def rect():
                r=w.RECT()
                assert u.GetWindowRect(bar,c.byref(r))
                return (r.left,r.top,r.right,r.bottom)
            original=rect()
            if '--app5' in sys.argv:
                frame('idle')
                area=w.RECT()
                assert u.SystemParametersInfoW(48,0,c.byref(area),0)
                dpi=u.GetDpiForWindow(bar)
                log('work area',area.left,area.top,area.right,area.bottom,'dpi',dpi,'rect',original)
                assert abs(original[0]+original[2]-area.left-area.right)<=1
                assert area.bottom-original[3]==10*dpi//96
                choose(None)
            ex=u.GetWindowLongW(bar,-20)
            assert ex&0x08000000 and ex&8 and ex&128
            point=w.POINT()
            assert u.GetCursorPos(c.byref(point))
            def capture():
                info=(w.DWORD*18)()
                info[0]=c.sizeof(info)
                assert u.GetGUIThreadInfo(u.GetWindowThreadProcessId(bar,None),info)
                return c.cast(c.byref(info,24),c.POINTER(w.HWND))[0]
            try:
                assert u.PostMessageW(bar,0x201,1,0)
                wait(lambda:capture()==bar,5)
                assert u.SetCursorPos(max(0,point.x-120) if point.x>120 else point.x+120,
                                      max(0,point.y-100) if point.y>100 else point.y+100)
                assert u.PostMessageW(bar,0x200,1,0)
                wait(lambda:rect()!=original,5)
            finally:
                u.PostMessageW(bar,0x202,0,0)
                wait(lambda:capture()!=bar,5)
                u.SetCursorPos(point.x,point.y)
            wait(lambda:rpc('state')['bar_moved'])
            pos=json.loads((root/'settings.json').read_text())['bar_position']
            if '--app5' in sys.argv: choose(None,True)
            log('drag',original,rect(),pos,hex(ex))
            assert len(pos)==2 and all(0<=v<=1 for v in pos)
            js("go('settings','general');true")
            wait(lambda:js("!!$('#barreset')"))
            js("$('#barreset').click();true")
            wait(lambda:not rpc('state')['bar_moved'] and rect()==original)
            assert json.loads((root/'settings.json').read_text())['bar_position']==[]
            log('bar returned to original bounds')
            sys.exit(0)
        if '--tray' in sys.argv:
            if '--refresh' in sys.argv:
                assert not rpc('today').get('next_meeting')
                assert rpc('save_settings',dict(calendar_ics_url=feed.as_uri(),calendar_prompt_min_before=5))['ok']
            wait(lambda:len(bars())==2)
            (_,bar),(_,prompt)=bars()
            log('prompt icon',bool(u.SendMessageW(prompt,0x7f,1,0) or u.SendMessageW(prompt,0x7f,0,0) or u.GetClassLongW(prompt,-14)))
            assert u.GetWindowLongW(prompt,-20)&0x08000000
            assert u.GetWindowLongW(bar,-20)&0x08000000
            assert rpc('today')['next_meeting']['title']=='Planning fixture'
            js("go('today');true")
            wait(lambda:js("document.querySelector('.next')?.innerText.includes('Planning fixture')"))
            card=js("document.querySelector('.next').innerText")
            log('next card',card)
            assert 'Yappr will offer to take notes' in card and 'Take notes now' in card
            dpi=u.GetDpiForWindow(prompt)
            if '--refresh' in sys.argv:
                rpc('toggle_meeting')
                log('new feed applied without restart, untitled meeting started via API')
            else:
                assert u.PostMessageW(prompt,0x202,0,(84*dpi//96<<16)+(110*dpi//96))
            wait(lambda:rpc('state')['meeting_active'] and len(bars())==1)
            state=json.loads(next(notes.glob('*/state.json')).read_text())
            assert state['title']=='Planning fixture',state.keys()
            js("go('today');true")
            wait(lambda:js("document.querySelector('.next')?.innerText.includes('Taking notes now')"))
            assert js("!document.querySelector('.next').innerText.includes('Starts in')")
            log('calendar named meeting, noactivate and dismissal passed')
            rpc('toggle_meeting')
            wait(lambda:next(iter(notes.glob('*/summary.md')),None),180)
            u.ShowWindow(h,6)
            wait(lambda:u.IsIconic(h))
            assert u.PostMessageW(bar,0x800a,0,0x202)
            wait(lambda:not u.IsIconic(h))
            log('tray callback restored minimized window')
            assert u.PostMessageW(h,0x10,0,0)
            wait(lambda:not u.IsWindow(h))
            assert u.PostMessageW(bar,0x800a,0,0x202)
            wait(lambda:(root/'yappr.log').read_text().count('window opened')==2)
            log('tray callback reopened closed window')
            sys.exit(0)
    if '--voices' in sys.argv or '--speed' in sys.argv:
        wait(lambda:'voice model loaded' in (root/'yappr.log').read_text())
        if '--voices' in sys.argv:
            for voice in 'af_heart af_bella af_nicole am_michael am_fenrir am_puck bf_emma bm_george'.split():
                assert sample(1.,voice)>1
                assert json.loads((root/'settings.json').read_text())['read_voice']==voice
            idle=time.monotonic()
            wait(lambda:time.monotonic()-idle>=65,90)
            log("idle seconds",time.monotonic()-idle)
            assert sample(2.)>1
        else:
            for speed in (1.,2.,2.):assert sample(speed)>1
        if '--baseline' not in sys.argv:
            modules=sorted({m.path for m in psutil.Process(proc.pid).memory_maps()
                            if m.path.lower().endswith(('.exe','.dll'))})
            (out/'modules.txt').write_text('\n'.join(modules),encoding='utf8')
            for dll in ['onnxruntime','vcruntime140','vcruntime140_1','msvcp140','msvcp140_1','espeak-ng']:
                paths=[Path(m) for m in modules if Path(m).stem.lower()==dll]
                log('loaded',dll,paths)
                assert paths and all(m.is_relative_to(exe.parents[2]) for m in paths)
        sys.exit(0)
    if '--compare' in sys.argv:
        wait(lambda:'voice model loaded' in (root/'yappr.log').read_text())
        for speed in (1.,2.):
            dur=sample(speed)
            log("speaker",speed,dur)
            rpc('toggle_meeting')
            wait(lambda:rpc('state')['meeting_active'])
            time.sleep(dur+1)
            rpc('toggle_meeting')
            wait(lambda:len(list(notes.glob('*/summary.md')))>=int(speed),180)
            log('transcript',sorted(notes.glob('*/transcript.md'))[-1].read_text(encoding='utf8'))
        sys.exit(0)
    if '--credentials' in sys.argv:
        assert not rpc('state')['has_key']['openai']
        assert rpc('state')['settings']['llm_base_url']==f'http://127.0.0.1:{port}/v1'
        try:
            js("$('#skip1').click();true")
            wait(lambda:js("!!$('#wkey')"))
            assert js("$('#wkey').type")=='password'
            assert js("$('#next2').click();$('#wkeyrow .msg').innerText")=='! Paste your key first, or skip for now.'
            js("$('#wkey').value='synthetic-app4';$('#next2').click();true")
            wait(lambda:js("$('#wkeyrow .msg')?.innerText.includes('Key saved')"),8)
            wait(lambda:js("!!$('#done')"))
            assert rpc('state')['has_key']['openai']
            js("$('#done').click();true")
            wait(lambda:js("$('#welcome').hidden"))
            js("go('settings');true")
            wait(lambda:js("!!$('#savekey')"))
            assert js("$('#key').placeholder.includes('(saved)') && $('#key').type==='password'")
            assert js("$('#savekey').click();$('#toast').innerText")=='Paste your key first'
            js("$('#key').value='synthetic-app4-replaced';$('#savekey').click();true")
            wait(lambda:js("$('#toast').innerText==='Key saved'"),6)
            assert all('synthetic-app4' not in f.read_text() for f in root.iterdir() if f.is_file() and f.suffix in ('.json','.log','.jsonl'))
            log('welcome rejected empty key, local test and save advanced, Settings masked, rejected empty and replaced')
        finally:
            assert not rpc('set_api_key','openai','')
            assert not rpc('state')['has_key']['openai']
            log('scratch provider credential removed')
        assert rpc('test_connection','openai',f'http://127.0.0.1:{port}/v1','fixture','')['message']=='Add your key first.'
        sys.exit(0)
    if '--models' in sys.argv:
        assert rpc('save_settings',dict(llm_model='fixture-default',llm_summary_model=''))['ok']
        assert rpc('add_word','Reportly','report')
        rpc('toggle_meeting')
        wait(lambda:rpc('state')['meeting_active'])
        began=time.monotonic()
        wait(lambda:time.monotonic()-began>sf.info(root/'mic.wav').duration+.5)
        rpc('toggle_meeting')
        folder=wait(lambda:next(iter(notes.glob('*/summary.md')),None),90).parent
        transcript=(folder/'transcript.md').read_text()
        log('dictionary meeting',transcript)
        assert 'Reportly' in transcript
        assert rpc('save_settings',dict(llm_summary_model='fixture-summary'))['ok']
        state_file=folder/'state.json'
        state=json.loads(state_file.read_text())
        state['event']={'attendees':[{'name':'Sam','email':'sam@localhost'}]}
        state_file.write_text(json.dumps(state))
        assert rpc('resummarize',folder.name)
        requests=[json.loads(line) for line in (root/'llm.jsonl').read_text().splitlines()]
        log('summary requests',requests)
        assert [r['model'] for r in requests]==['fixture-default','fixture-summary']
        assert all(r['fixture_spelling'] and not r['fixture_email'] for r in requests)
        sys.exit(0)
    if '--failures' in sys.argv:
        mic=root/'mic.wav'
        mic.rename(root/'absent.wav')
        rpc('toggle_meeting')
        wait(lambda:'meeting start failed' in (root/'yappr.log').read_text())
        assert not rpc('state')['meeting_active'] and not list(notes.glob('*'))
        log('failed capture cleaned up')
        (root/'absent.wav').rename(mic)
        rpc('toggle_meeting')
        wait(lambda:rpc('state')['meeting_active'])
        llm.terminate()
        llm.wait()
        then=time.monotonic()
        wait(lambda:time.monotonic()-then>sf.info(mic).duration+.5)
        rpc('toggle_meeting')
        folder=next(notes.iterdir())
        wait(lambda:json.loads((folder/'state.json').read_text()).get('error'),150)
        assert 'report' in (folder/'transcript.md').read_text()
        log('summary failure retained transcript',json.loads((folder/'state.json').read_text())['error'])
        sys.exit(0)
    if '--notices' in sys.argv:
        rpc('toggle_meeting')
        folder=wait(lambda:next((x.parent for x in notes.glob('*/state.json')),None))
        time.sleep(3)
        prefix='error' if '--error' in sys.argv else 'success'
        if '--error' in sys.argv:(folder/'summary.md').mkdir()
        path=driver/(str(time.time_ns())+'.js')
        tmp=path.with_suffix('.tmp')
        tmp.write_text("void window.pywebview.api.call('toggle_meeting',[])")
        start_notice=time.monotonic()
        tmp.rename(path)
        last=None
        i=0
        while time.monotonic()-start_notice<9:
            im=ImageGrab.grab(window=bar)
            if im.width!=last and im.width<1300 and 20<=im.height<=180:
                im.save(out/f'{prefix}-notice{i}.png')
                log(prefix,'bar change',i,im.width,round(time.monotonic()-start_notice,3))
                last=im.width
                i+=1
            time.sleep(.04)
        state=json.loads((folder/'state.json').read_text())
        assert state['finished'] and bool(state.get('error'))==('--error' in sys.argv)
        log(prefix,'notes finished',state['finished'],'error present',bool(state.get('error')))
        sys.exit(0)
    if '--explorer' in sys.argv:
        assert not notes.exists()
        assert rpc('open_notes_folder')
        assert notes.is_dir()
        def close_own_folder(path):
            script="""
$ErrorActionPreference='Stop'
$shell=New-Object -ComObject Shell.Application
$deadline=(Get-Date).AddSeconds(15)
do {
    foreach($win in $shell.Windows()){
        if($win.Document.Folder.Self.Path -eq $env:YAPPR_PROBE_FOLDER){
            $id=$win.HWND
            $win.Quit()
            Start-Sleep -Milliseconds 800
            foreach($open in $shell.Windows()){
                if($open.Document.Folder.Self.Path -eq $env:YAPPR_PROBE_FOLDER){throw 'Still open'}
            }
            Write-Output "matched and closed Explorer HWND $id"
            exit 0
        }
    }
    Start-Sleep -Milliseconds 150
} while ((Get-Date) -lt $deadline)
throw 'No matching window'
"""
            log(subprocess.check_output(['powershell','-NoProfile','-Command',script],env=dict(env,YAPPR_PROBE_FOLDER=str(path)),text=True).strip())
        close_own_folder(notes)
        own=notes/'Planning fixture'
        own.mkdir()
        (own/'.yappr-meeting').touch()
        assert rpc('open_notes_folder',own.name)
        close_own_folder(own)
        sys.exit(0)
    if '--picker' in sys.argv or '--autosave' in sys.argv:
        for button in ['skip1','skip2','done']:
            wait(lambda:js(f"!!$('#{button}')"))
            js(f"$('#{button}').click();true")
        wait(lambda:js("$('#welcome').hidden"))
        js("go('settings','meetings');true")
        wait(lambda:js("!!$('#browse')"))
        log('settings default screen_context',rpc('state')['settings']['screen_context'])
        log('meeting controls',js("Array.from(document.querySelectorAll('[data-k]')).map(e=>e.dataset.k)"))
        if '--autosave' in sys.argv:
            for k in js("Array.from(document.querySelectorAll('[data-k]')).map(e=>e.dataset.k)"):
                js(f"""$('#toast').textContent='';document.querySelector('[data-k={k}]').dispatchEvent(new Event('change'));true""")
                result=wait(lambda:js("$('#toast').textContent"),5)
                log('change',k,result)
                assert result=='Saved'
            js("""$('#toast').textContent='';window.bad=document.querySelector('[data-k=llm_base_url]');bad.value='http://example.com';bad.dispatchEvent(new Event('change'));true""")
            wait(lambda:js("$('#toast').textContent==='Not saved'"))
            message=js("document.querySelector('[data-k=llm_base_url]').closest('.set').querySelector('.msg').textContent")
            log('refusal messages',js("Array.from(document.querySelectorAll('.msg')).map(e=>e.textContent).filter(Boolean)"))
            log('Not saved',repr(message))
            assert message.strip().startswith('!') and 'example.com' not in rpc('state')['settings']['llm_base_url']
            sys.exit(0)
        picked=root/'Chosen'
        picked.mkdir()
        pid=w.DWORD()
        u.GetWindowThreadProcessId(h,c.byref(pid))
        def dialog():
            hwnd=0
            while True:
                hwnd=u.FindWindowExW(0,hwnd,'#32770',None)
                if not hwnd:return
                owner=w.DWORD()
                u.GetWindowThreadProcessId(hwnd,c.byref(owner))
                if owner.value==pid.value and u.IsWindowVisible(hwnd):return hwnd
        js("$('#browse').click();true")
        dlg=wait(dialog,8)
        try:
            time.sleep(.6)
            fields=[]
            @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
            def inspect_field(hwnd,_):
                name=c.create_unicode_buffer(128)
                u.GetClassNameW(hwnd,name,len(name))
                if name.value=='Edit' and u.IsWindowVisible(hwnd):
                    rect=w.RECT()
                    u.GetWindowRect(hwnd,c.byref(rect))
                    fields.append((rect.top,hwnd))
                return True
            u.EnumChildWindows(dlg,inspect_field,0)
            box=max(fields,default=(0,None))[1]
            log('picker pid',pid.value,'dialog',dlg,'folder field',box)
            assert box
            assert u.SendMessageW(box,12,0,str(picked))
            button=u.GetDlgItem(dlg,1)
            assert button
            u.PostMessageW(button,0xf5,0,0)
            time.sleep(1)
            if u.IsWindow(dlg):u.PostMessageW(button,0xf5,0,0)
            wait(lambda:not u.IsWindow(dlg),6)
            wait(lambda:json.loads((root/'settings.json').read_text())['meetings_dir']==str(picked),6)
            log('Browse picked scratch Chosen and persisted, toast',js("$('#toast').textContent"))
        finally:
            if u.IsWindow(dlg):u.PostMessageW(dlg,16,0,0)
        sys.exit(0)
    if '--fields' in sys.argv:
        initial=rpc('state')
        log('defaults',initial['settings'],'voices',initial['voices'])
        feed=root/'empty.ics'
        feed.write_text('BEGIN:VCALENDAR\nVERSION:2.0\nEND:VCALENDAR\n')
        changes=dict(llm_provider='openai',llm_base_url=f'http://127.0.0.1:{port}/v1',
            llm_model='mock-text',llm_summary_model='mock-summary',price_in_per_m=1.2,
            price_out_per_m=3.4,use_llm_cleanup=True,learn_from_edits=False,
            screen_context=True,stt_idle_unload_min=0,mic_device='',meetings_dir=str(root/'Custom'),
            retention_days=7,calendar_ics_url=feed.as_uri(),calendar_prompt_min_before=0,
            read_voice='bm_george',read_speed=1.6,show_bar=False,auto_update=False)
        assert set(initial['settings'])==set(changes)
        for key,bad,part in [('retention_days',0,'at least 1 day'),('price_in_per_m',-1,'below 0'),
                             ('read_speed','','empty'),('read_speed','bad','number')]:
            result=rpc('save_settings',{**changes,key:bad})
            log('rejected',key,bad,result)
            assert not result['ok'] and part in str(result)
            assert rpc('state')['settings']==initial['settings']
        result=rpc('save_settings',{**changes,'stt_threads':33,'bar_position':[.1,.2],
                                    'llm_timeout_s':8,'google_email':'bad','stt_model':'bad'})
        assert result['ok'] and result['settings']==changes,result
        saved=json.loads((root/'settings.json').read_text())
        log('saved',saved)
        assert all(saved[k]==v for k,v in changes.items())
        assert saved['stt_threads']==4 and saved['bar_position']==[] and saved['llm_timeout_s']==4
        assert saved['stt_model']=='nemo-parakeet-tdt-0.6b-v2' and not saved['google_email']
        assert rpc('state')['settings']==changes
        for value,bound in [(.1,.8),(2.5,2.)]:
            r=rpc('save_settings',dict(read_voice='unknown',read_speed=value))
            assert r['settings']['read_voice']=='af_heart' and r['settings']['read_speed']==bound
        log('all editable fields, atomic rejection, read-only fields, voice fallback and bounds passed')
        sys.exit(0)
    if '--settings' in sys.argv:
        sys.path.insert(0,str(Path('target/base').resolve()))
        from yappr.settings_ui import input_devices
        assert rpc('microphones')==input_devices(),(rpc('microphones'),input_devices())
        log('MME',input_devices(),'version',rpc('state')['version'])
        assert rpc('set_start_with_windows',True) and rpc('state')['start_with_windows']
        assert Path(env['YAPPR_RUN_FILE']).read_text().strip('"')==str(exe.parents[2]/'yappr.exe')
        assert not rpc('set_start_with_windows',False) and not rpc('state')['start_with_windows']
        for enabled in (False,True):
            assert rpc('save_settings',dict(auto_update=enabled,mic_device=input_devices()[0],show_bar=enabled))['ok']
            s=rpc('state')['settings']
            assert s['auto_update']==enabled and s['show_bar']==enabled and s['mic_device']==input_devices()[0]
        rpc('check_updates')
        wait(lambda:'Updates are off' in (root/'yappr.log').read_text())
        log('startup launcher toggle, auto_update, mic, bar, check now off passed')
        sys.exit(0)
    if '--errors' in sys.argv:
        js("window.dispatchEvent(new ErrorEvent('error',{message:'probe-failure'+'x'.repeat(550)}));Promise.reject('probe-rejection');true")
        def errors():
            return [x.split('window page: ')[1] for x in (root/'yappr.log').read_text().splitlines() if 'window page: probe-' in x]
        wait(lambda:len(errors())>=2)
        assert sorted(map(len,errors()))==[15,500]
        shutil.copy(root/'yappr.log',out/'errors.log')
        js("go('missing');true")
        wait(lambda:js("$('#main').innerText.includes('Try again')"))
        log('render error',js("$('#main').innerText"))
        js("window.elapsed=0;window.t0=performance.now();toast('Probe');window.obs=new MutationObserver(()=>{if(!$('#toast').classList.contains('on')){elapsed=performance.now()-t0;obs.disconnect()}});obs.observe($('#toast'),{attributes:true});true")
        log('toast ms',wait(lambda:js('window.elapsed')))
        sys.exit(0)
    if '--ui' in sys.argv:
        def go(page):
            js(f"window.pageDone=false;go('{page}').then(()=>window.pageDone=true);true")
            wait(lambda:js('window.pageDone'))
        def switch(selector,provider):
            js(f"window.old=$('{selector}');old.value='{provider}';old.dispatchEvent(new Event('change'));true")
            wait(lambda:js(f"!!$('{selector}') && old!==$('{selector}')"))
            s=rpc('state')['settings']
            vals=[s[k] for k in ['llm_model','price_in_per_m','price_out_per_m']]
            log('provider',selector,provider,vals)
            assert vals==rpc('state')['provider_defaults'][provider]
        js("$('#skip1').click();true")
        wait(lambda:js("!!$('#wprov')"))
        switch('#wprov','claude')
        assert js("!$('#wurl') && $('#wkey').type==='password'")
        switch('#wprov','openai')
        assert js("!!$('#wurl')")
        js("$('#skip2').click();true")
        wait(lambda:js("!!$('#done')"))
        js("$('#done').click();true")
        wait(lambda:js("$('#welcome').hidden"))
        go('settings')
        switch('#prov','claude')
        assert js("!document.querySelector('[data-k=llm_base_url]')")
        switch('#prov','openai')
        assert js("!!document.querySelector('[data-k=llm_base_url]') && !$('.adv').open")
        log('key fields',js("[$('#key').type,$('#key').placeholder,$('#key').autocomplete]"))
        log('test',js("$('#key').value='dummy';$('#test').click();$('#testrow .msg').innerText"))
        wait(lambda:js("!$('#test').disabled"))
        log('reply',js("$('#testrow .msg').innerText"))
        js("$('.adv').open=true;true")
        snap('advanced')
        go('today')
        js("$('#mt').click();true")
        wait(lambda:js("document.body.innerText.includes('Taking notes now')"))
        snap('active')
        started=time.monotonic()
        wait(lambda:time.monotonic()-started>sf.info(root/'mic.wav').duration+.3)
        js("$('#mt').click();true")
        wait(lambda:next(iter(notes.glob('*/summary.md')),None))
        go('notes')
        wait(lambda:js("!!$('#tr')"))
        log('collapsed',js("[$('#tr').open,$('#tr pre').innerText,$('.box').getAttribute('aria-label')]"))
        js("$('#tr').open=true;true")
        wait(lambda:js("$('#tr pre').innerText.includes('report')"))
        snap('expanded')
        log('rewrite',js("$('#resum').click();$('#resum').innerText"))
        wait(lambda:js("$('#toast').innerText==='Summary updated'"))
        log('updated',js("$('#toast').innerText"))
        shutil.copy(root/'llm.jsonl',out/'ui.jsonl')
        sys.exit(0)
    if '--memory' in sys.argv:
        pid=psutil.Process(proc.pid)
        kernel=c.windll.kernel32
        kernel.OpenThread.restype=w.HANDLE
        def priorities():
            levels={}
            for thread in pid.threads():
                handle=w.HANDLE(kernel.OpenThread(0x0040,False,thread.id))
                if handle:
                    try:levels[thread.id]=kernel.GetThreadPriority(handle)
                    finally:kernel.CloseHandle(handle)
            return levels
        wait(lambda:'voice model loaded' in (root/'yappr.log').read_text())
        log('host thread priorities',priorities())
        assert 2 in priorities().values()
        initial=pid.memory_info().private
        log('before meeting private bytes',initial)
        assert rpc('save_settings',{'stt_idle_unload_min':0.01})['ok']
        rpc('toggle_meeting')
        wait(lambda:rpc('state')['meeting_active'])
        wait(lambda:pid.memory_info().private>initial+400_000_000,60)
        loaded=time.monotonic()
        wait(lambda:time.monotonic()-loaded>17)
        pinned=pid.memory_info().private
        assert pinned>initial+400_000_000
        log('after STT idle sweep during meeting private bytes',pinned)
        rpc('toggle_meeting')
        classes=set()
        def finished():
            classes.add(pid.nice())
            return next(iter(notes.glob('*/summary.md')),None)
        wait(finished,90)
        log('meeting priority classes',sorted(classes),'after',pid.nice())
        wait(lambda:pid.memory_info().private<pinned-300_000_000,45)
        log('after idle unload private bytes',pid.memory_info().private)
        sys.exit(0)
    if '--fast' in sys.argv:
        wait(lambda:'voice model loaded' in (root/'yappr.log').read_text())
        duration=sample(2.0)
        settings=json.loads((root/'settings.json').read_text())
        log('persisted',settings['read_voice'],settings['read_speed'])
        assert settings['read_speed']==2.0
        assert rpc('save_settings',{'stt_idle_unload_min':0.01})['ok']
        rpc('toggle_meeting')
        wait(lambda:rpc('state')['meeting_active'])
        time.sleep(max(19,duration+1))
        pid=psutil.Process(proc.pid)
        log('meeting pinned private bytes',pid.memory_info().private)
        rpc('toggle_meeting')
        priorities=set()
        def ready():
            priorities.add(pid.nice())
            return next(iter(notes.glob('*/summary.md')),None)
        folder=wait(ready).parent
        transcript=(folder/'transcript.md').read_text()
        log('priority classes',sorted(priorities),'after',pid.nice())
        log('sample 2x',transcript)
        assert not (folder/'audio').exists()
        shutil.copy(folder/'transcript.md',out/'fast.md')
        time.sleep(17)
        log('after idle private bytes',pid.memory_info().private)
        shutil.copy(root/'yappr.log',out/'fast.log')
        sys.exit(0)
    if any(flag in sys.argv for flag in ('--keys','--read','--during','--learn','--button','--extended')):
        def clear_modifiers():
            return not any(u.GetAsyncKeyState(k)&0x8000 for k in (91,92,160,161,162,163,164,165))
        wait(clear_modifiers,15)
        def focused():
            if u.GetForegroundWindow()!=h:
                u.ShowWindow(h,9)
                u.keybd_event(164,0,0,0)
                u.keybd_event(164,0,2,0)
                u.SetForegroundWindow(h)
            return u.GetForegroundWindow()==h
        def chord(hold,hands=False):
            wait(focused,10)
            assert js("$('#try').focus();document.activeElement.id")=='try'
            wait(focused,5)
            u.keybd_event(91,0,0,0)
            u.keybd_event(164,0,0,0)
            try:
                if hands:
                    assert u.GetForegroundWindow()==h
                    u.keybd_event(32,0,0,0);u.keybd_event(32,0,2,0)
                if '--app5' in sys.argv and hold>2:
                    time.sleep(.5)
                    for n in range(4):
                        frame('listening'+str(n))
                        time.sleep(.12)
                    hold-=.98
                time.sleep(hold)
            finally:
                u.keybd_event(164,0,2,0);u.keybd_event(91,0,2,0)
        if '--mic-long' in sys.argv:
            original=clipboard()
            mic=root/'mic.wav'
            speech,sr=sf.read(mic)
            track=np.zeros(18*sr)
            for offset in (1,6,12):
                track[offset*sr:offset*sr+len(speech)]=speech
            sf.write(mic,track,sr)
            with mic.open('r+b') as wav:
                wav.truncate(44+16*sr*2)
            chord(16.7)
            wait(lambda:rpc('dictations'),30)
            record=rpc('dictations')[0]
            time.sleep(1.3)
            assert clipboard()==original and record['pasted']
            text=js("$('#try').value").lower()
            log('F3 real STT pasted report count',text.count('report'))
            assert text.count('report')==3 and 'microphone stopped' in (root/'yappr.log').read_text()
            sys.exit(0)
        if '--fixes1' in sys.argv:
            original=clipboard()
            folder=notes/'sample'
            folder.mkdir(parents=True)
            (folder/'transcript.md').write_text('# Call\n\nFixture\n\n[00:00] **Me:** Please send the report.')
            js("window.pywebview.api.call('resummarize',['sample']).then(()=>window.done=true);true")
            wait(lambda:(root/'llm.jsonl').exists())
            chord(.65)
            time.sleep(.45)
            live='hotkey start' in (root/'yappr.log').read_text() and not (folder/'summary.md').exists()
            wait(lambda:(folder/'summary.md').exists())
            wait(lambda:len(rpc('dictations'))==1)
            log('F1 dictation started before AI returned',live)
            time.sleep(1.3)
            assert clipboard()==original
            mic=root/'mic.wav'
            with mic.open('r+b') as wav:
                wav.truncate(16044)
            chord(1.1)
            time.sleep(1.6)
            records=rpc('dictations')
            saved=len(records)==2 and records[0]['pasted'] and 'Recovered' in js("$('#try').value")
            log('F3 truncated WAV retained and pasted',saved,'records',len(records))
            assert clipboard()==original
            settings=root/'settings.json'
            before=settings.read_bytes()
            settings.chmod(0o444)
            try:
                wait(focused)
                for code in [162,164,221,-221,-164,-162]:
                    u.keybd_event(abs(code),0,2 if code<0 else 0,0)
                    time.sleep(.04)
                time.sleep(.6)
                alive=proc.poll() is None
                log('F2 read-only speed survived',alive)
                assert alive and settings.read_bytes()==before and 'save failed' in (root/'yappr.log').read_text()
            finally:
                settings.chmod(0o666)
            assert rpc('state') and live and saved
            sys.exit(0)
        if '--queue' in sys.argv:
            assert rpc('save_settings',dict(use_llm_cleanup=True))['ok']
            original=clipboard()
            js("window.sizes=[];$('#try').addEventListener('input',e=>sizes.push(e.target.value.length));true")
            speech,sr=sf.read(root/'mic.wav')
            sf.write(root/'mic.wav',np.tile(speech,4),sr)
            chord(len(speech)*4/sr+.4)
            wait(lambda:(root/'llm.jsonl').exists(),8)
            assert not rpc('last_dictation')
            sf.write(root/'mic.wav',speech,sr)
            chord(2.8)
            wait(lambda:len(rpc('dictations'))==2,14)
            first,second=reversed(rpc('dictations'))
            assert len(first['text'])>len(second['text']) and first['pasted'] and second['pasted']
            log('paste event lengths',js('sizes'),'expected',len(first['text']),len(first['text']+second['text']))
            wait(lambda:js("$('#try').value")==first['text']+second['text'],4)
            time.sleep(1.3)
            assert clipboard()==original
            log('queued in order, original clipboard restored',first['text'],second['text'])
            assert 'hotkey start (recording=False, pending=1)' in (root/'yappr.log').read_text()
            sys.exit(0)
        if '--chunks' in sys.argv:
            rpc('toggle_meeting')
            folder=wait(lambda:next((x.parent for x in notes.glob('*/state.json')),None))
            files=[folder/'audio'/(k+'_0000.flac') for k in ['mic','sys']]
            def complete():
                try:return all(sf.info(f).frames==4800000 for f in files)
                except (RuntimeError,OSError):return False
            wait(complete,35)
            for f in files:
                info=sf.info(f)
                log('closed during capture',f.name,info.frames,info.samplerate,info.channels,info.subtype)
                assert info.channels==1 and info.samplerate==16000 and info.subtype=='PCM_16'
            assert rpc('state')['meeting_active']
            log('host priority during transcription',psutil.Process(proc.pid).nice())
            chord(3.0)
            if 'hotkey start' not in (root/'yappr.log').read_text():
                log('missed chord, retrying during active recording')
                chord(3.0)
            wait(lambda:rpc('last_dictation'),15)
            log('dictated while recording',rpc('last_dictation')['text'])
            wait(lambda:not any(f.exists() for f in files),110)
            state=json.loads((folder/'state.json').read_text())
            log('active',rpc('state')['meeting_active'],'chunks_done',state['chunks_done'],'failed',state['failed_chunks'],'both FLAC files removed')
            assert state['chunks_done']>=1 and not state['failed_chunks'] and rpc('state')['meeting_active']
            rpc('toggle_meeting')
            wait(lambda:(folder/'summary.md').exists(),90)
            shutil.copy(folder/'transcript.md',out/'fixture-chunk-transcript.md')
            sys.exit(0)
        if '--extras' in sys.argv:
            wait(focused)
            assert js("$('#try').focus();$('#try').value='';window.codes=[];document.addEventListener('keydown',e=>{if([135,232].includes(e.keyCode))codes.push(e.keyCode)});true")
            original=clipboard()
            try:
                for key in [91,164]:u.keybd_event(key,0,0,0)
                time.sleep(.6)
                assert u.GetForegroundWindow()==h
                u.keybd_event(135,0,0,0)
            finally:
                for key in [135,164,91]:u.keybd_event(key,0,2,0)
            wait(lambda:'hotkey cancel' in (root/'yappr.log').read_text(),6)
            log('cancel mask and F24 received by WebView',js('codes'),'focus retained',u.GetForegroundWindow()==h)
            assert not rpc('last_dictation') and clipboard()==original and js("!$('#try').value")
            assert rpc('save_settings',dict(screen_context=True,learn_from_edits=False))['ok']
            assert js("$('#try').value='ConfidentialExampleSpelling';$('#try').select();true")
            marker=u.RegisterClipboardFormatW('ExcludeClipboardContentFromMonitorProcessing')
            chord(3)
            end=time.monotonic()+8
            while time.monotonic()<end and not u.IsClipboardFormatAvailable(marker):time.sleep(.003)
            log('privacy marker seen during paste',bool(u.IsClipboardFormatAvailable(marker)))
            wait(lambda:rpc('last_dictation'),5)
            wait(lambda:clipboard()==original)
            log('after screen opt-in',js("$('#try').value"))
            assert js("$('#try').value==='Please send the report today.'")
            js("$('#try').value='Please send the Reporte today.';true")
            time.sleep(4)
            assert not rpc('state')['dictionary']
            assert all(b'ConfidentialExampleSpelling' not in f.read_bytes() for f in root.iterdir() if f.is_file())
            log('no learned word with learning off, screen sentinel absent from profile files')
            sys.exit(0)
        if '--extended' in sys.argv:
            audio,sr=sf.read(root/'mic.wav')
            other,rate=sf.read('target/extra.wav')
            extra=np.interp(np.arange(0,len(other),rate/sr),np.arange(len(other)),other)
            sf.write(root/'mic.wav',np.concatenate([audio,np.zeros(7*sr),extra]),sr)
            assert rpc('save_settings',{'use_llm_cleanup':True})['ok']
            assert rpc('add_word','Reportly','report')
            chord(max(17.,sf.info(root/'mic.wav').duration+.2))
            row=wait(lambda:rpc('last_dictation'))
            log('extended dictation',row)
            wait(lambda:js("$('#try').value.toLowerCase().includes('report') && $('#try').value.toLowerCase().includes('friday')"),10)
            assert (root/'llm.jsonl').is_file()
            requests=[json.loads(line) for line in (root/'llm.jsonl').read_text().splitlines()]
            log('cleanup requests',requests)
            assert len(requests)==1 and requests[0]['max_tokens']==256
            assert 'Reportly' in requests[0]['user_text'] and requests[0]['fixture_spelling']
            sys.exit(0)
        if '--button' in sys.argv or '--learn' in sys.argv:
            def click_button():
                bar=u.FindWindowW('YapprBar',None)
                pid=w.DWORD()
                u.GetWindowThreadProcessId(bar,c.byref(pid))
                if pid.value!=proc.pid:
                    raise RuntimeError('bar not owned by this trial')
                r=w.RECT()
                assert u.GetWindowRect(bar,c.byref(r))
                old=w.POINT()
                assert u.GetCursorPos(c.byref(old))
                try:
                    assert u.SetCursorPos(r.right-30,(r.top+r.bottom)//2)
                    assert u.PostMessageW(bar,0x201,1,0)
                    assert u.PostMessageW(bar,0x202,0,0)
                    wait(lambda:('hotkey stop' in (root/'yappr.log').read_text()
                                  if '--button' in sys.argv else not rpc('state')['dictionary']),4)
                finally:
                    u.SetCursorPos(old.x,old.y)
            if '--button' in sys.argv:
                chord(.15,True)
                began=time.monotonic()
                wait(lambda:time.monotonic()-began>sf.info(root/'mic.wav').duration)
                click_button()
                wait(lambda:js("$('#try').value==='Please send the report today.'"),8)
                log('bar Stop ended hands-free and pasted once')
            else:
                if '--native' in sys.argv:
                    if '--hidden' in sys.argv:
                        choose('Hide the bar')
                        wait(lambda:not bars())
                    # A disposable, public Win32 edit control with a real UIA provider.
                    code = '''
import ctypes as c
from ctypes import wintypes as w
u=c.windll.user32
edit=u.CreateWindowExW(0,'EDIT','',0x10cf0084,40,40,540,190,None,None,None,None)
assert edit
u.SetForegroundWindow(edit)
u.SetFocus(edit)
print(edit,flush=True)
msg=w.MSG()
while u.GetMessageW(c.byref(msg),None,0,0)>0:
    u.TranslateMessage(c.byref(msg))
    u.DispatchMessageW(c.byref(msg))
'''
                    editor=subprocess.Popen([sys.executable,'-c',code],stdout=subprocess.PIPE)
                    edit=int(editor.stdout.readline())
                    try:
                        u.keybd_event(164,0,0,0)
                        u.keybd_event(164,0,2,0)
                        u.SetForegroundWindow(edit)
                        wait(lambda:u.GetForegroundWindow()==edit,5)
                        try:
                            u.keybd_event(91,0,0,0)
                            u.keybd_event(164,0,0,0)
                            started=time.monotonic()
                            wait(lambda:time.monotonic()-started>2.8,6)
                        finally:
                            u.keybd_event(164,0,2,0)
                            u.keybd_event(91,0,2,0)
                        def content():
                            value=c.create_unicode_buffer(128)
                            u.SendMessageW(edit,13,128,value)
                            return value.value
                        wait(lambda:content()=='Please send the report today.',8)
                        began=time.monotonic()
                        wait(lambda:time.monotonic()-began>2.2)
                        assert u.GetForegroundWindow()==edit
                        assert u.SendMessageW(edit,12,0,'Please send the Reporte today.')
                        words=wait(lambda:rpc('state')['dictionary'],10)
                        assert 'Reporte' in str(words)
                        log('native edit learned',words)
                        if '--hidden' in sys.argv:
                            wait(lambda:'notification:' in (root/'yappr.log').read_text())
                            assert not bars()
                            sys.exit(0)
                        if '--app5' in sys.argv:
                            frame('learned')
                        if '--again' in sys.argv:
                            assert u.SendMessageW(edit,12,0,'')
                            assert u.GetForegroundWindow()==edit
                            try:
                                u.keybd_event(91,0,0,0)
                                u.keybd_event(164,0,0,0)
                                time.sleep(2.8)
                            finally:
                                u.keybd_event(164,0,2,0)
                                u.keybd_event(91,0,2,0)
                            wait(lambda:content()=='Please send the Reporte today.',8)
                            log('next native dictation',content())
                            sys.exit(0)
                        click_button()
                        if '--app5' in sys.argv:frame('undone')
                        assert 'Reporte' not in (root/'yappr.log').read_text()
                        log('Undo removed correction without logging edited text')
                    finally:
                        editor.terminate()
                        editor.wait(timeout=10)
                    sys.exit(0)
                chord(2.9)
                wait(lambda:js("$('#try').value==='Please send the report today.'"))
                began=time.monotonic()
                wait(lambda:time.monotonic()-began>2.2)
                wait(focused,5)
                js("$('#try').value='Please send the Reporte today.';$('#try').dispatchEvent(new Event('input',{bubbles:true}));true")
                words=wait(lambda:rpc('state')['dictionary'],10)
                log('learned correction',words)
                assert 'Reporte' in str(words)
                click_button()
                assert 'Reporte' not in (root/'yappr.log').read_text()
                log('Undo removed correction without logging edited text')
            sys.exit(0)
        if '--focus' in sys.argv:
            wait(focused)
            original=clipboard()
            assert js("$('#try').focus();$('#try').value='';true")
            wait(lambda:'voice model loaded' in (root/'yappr.log').read_text())
            wait(focused)
            # Release Win but keep Alt down, which stops recording while
            # deliberately holding the paste queue behind a modifier.
            try:
                u.keybd_event(91,0,0,0)
                u.keybd_event(164,0,0,0)
                time.sleep(2.8)
                u.keybd_event(91,0,2,0)
                wait(lambda:'hotkey stop' in (root/'yappr.log').read_text(),3)
                for n in range(4):
                    time.sleep(.26)
                    frame('processing'+str(n))
                assert u.GetForegroundWindow()==h
                edit=u.CreateWindowExW(0,'EDIT','',0x10cf0084,40,40,540,190,None,None,None,None)
                assert edit
                u.SetForegroundWindow(edit)
                assert u.GetForegroundWindow()==edit
            finally:
                u.keybd_event(164,0,2,0)
                u.keybd_event(91,0,2,0)
            try:
                skipped_start=time.monotonic()
                time.sleep(.6)
                frame('skipped')
                assert u.GetWindowTextLengthW(edit)==0 and clipboard()==original
                assert js("$('#try').value")==''
                rec=wait(lambda:rpc('dictations'),6)[0]
                log('after focus moved',rec,'both fields empty, clipboard unchanged')
                assert rec['pasted'] is False
                for when,name in [(4.4,'skipped-late'),(5.7,'skipped-expired')]:
                    time.sleep(max(0,when-(time.monotonic()-skipped_start)))
                    frame(name)
                    log(name,'seconds from modifier release',round(time.monotonic()-skipped_start,3))
                assert rpc('last_dictation')['text']==rec['text']
                def delivered():
                    message=w.MSG()
                    while u.PeekMessageW(c.byref(message),edit,0,0,1):
                        u.TranslateMessage(c.byref(message))
                        u.DispatchMessageW(c.byref(message))
                    return u.GetWindowTextLengthW(edit)>0
                assert u.GetForegroundWindow()==edit
                try:
                    for key in [164,160,90]:u.keybd_event(key,0,0,0)
                finally:
                    for key in [90,160,164]:u.keybd_event(key,0,2,0)
                wait(delivered,5)
                buf=c.create_unicode_buffer(1024)
                u.GetWindowTextW(edit,buf,len(buf))
                assert buf.value==rec['text']
                wait(lambda:clipboard()==original)
                u.SetWindowTextW(edit,'')
                choose('Paste last dictation')
                wait(delivered,5)
                u.GetWindowTextW(edit,buf,len(buf))
                assert buf.value==rec['text']
                wait(lambda:clipboard()==original)
                for button in ['skip1','skip2','done']:
                    wait(lambda:js(f"!!$('#{button}')"))
                    js(f"$('#{button}').click();true")
                wait(lambda:js("$('#welcome').hidden"))
                js("go('notes',{mode:'dictations'});true")
                wait(lambda:js("!!$('#said')"))
                assert js("$('#said').innerText")==rec['text']
                assert js("document.body.innerText.includes('Alt+Shift+Z')")
                snap('unpasted')
                log('skipped row matched shortcut, tray and Notes',rec['text'])
            finally:
                u.DestroyWindow(edit)
            sys.exit(0)
        if '--signals' in sys.argv:
            def shortcut(*keys):
                wait(focused,5)
                try:
                    for k in keys:u.keybd_event(k,0,0,0)
                finally:
                    for k in reversed(keys):u.keybd_event(k,0,2,0)
                time.sleep(.45)
            original=clipboard()
            wait(focused)
            assert js("$('#try').focus();$('#try').value='';true")
            shortcut(164,160,90)
            frame('nothing')
            time.sleep(2)
            shortcut(162,164,88)
            time.sleep(.95)
            frame('highlight')
            time.sleep(2)
            sound=(root/'mic.wav').read_bytes()
            sf.write(root/'mic.wav',np.zeros(32000),16000)
            chord(1.1)
            time.sleep(.6)
            frame('silence')
            assert not rpc('last_dictation') and not js("$('#try').value")
            (root/'mic.wav').write_bytes(sound)
            time.sleep(2)
            chord(.15,True)
            shortcut(162,164,88)
            frame('refused-dictation')
            time.sleep(2.4)
            chord(.1)
            wait(lambda:rpc('last_dictation'))
            wait(lambda:clipboard()==original)
            time.sleep(2)
            rpc('toggle_meeting')
            wait(lambda:rpc('state')['meeting_active'])
            for n in range(5):
                time.sleep(.29)
                frame('meeting'+str(n))
            shortcut(162,164,88)
            frame('refused-meeting')
            time.sleep(2.2)
            rpc('toggle_meeting')
            wait(lambda:not rpc('state')['meeting_active'])
            frame('finish')
            summary=wait(lambda:next(iter(notes.glob('*/summary.md')),None),90)
            time.sleep(.3)
            frame('ready')
            shutil.copy(summary,out/'fixture-summary.md')
            assert '_No AI key set, so there' in summary.read_text(encoding='utf8')
            assert not (root/'llm.jsonl').exists()
            log('silent input left practice and history empty, recording and meeting read refused, no AI requests')
            sys.exit(0)
        if '--during' in sys.argv:
            rpc('toggle_meeting')
            wait(lambda:rpc('state')['meeting_active'])
            chord(3.0)
            wait(lambda:rpc('last_dictation'))
            assert rpc('state')['meeting_active']
            if '--measure' in sys.argv:
                log('practice box matched',js("$('#try').value==='Please send the report today.'"))
                rpc('toggle_meeting')
                wait(lambda:next(iter(notes.glob('*/summary.md')),None),180)
                sys.exit(0)
            log("practice focus",u.GetForegroundWindow()==h,"length",js("$('#try').value.length"))
            wait(lambda:js("$('#try').value==='Please send the report today.'"),5)
            log('practice paste during meeting',rpc('last_dictation'))
            rpc('toggle_meeting')
            wait(lambda:next(iter(notes.glob('*/summary.md')),None))
            shutil.copy(root/'yappr.log',out/'during.log')
            shutil.copy(root/'history.jsonl',out/'during.jsonl')
            shutil.copy(next(iter(notes.glob('*/transcript.md'))),out/'during.md')
            js("$('#skip1').click();true")
            wait(lambda:js("!!$('#skip2')"))
            js("$('#skip2').click();true")
            wait(lambda:js("!!$('#done')"))
            js("$('#done').click();true")
            wait(lambda:js("$('#welcome').hidden"))
            js("go('today');true")
            wait(lambda:js("$('#main').innerText.includes('report')"))
            snap('both')
            js("go('notes');true")
            wait(lambda:js("!!document.querySelector('[data-mode=dictations]')"))
            js("document.querySelector('[data-mode=dictations]').click();true")
            wait(lambda:js("!!$('#said')"))
            snap('said')
            sys.exit(0)
        if '--read' in sys.argv:
            wait(lambda:'voice model loaded' in (root/'yappr.log').read_text())
            def key(k):
                wait(focused,5)
                for code in [162,164,k,-k,-164,-162]:
                    u.keybd_event(abs(code),0,2 if code<0 else 0,0)
                    time.sleep(.035)
            def logged(term):
                return term in (root/'yappr.log').read_text(encoding='utf8')
            wait(focused,10)
            assert js("$('#try').value='Please send the report today. Read the next chapter carefully. '.repeat(12);$('#try').select();document.activeElement.id")=='try'
            if '--long' in sys.argv:
                assert rpc('save_settings',dict(read_speed=2.))['ok']
            before=clipboard()
            log('selection cpu before',psutil.cpu_percent(interval=.5),'available MiB',psutil.virtual_memory().available//1048576)
            assert js("$('#try').focus();$('#try').select();$('#try').selectionEnd-$('#try').selectionStart")==756
            if '--fallback-copy' in sys.argv:
                js("window.copyCodes=[];document.addEventListener('keydown',e=>{if(e.ctrlKey&&[45,67].includes(e.keyCode)){copyCodes.push([e.keyCode,performance.now()]);if(e.keyCode===45)e.preventDefault()}},true);true")
            key(88)
            wait(lambda:logged('chars selected'),12)
            assert logged('756 chars selected') or logged('755 chars selected')
            assert before==clipboard()
            log('clipboard restored',True,'text present',before is not None)
            if '--fallback-copy' in sys.argv:
                events=js('copyCodes')
                log('WebView copy keys and timestamps',events)
                assert [e[0] for e in events]==[45,67]
                assert events[1][1]-events[0][1]>=180
                sys.exit(0)
            if '--long' in sys.argv:
                wait(lambda:logged('read finished at 2.0x'),180)
                log('selection cpu during',psutil.cpu_percent(),'available MiB',psutil.virtual_memory().available//1048576)
                assert not (root/'llm.jsonl').exists()
                assert 'Read the next chapter' not in (root/'yappr.log').read_text()
                sys.exit(0)
            key(80)
            wait(lambda:logged('hotkey read_pause'),4)
            key(221)
            wait(lambda:rpc('state')['settings']['read_speed']==1.4)
            key(80)
            wait(lambda:(root/'yappr.log').read_text().count('hotkey read_pause')>=2,4)
            chord(2.8)
            wait(lambda:logged('read stopped') and logged('dictation '))
            log('dictation interrupt',logged('read stopped'),'speed',rpc('state')['settings']['read_speed'])
            shutil.copy(root/'yappr.log',out/'selection.log')
            sys.exit(0)
        wait(focused,10)
        assert js("$('#try').focus();$('#try').value='';document.activeElement.id")=='try'
        for k in 'yappr test':
            assert u.GetForegroundWindow()==h
            u.keybd_event(ord(k.upper()),0,0,0)
            u.keybd_event(ord(k.upper()),0,2,0)
        wait(lambda:js("$('#try').value.toLowerCase()==='yappr test'"),5)
        assert js("$('#try').value='';true")
        assert 'hook reinstalled' not in (root/'yappr.log').read_text()
        log('normal typing exactly once, no hook replacement')
        chord(.075)
        wait(lambda:'hotkey cancel' in (root/'yappr.log').read_text(),5)
        assert rpc('last_dictation') is None
        log('tap cancelled')
        original=clipboard()
        chord(2.7)
        released=time.monotonic()
        if '--app5' in sys.argv:
            for n in range(4):
                time.sleep(.075)
                frame('release'+str(n))
        wait(lambda:js("$('#try').value==='Please send the report today.'"),8)
        log('observed release to exact paste seconds',time.monotonic()-released)
        wait(lambda:rpc('last_dictation'))
        wait(lambda:clipboard()==original,4)
        log('clipboard Unicode restored after paste')
        wait(lambda:js("!$('#next1').disabled"))
        log('practice recognized',js("$('#got').innerText"),'matched',js("$('#try').value==='Please send the report today.'"))
        chord(.15,True)
        began=time.monotonic()
        wait(lambda:time.monotonic()-began>sf.info(root/'mic.wav').duration+.3)
        chord(.1)
        wait(lambda:len(rpc('dictations'))>=2)
        wait(lambda:js("$('#try').value.length>=58"),8)
        matched=js("$('#try').value==='Please send the report today.Please send the report today.'")
        wait(lambda:clipboard()==original,4)
        log('hands-free matched',matched,'length',js("$('#try').value.length"))
        assert matched
        wait(focused,5)
        assert js("$('#try').focus();$('#try').value='';document.activeElement.id")=='try'
        try:
            for code in (164,160,90,-90):
                u.keybd_event(abs(code),0,2 if code<0 else 0,0)
            wait(lambda:'hotkey paste_last' in (root/'yappr.log').read_text(),2)
            assert js("$('#try').value")=='' and clipboard()==original
            log('repaste deferred with Alt and Shift held')
        finally:
            for code in (160,164):
                u.keybd_event(code,0,2,0)
        wait(lambda:js("$('#try').value==='Please send the report today.'"),8)
        wait(lambda:clipboard()==original,4)
        log('re-paste matched')
        if '--app5' in sys.argv:
            assert js("$('#try').focus();$('#try').value='';true")
            choose('Paste last dictation')
            wait(lambda:js("$('#try').value==='Please send the report today.'"),8)
            wait(lambda:clipboard()==original,4)
            log('tray re-paste',js("$('#try').value"),'clipboard restored')
        shutil.copy(root/'yappr.log',out/'keys.log')
        shutil.copy(root/'history.jsonl',out/'keys.jsonl')
        sys.exit(0)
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
    if '--pages' in sys.argv:
        # Check the live WebView and renderer, including all subresource requests.
        assert js("document.title")=='Yappr'
        details=js("[innerWidth,innerHeight,devicePixelRatio,getComputedStyle(document.body).backgroundColor,document.images.length]")
        log('webview',details)
        log('icon',bool(u.SendMessageW(h,0x7f,1,0) or u.SendMessageW(h,0x7f,0,0)))
        flags=['--disable-background-networking','--disable-component-update','--disable-sync',
               '--no-pings','--disable-breakpad','--disable-client-side-phishing-detection']
        children=psutil.Process(proc.pid).children(recursive=True)
        views=[x.cmdline() for x in children if x.name().lower()=='msedgewebview2.exe']
        assert views
        log('browser flags',[(flag,any(flag in v for v in views)) for flag in flags])
        log('CSS media',js('Array.from(document.styleSheets[0].cssRules).filter(r=>r.media).map(r=>r.conditionText)'))
        js("document.querySelector('#skip1').click();true")
        wait(lambda:js("!!document.querySelector('#skip2')"))
        snap('welcome2')
        js("document.querySelector('#skip2').click();true")
        wait(lambda:js("!!document.querySelector('#done')"))
        snap('welcome3')
        js("document.querySelector('#done').click();true")
        wait(lambda:js("document.querySelector('#welcome').hidden"))
    else:
        assert rpc('finish_onboarding')
    assert rpc('state')['onboarded']
    if '--pages' in sys.argv:
        pages=['notes'] if '--history' in sys.argv else ['today','words','settings','notes']
        for page in pages:
            js(f"window.pageDone=false;go('{page}').then(()=>window.pageDone=true);true")
            wait(lambda:js('window.pageDone'))
            snap('empty-'+page)
            assert 'Something went wrong' not in (out/('empty-'+page+'.txt')).read_text(encoding='utf8')
            log('page',page)
            if page=='today':
                assert js("!!$('#hide-setup')")
                js("$('#hide-setup').click();true")
                wait(lambda:rpc('state')['checklist_hidden'] and js("!$('#hide-setup')"))
                assert (root/'.checklist-hidden').is_file()
                log('checklist hidden')
            if page=='words':
                js("$('#ww').value='Ada';$('#wa').value='a da, add a';$('#wf').requestSubmit();true")
                wait(lambda:js("!!document.querySelector('[data-del]')"))
                assert 'Ada' in js("$('#toast').innerText")
                log('added',js("[$('#wl').innerText,$('#ww').value,$('#wa').value,document.activeElement.id]"))
                js("document.querySelector('[data-del]').click();true")
                wait(lambda:js("!document.querySelector('[data-del]')"))
                assert js("$('#toast').innerText")=='Removed'
                log('removed',rpc('state')['dictionary'])
            if page=='settings':
                log('private inputs',js("[$('#key').type,document.querySelector('[data-k=calendar_ics_url]').type]"))
                log('number validation',js("window.days=document.querySelector('[data-k=retention_days]');days.value='';days.dispatchEvent(new Event('change'));days.closest('.set').querySelector('.msg').innerText"))
                log('decline retention',js("window.confirm=msg=>{window.warning=msg;return false};days.value='1';days.dispatchEvent(new Event('change'));[window.warning,days.value]"))
                log('retained',rpc('state')['settings']['retention_days'])
                js("document.querySelector('[data-k=show_bar]').click();true")
                wait(lambda:not rpc('state')['settings']['show_bar'])
                log('hidden',json.loads((root/'settings.json').read_text())['show_bar'])
                js("document.querySelector('[data-k=show_bar]').click();true")
                wait(lambda:rpc('state')['settings']['show_bar'])
                log('visible',json.loads((root/'settings.json').read_text())['show_bar'])
            if page=='notes':
                js("document.querySelector('[data-mode=dictations]').click();true")
                wait(lambda:js("document.body.innerText.includes('No dictations yet')"))
                snap('dictations')

        for bad in ('..',str(root),'bad/subdir'):
            try:rpc('meeting',bad)
            except AssertionError as err:assert 'No such meeting' in str(err)
            else:raise AssertionError('allowed invalid meeting directory')
        log('meeting traversal, absolute and nested IDs refused')
        from datetime import datetime, timezone
        item=dict(ts=datetime.now(timezone.utc).isoformat(),audio_s=2.9,method='rules',
                  pasted=False,raw='Um, synthetic draft.',ready_s=.2,stt_s=.1,text='Synthetic draft.')
        (root/'history.jsonl').write_text(json.dumps(item)+'\n')
        js("go('notes',{mode:'dictations'});true")
        wait(lambda:js("!!$('#said')"),8)
        snap('unpasted')
        assert js("$('#said').innerText")=='Synthetic draft.'
        assert js("document.body.innerText.includes('Alt+Shift+Z')")
        js("document.querySelector('.more').open=true;true")
        raw=js("document.querySelector('.more pre').textContent")
        log('expanded original',raw)
        assert raw=='Um, synthetic draft.'
        # Intercept the DOM copy command so this check cannot overwrite the user's clipboard.
        assert js("document.execCommand=k=>{window.copied=[k,document.activeElement.value];return true};$('#copy').click();copied")==['copy','Synthetic draft.']
        assert js("$('#toast').innerText")=='Copied'
        log('unpasted hint, raw detail, selected copy payload and toast')
        resources=js("performance.getEntriesByType('resource').filter(r=>/^(https?:|wss?:)/.test(r.name)).length")
        assert resources==0
        log('remote page resources',resources)
        sys.exit(0)
    # Exercise recovery independently if the desktop audio device is unavailable.
    fixture='--fixture' in sys.argv
    duration=sf.info(root/'sys.wav').duration if fixture else sample()
    rpc('toggle_meeting')
    wait(lambda:rpc('state')['meeting_active'])
    pending=next(notes.glob('*/state.json')).parent.name
    detail=rpc('meeting',pending)
    assert 'Notes are still being written' in str(detail) and detail['title']==pending[16:]
    log('unfinished notes',detail)
    then=time.monotonic()
    wait(lambda:time.monotonic()-then>duration+1)
    rpc('toggle_meeting')
    row=wait(lambda:next((m for m in rpc('meetings') if m['ready']),None))
    log('notes',rpc('meeting',row['id']))
    folder=notes/row['id']
    assert not (folder/'audio').exists()
    transcript=(folder/'transcript.md').read_text(encoding='utf8').replace('Ctrl','Control')
    log('round trip',transcript)
    # STT may split at a pause and emit another timestamp and speaker label.
    spoken=' '.join(line.split('**Others:** ',1)[1] for line in transcript.splitlines() if '**Others:** ' in line)
    expected="Please send the report today." if fixture else "This is how I'll sound when I read to you. Highlight any text, press Control Alt X, and I'll read it aloud."
    assert expected in spoken.replace('Control-Alt','Control Alt'), spoken
    assert 'fake summary' in (folder/'summary.md').read_text()
    shutil.copytree(folder,out/'meeting',dirs_exist_ok=True)
    state_file=folder/'state.json'
    metadata=json.loads(state_file.read_text())
    metadata['event']={'attendees':[{'name':'Sam','email':'sam@localhost'}],'calendar_link':'https://calendar.google.com/event','meet_link':'https://meet.google.com/abc'}
    state_file.write_text(json.dumps(metadata))
    assert rpc('resummarize',row['id'])
    refreshed=rpc('meeting',row['id'])
    assert refreshed['with']=='Sam' and refreshed['call']==metadata['event']['meet_link']
    shutil.copy(folder/'summary.md',out/'resummarized.md')
    assert not rpc('open_link','https://meet.google.com.example.org/')
    rpc('toggle_meeting')
    wait(lambda:rpc('state')['meeting_active'])
    then=time.monotonic()
    wait(lambda:time.monotonic()-then>duration+1)
    for k in ['mic','sys']:
        x,sr=sf.read('target/speech.wav')
        sf.write(root/(k+'.wav'),np.interp(np.arange(0,len(x),sr/16000),np.arange(len(x)),x),16000)
    stop()
    env['YAPPR_TEST_OPEN_WINDOW']='notes'
    start()
    recovered=wait(lambda:next((p.parent for p in notes.glob('*/state.json') if json.loads(p.read_text()).get('recovered')),None))
    log('recovered',recovered.name,(recovered/'transcript.md').read_text())
    assert ('report' if fixture else 'read it aloud') in (recovered/'transcript.md').read_text().lower()
    shutil.copytree(recovered,out/'recovered',dirs_exist_ok=True,ignore=shutil.ignore_patterns('audio'))
    for page in ['today','words','settings','notes']:
        js(f"window.pageDone=false;go('{page}').then(()=>window.pageDone=true);true")
        wait(lambda:js('window.pageDone'))
        body=js("document.body.innerText.slice(0,160)")
        assert "Something went wrong" not in body
        log(page,body)
        snap(page)
    for name in ['llm.jsonl','yappr.log']:shutil.copy(root/name,out/name)
    log('completed')
finally:
    if (root/'yappr.log').exists():
        for line in (root/'yappr.log').read_text(encoding='utf8',errors='replace').splitlines():
            if any(x in line for x in ('speech preload','read finished','dictation ','hotkey ','voice model loaded','notification:','meeting chunk','microphone stopped','save failed')):log(line)
    if '--app5' in sys.argv:
        for name in ['sessions.txt','hook.txt','tray-add.txt','tray-balloon.txt']:
            if (driver/name).exists():log((driver/name).read_text().strip())
    log('end cpu',psutil.cpu_percent(interval=.5))
    if 'observer' in globals():
        finished.set()
        observer.join()
        from collections import Counter
        log('per-process inet samples',sorted(Counter(samples).items()))
        log('external sockets',sum(x[3]=='external' for x in samples))
    stop()
    llm.terminate()
    llm.wait()
