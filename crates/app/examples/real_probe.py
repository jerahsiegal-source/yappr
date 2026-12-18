"""Run from repo root using the baseline interpreter, with a new YAPPR_DATA_DIR."""
import os, sys, json, subprocess, time, shutil, socket, ctypes as c
import hashlib
from ctypes import wintypes as w
from pathlib import Path
import psutil, numpy as np, soundfile as sf

root=Path(os.environ['YAPPR_DATA_DIR']).resolve()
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
if '--tray' in sys.argv:
    from datetime import datetime, timedelta, timezone
    start_time=datetime.now(timezone.utc)+timedelta(minutes=1)
    feed=root/'calendar.ics'
    feed.write_text('BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:demo\n'
        f'DTSTART:{start_time:%Y%m%dT%H%M%SZ}\nDTEND:{start_time+timedelta(hours=1):%Y%m%dT%H%M%SZ}\n'
        'SUMMARY:Planning fixture\nURL:https://meet.google.com/abc-defg-hij\nEND:VEVENT\nEND:VCALENDAR\n')
    settings=json.loads((root/'settings.json').read_text())
    settings.update(calendar_ics_url=feed.as_uri(),calendar_prompt_min_before=5)
    (root/'settings.json').write_text(json.dumps(settings))
for k in ['mic','sys']:
    x,sr=sf.read('target/speech.wav')
    sf.write(root/(k+'.wav'),np.interp(np.arange(0,len(x),sr/16000),np.arange(len(x)),x),16000)
def wait(f,seconds=90):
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
def snap(name):
    (out/(name+'.txt')).write_text(js('document.body.innerText'),encoding='utf8')
def js(script,retries=5):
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
    result=wait(read)
    if result.get('ok') is False:
        if retries and 'Permission denied' in str(result) and p.name in str(result):
            time.sleep(.3)
            return js(script,retries-1)
        raise RuntimeError(result['value'])
    return result.get('value')
def rpc(name,*args):
    js("window.probe=null;window.pywebview.api.call("+json.dumps(name)+","+json.dumps(args)+").then(v=>window.probe={result:v},e=>window.probe={error:String(e)});true")
    r=wait(lambda:js("window.probe"))
    assert 'error' not in r,r
    return r['result']
def start():
    global proc,h
    if '--baseline' in sys.argv:
        base=Path('target/base').resolve()
        env.update(PYTHONPATH=str(base),APPDATA=str(root),LOCALAPPDATA=str(root),PYTHON_KEYRING_BACKEND='keyring.backends.null.Keyring',YAPPR_ANTHROPIC_API_KEY='fixture-key')
        code="from yappr import settings_ui,config; settings_ui.RUN_KEY=r'Software\\\\YapprApp3Scratch'; config.KEYRING_SERVICE='YapprApp3Scratch'; from yappr.app import main;main()"
        proc=subprocess.Popen([Path(sys.executable).with_name('pythonw.exe'),'-c',code],cwd=base,env=env)
    else:
        proc=subprocess.Popen([exe],env=env)
    def visible():
        return next((hwnd for p in psutil.Process(proc.pid).children() if (hwnd:=window(p.pid))),None)
    h=wait(visible)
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
def sample(speed=1.0):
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
        assert rpc('hear_sample','af_heart',speed)
        wait(lambda:(root/'yappr.log').read_text(encoding='utf8').count('read finished')>count,90)
        time.sleep(.3)
    p.terminate()
    x=np.frombuffer(b''.join(buf),dtype='f').reshape(-1,n).mean(axis=1)
    log('loopback frames',len(x),'rate',sr,'rms',float(np.mean(x*x)**.5))
    assert np.max(abs(x))>.001
    for name in ['mic','sys']:
        sf.write(root/(name+'.wav'),np.interp(np.arange(0,len(x),sr/16000),np.arange(len(x)),x),16000)
    return len(x)/sr
llm=subprocess.Popen([sys.executable,'tools/fake_llm.py',str(port),root/'llm.jsonl'])
try:
    log("trial",sys.argv[1:],time.strftime("%H:%M:%S"),"cpu",psutil.cpu_percent(interval=.5),"available MiB",psutil.virtual_memory().available//1048576)
    if '--baseline' not in sys.argv:log("binary sha256",hashlib.sha256(exe.read_bytes()).hexdigest())
    start()
    log('welcome',wait(lambda:js("document.querySelector('#welcome').innerText.slice(0,160)")))
    snap('welcome')
    if '--tray' in sys.argv:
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
        wait(lambda:len(bars())==2)
        (_,bar),(_,prompt)=bars()
        assert u.GetWindowLongW(prompt,-20)&0x08000000
        assert u.GetWindowLongW(bar,-20)&0x08000000
        assert rpc('today')['next_meeting']['title']=='Planning fixture'
        dpi=u.GetDpiForWindow(prompt)
        assert u.PostMessageW(prompt,0x202,0,(84*dpi//96<<16)+(110*dpi//96))
        wait(lambda:rpc('state')['meeting_active'] and len(bars())==1)
        state=json.loads(next(notes.glob('*/state.json')).read_text())
        assert state['title']=='Planning fixture',state.keys()
        log('calendar prompt accepted, named meeting, noactivate and dismissal passed')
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
    if '--settings' in sys.argv:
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
        time.sleep(3)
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
    if any(flag in sys.argv for flag in ('--keys','--read','--during')):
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
            assert focused()
            u.keybd_event(91,0,0,0)
            u.keybd_event(164,0,0,0)
            try:
                if hands:
                    assert u.GetForegroundWindow()==h
                    u.keybd_event(32,0,0,0);u.keybd_event(32,0,2,0)
                time.sleep(hold)
            finally:
                u.keybd_event(164,0,2,0);u.keybd_event(91,0,2,0)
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
            def key(k):
                assert focused()
                for code in [162,164,k,-k,-164,-162]:
                    u.keybd_event(abs(code),0,2 if code<0 else 0,0)
                    time.sleep(.035)
            def logged(term):
                return term in (root/'yappr.log').read_text(encoding='utf8')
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
            wait(focused,10)
            assert js("$('#try').value='Please send the report today. Read the next chapter carefully. '.repeat(12);$('#try').select();document.activeElement.id")=='try'
            before=clipboard()
            key(88)
            wait(lambda:logged('chars selected'))
            assert logged('756 chars selected') or logged('755 chars selected')
            log('clipboard restored',before==clipboard())
            key(80)
            time.sleep(.7)
            key(221)
            wait(lambda:rpc('state')['settings']['read_speed']==1.4)
            key(80)
            time.sleep(.6)
            chord(2.8)
            wait(lambda:logged('read stopped') and logged('dictation '))
            log('dictation interrupt',logged('read stopped'),'speed',rpc('state')['settings']['read_speed'])
            shutil.copy(root/'yappr.log',out/'selection.log')
            sys.exit(0)
        chord(.075)
        time.sleep(.5)
        assert rpc('last_dictation') is None
        log('tap cancelled')
        chord(2.7)
        wait(lambda:rpc('last_dictation'))
        wait(lambda:js("!$('#next1').disabled"))
        log('practice recognized',js("$('#got').innerText"),'matched',js("$('#try').value==='Please send the report today.'"))
        chord(.15,True)
        time.sleep(2.7)
        chord(.1)
        wait(lambda:len(rpc('dictations'))>=2)
        time.sleep(1.3)
        matched=js("$('#try').value==='Please send the report today.Please send the report today.'")
        log('hands-free matched',matched,'length',js("$('#try').value.length"))
        assert matched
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
        for page in ['today','words','settings','notes']:
            js(f"window.pageDone=false;go('{page}').then(()=>window.pageDone=true);true")
            wait(lambda:js('window.pageDone'))
            snap('empty-'+page)
            assert 'Something went wrong' not in (out/('empty-'+page+'.txt')).read_text(encoding='utf8')
            log('page',page)
            if page=='words':
                js("$('#ww').value='Ada';$('#wa').value='a da, add a';$('#wf').requestSubmit();true")
                wait(lambda:js("!!document.querySelector('[data-del]')"))
                log('added',js("[$('#wl').innerText,$('#ww').value,$('#wa').value,document.activeElement.id]"))
                js("document.querySelector('[data-del]').click();true")
                wait(lambda:js("!document.querySelector('[data-del]')"))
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

        sys.exit(0)
    # Exercise recovery independently if the desktop audio device is unavailable.
    fixture='--fixture' in sys.argv
    duration=sf.info(root/'sys.wav').duration if fixture else sample()
    rpc('toggle_meeting')
    wait(lambda:rpc('state')['meeting_active'])
    time.sleep(duration+1)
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
    time.sleep(duration+1)
    for k in ['mic','sys']:
        x,sr=sf.read('target/speech.wav')
        sf.write(root/(k+'.wav'),np.interp(np.arange(0,len(x),sr/16000),np.arange(len(x)),x),16000)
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
        snap(page)
    for name in ['llm.jsonl','yappr.log']:shutil.copy(root/name,out/name)
    log('completed')
finally:
    if (root/'yappr.log').exists():
        for line in (root/'yappr.log').read_text(encoding='utf8',errors='replace').splitlines():
            if any(x in line for x in ('read finished','dictation ','hotkey ','voice model loaded','notification:','meeting chunk')):log(line)
    log('end cpu',psutil.cpu_percent(interval=.5))
    stop()
    llm.terminate()
    llm.wait()
