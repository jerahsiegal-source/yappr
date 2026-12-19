"""Installed-app journeys, called only from real_probe.py inside app4_probe's job."""
import ctypes as c
from ctypes import wintypes as w
from datetime import datetime, timedelta, timezone
import hashlib
import json
import sys
import time


def prepare(ctx):
    global root, notes, out, env, exe, feed, state
    root, notes, out, env, exe = (ctx[k] for k in ('root','notes','out','env','exe'))
    assert env['YAPPR_TEST_VAULT'].startswith('YapprFixture-')
    assert root.name.startswith('trial-') and root.parent.name=='target'
    if '--segments' in sys.argv:
        np,sf=ctx['np'],ctx['sf']
        samples=np.full(20*16000,.2)
        for start in [10.5,15.1]:
            samples[int(start*16000):int((start+.85)*16000)]=0
        sf.write(root/'mic.wav',samples,16000)
    if '--fallback' in sys.argv:
        env['YAPPR_TEST_NO_TRAY']='1'
    if '--speech' not in sys.argv:
        env['YAPPR_FAKE_STT']='Please send the report today.'
    env['YAPPR_UPDATE_FIRST_CHECK_S']='3600'
    feed=root/'fixture.ics'
    feed.write_text('BEGIN:VCALENDAR\nVERSION:2.0\nEND:VCALENDAR\n')
    s=json.loads((root/'settings.json').read_text())
    s.update(bar_position=[.4,.75],auto_update=False)
    if '--trace2' in sys.argv:
        temp=root/'scratch-temp'
        temp.mkdir()
        env.update(YAPPR_API_KEY='fixture-key',TEMP=str(temp),TMP=str(temp))
        env.pop('YAPPR_FAKE_STT',None)
        x,sr=ctx['sf'].read(root/'mic.wav')
        ctx['sf'].write(root/'mic.wav',ctx['np'].tile(x,5),sr)
        s.update(use_llm_cleanup=True,learn_from_edits=False,screen_context=False)
        (root/'release.json').write_text('null')
    elif '--finish2' in sys.argv:
        env['YAPPR_API_KEY']='fixture-key'
    elif '--seeded' in sys.argv:
        env['YAPPR_TEST_OPEN_WINDOW']='welcome'
        (root/'google-client.json').write_text('{"client_id":"fixture-only"}')
        for i in (4,1,0):
            now=datetime.now().astimezone()-timedelta(days=i)
            with (root/'history.jsonl').open('a') as f:
                print(json.dumps(dict(ts=now.isoformat(),text=f'Fixture dictation {i}.',method='rules',pasted=True)),file=f)
            d=notes/(now.strftime('%Y-%m-%d %H%M')+f' Session {i}')
            d.mkdir(parents=True)
            (d/'state.json').write_text('{"finished":true}')
            (d/'transcript.md').write_text('# Session\n\nToday\n\n[0:00:01] **Me:** Earlier words.\n')
            if i!=1:
                (d/'summary.md').write_text('# Session\n\nToday\n\n**With:** Ada and Lee\n**Calendar:** https://calendar.google.com/calendar/event?eid=fixture\n## Decisions\n- None recorded.\n## Next steps\n- [ ] Review.\n')
    else:
        env.pop('YAPPR_API_KEY',None)
    (root/'settings.json').write_text(json.dumps(s))
    install=exe.parents[2]
    state=root/'update'/hashlib.sha1(str(install).lower().encode()).hexdigest()[:10]
    state.mkdir(parents=True)
    (state/'last-update.json').write_text(json.dumps(dict(ok=True,label='fixture',notes='Upgrade notes')))
    env['YAPPR_UPDATE_RELEASES_URL']=(root/'release.json').as_uri()


def run(ctx):
    global START
    START=ctx["launch"]
    global u, proc, h, wait, log, js, rpc, clipboard
    u,proc,h,wait,log,js,rpc,clipboard=(ctx[k] for k in ('u','proc','h','wait','log','js','rpc','clipboard'))
    def go(page,section=None):
        js(f"window.donePage=false;go('{page}',{json.dumps(section)}).then(()=>window.donePage=true);true")
        wait(lambda:js("window.donePage"))
        a=js("Array.from(document.querySelectorAll('.nav')).map(n=>[n.innerText,n.getAttribute('aria-current'),n.dataset.page])")
        assert [r[2] for r in a if r[1]=='page']==[page],a
        log('rail',a)
    def click(sel):
        wait(lambda:js(f"!!document.querySelector({json.dumps(sel)})"))
        js(f"document.querySelector({json.dumps(sel)}).click();true")
    def body():
        return js("document.querySelector('#main').innerText")
    def toast(text):
        v=wait(lambda:js("$('#toast').innerText") if text in js("$('#toast').innerText") else None,6)
        log('toast',v)
    def save(**kw):
        assert rpc('save_settings',kw)['ok']
    def state_now():
        return rpc('state')
    def notices():
        return [json.loads(line) for line in (root/'notices.jsonl').read_text(encoding='utf8').splitlines()]
    def active():
        return state_now()['meeting_active']
    if '--document2' in sys.argv:
        import subprocess
        focus()
        js("""document.body.innerHTML='<main style="display:block"><p>FixtureDocumentVisible</p><input type="password" aria-label="FixturePasswordNeverRead" value="FixturePasswordNeverRead"><div role="toolbar" aria-label="FixtureToolbarNeverRead"></div><div role="tab" aria-label="FixtureTabNeverRead"></div><div role="menu" aria-label="FixtureMenuNeverRead"></div></main>';true""")
        pid=w.DWORD()
        u.GetWindowThreadProcessId(h,c.byref(pid))
        assert pid.value in [p.pid for p in ctx['psutil'].Process(proc.pid).children()]
        assert u.SetWindowTextW(h,"FixtureFrameNeverRead")
        log('selectable',js("var r=document.createRange(); r.selectNodeContents(document.querySelector('p')); var s=window.getSelection(); s.removeAllRanges(); s.addRange(r); [s.toString(),getComputedStyle(document.querySelector('p')).userSelect]"))
        time.sleep(1)
        result=subprocess.run([str(root.parent/'debug'/'examples'/'fixture_document.exe'),str(h),str(pid.value)],capture_output=True,text=True,timeout=12)
        log('UIA fixture',pid.value,result.returncode,result.stdout)
        if result.returncode:
            print(result.stderr)
            raise AssertionError('fixture document mismatch')
        return
    if '--trace2' in sys.argv:
        trace(ctx,save,active,notices)
        return
    if '--segments' in sys.argv:
        focus()
        original=clipboard()
        for duration in [12,17]:
            js("$('#try').value='';$('#try').focus();true")
            start=time.monotonic()
            keys(91,164,hold=duration)
            wait(lambda:js("$('#try').value.length>0"),10)
            wait(lambda:clipboard()==original)
            log('dictation seconds',duration,'elapsed',round(time.monotonic()-start,2),'paste',js("$('#try').value"))
        log('submissions',[l for l in (root/'yappr.log').read_text(encoding='utf8').splitlines() if 'STT submitted' in l or 'audio -> ready' in l or 'hotkey stop' in l])
        return
    if '--finish2' in sys.argv:
        bar=wait(bars)[0]
        choose=ctx['menu_actions'](bar)
        before=json.loads((root/'settings.json').read_text())['bar_position']
        choose('Move it back to the middle',bar_menu=True)
        wait(lambda:not state_now()['bar_moved'])
        r=w.RECT()
        assert u.GetWindowRect(bar,c.byref(r))
        log('bar menu reset',before,json.loads((root/'settings.json').read_text())['bar_position'],'center',(r.left+r.right)//2,'screen',u.GetSystemMetrics(0),'bottom',r.bottom)
        rpc('toggle_meeting')
        wait(active)
        time.sleep(2)
        frame('before-quit')
        start=time.monotonic()
        choose('Quit Yappr')
        time.sleep(.55)
        frame('finishing',bar)
        ctx['proc'].wait(timeout=30)
        log('quit waited',round(time.monotonic()-start,2),'summary ready',bool(list(notes.glob('*/summary.md'))),'lines',[l for l in (root/'yappr.log').read_text(encoding='utf8').splitlines() if 'Finishing meeting' in l])
        return
    if '--fallback' in sys.argv:
        time.sleep(4)
        start=time.monotonic()
        rpc('check_updates')
        wait(lambda:len(notices())==2)
        frame('fallback-title')
        time.sleep(max(0,3.7-(time.monotonic()-start)))
        frame('fallback-before')
        time.sleep(.8)
        frame('fallback-after')
        log('fallback',notices(),[p.read_text() for p in (root/'driver').glob('tray-*.txt')])
        return
    if '--speech' in sys.argv:
        speech()
        return
    if '--calendar2' in sys.argv:
        calendar(go,body,save)
        return
    if '--seeded' in sys.argv:
        if not js("!!$('#try')"):
            js('showWelcome(1);true')
            wait(lambda:js("!!$('#try')"))
        if js("!!$('#try')"):
            focus()
            original=clipboard()
            js("$('#try').focus();true")
            keys(164,160,90)
            wait(lambda:js("$('#try').value==='Fixture dictation 0.'"))
            wait(lambda:clipboard()==original)
            log('startup Alt+Shift+Z',js("$('#try').value"),'clipboard restored')
            js("hideWelcome();true")
        go('notes')
        wait(lambda:js("!!$('#resum')"))
        log('seeded meetings',body())
        for expected in ['YESTERDAY','writing notes','With Ada and Lee','None.','Open in Google Calendar']:
            assert expected in body(),expected
        ctx['llm'].terminate()
        ctx['llm'].wait()
        click('#resum')
        log('summary button',js("$('#resum')?.innerText"))
        toast("Couldn't write the summary")
        click('[data-mode=dictations]')
        wait(lambda:'Fixture dictation 4.' in body())
        log('seeded dictations',body())
        go('settings')
        log('Google configured',js("$('#s-meetings').innerText"))
        assert 'Connect Google Calendar' in body()
        return
    wait(lambda:js("!!$('#skip1')"))
    log('without typed/saved key',rpc('test_connection','openai',state_now()['settings']['llm_base_url'],'fixture',''))
    log('welcome topmost',round(time.monotonic()-ctx['launch'],2),bool(u.GetWindowLongW(h,-20)&8))
    time.sleep(1.65)
    log('welcome later',round(time.monotonic()-ctx['launch'],2),bool(u.GetWindowLongW(h,-20)&8))
    click('#skip1')
    wait(lambda:js("!!$('#next2')"))
    log('empty key',js("$('#welcome').innerText"))
    click('#next2')
    log('empty key validation',js("$('#wkeyrow .msg').innerText"))
    js("$('#wkey').value='invalid-fixture';true")
    click('#next2')
    wait(lambda:js("$('#wkeyrow .msg').innerText.includes('accepted')"))
    log('401',js("$('#wkeyrow .msg').innerText"),'has key',state_now()['has_key'])
    assert not state_now()['has_key']['openai']
    js("$('#wkey').value='synthetic-app4';true")
    click('#next2')
    wait(lambda:js("$('#wkeyrow .msg')?.innerText.includes('Key saved')"))
    log('accepted',js("$('#wkeyrow .msg').innerText"),state_now()['has_key'])
    wait(lambda:js("!!$('#done')"))
    log('step three',js("$('#welcome').innerText"))
    js("$('#wcal').value="+json.dumps(feed.as_uri())+";true")
    click('#done')
    wait(lambda:js("$('#welcome').hidden"))
    assert state_now()['settings']['calendar_ics_url']==feed.as_uri()
    log('calendar link persisted, marker',(root/'.onboarded').read_text().strip())
    go('today')
    log('connected empty',body())
    js("showWelcome(2);true")
    wait(lambda:js("!!$('#next2')"))
    log('saved key',js("$('#next2').innerText"))
    js("hideWelcome();true")
    rpc('set_api_key','openai','')
    save(calendar_ics_url='')
    go('today')
    log('empty checklist',body())
    click('[data-step="0"]')
    wait(lambda:js("!!$('#try')"))
    log('Show me',js("$('#welcome').innerText.slice(0,90)"))
    js("hideWelcome();true")
    for i,section in [(1,'ai'),(2,'meetings')]:
        go('today')
        click(f'[data-step="{i}"]')
        wait(lambda:js("!!$('#s-ai')"))
        time.sleep(.45)
        log('setup destination',section,js(f"[$('#s-{section}').getBoundingClientRect().top,$('#main').scrollTop]"))
    go('words')
    go('settings')
    log('settings sections',js("$('.snav').innerText"),'Google absent',js("!$('#grow')"))
    for section in ['ai','spelling','meetings','read','general','keys']:
        go('settings',section)
        time.sleep(.35)
        log('scroll',section,js(f"[$('#s-{section}').getBoundingClientRect().top,$('#main').scrollTop,innerHeight]"))
    log('read settings',js("[$('#s-read').innerText,$('[data-k=read_voice]').options.length,...['min','max','step'].map(k=>$('[data-k=read_speed]')[k])]"))
    log('speed input',js("var x=$('[data-k=read_speed]');x.value='1.7';x.dispatchEvent(new Event('input'));$('#spd').innerText"))
    for sel,text in [('#startup','start with Windows'),('#startup','start with Windows'),('#checkupd','Checking for updates')]:
        click(sel)
        toast(text)
        time.sleep(.4)
    if js("!!$('#barreset')"):
        click('#barreset')
        toast('Bar moved back')
    save(llm_model='fixture-model',price_in_per_m=7,price_out_per_m=17)
    go('settings')
    js("$('#prov').value='claude';$('#prov').dispatchEvent(new Event('change'));true")
    wait(lambda:state_now()['settings']['llm_provider']=='claude')
    s=state_now()['settings']
    log('switch custom',[s[k] for k in ['llm_provider','llm_model','price_in_per_m','price_out_per_m']])
    save(llm_provider='openai')
    go('notes')
    log('empty notes',body())
    click('#startnotes')
    toast('Taking notes')
    wait(active)
    time.sleep(1)
    rpc('toggle_meeting')
    wait(lambda:not active())
    go('today')
    for text in ['Taking notes','Stopping notes']:
        t=time.monotonic()
        click('#mt')
        toast(text)
        time.sleep(1.35)
        log('card refresh',round(time.monotonic()-t,2),js("$('.next').innerText"))
    log('debug stderr',[l for l in (root/'debug.txt').read_text(encoding='utf8',errors='replace').splitlines() if 'Yappr started' in l])
    log('notices',notices())
    updates(notices)
    bar_controls()


def bars():
    found=[]
    @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
    def each(hwnd,_):
        pid=w.DWORD()
        u.GetWindowThreadProcessId(hwnd,c.byref(pid))
        if pid.value==proc.pid and u.IsWindowVisible(hwnd):
            name=c.create_unicode_buffer(128)
            u.GetClassNameW(hwnd,name,128)
            if name.value=='YapprBar':
                r=w.RECT()
                u.GetWindowRect(hwnd,c.byref(r))
                found.append((r.bottom-r.top,hwnd))
        return True
    u.EnumWindows(each,0)
    return [hwnd for _,hwnd in sorted(found)]


def frame(name,hwnd=None):
    from PIL import ImageGrab
    hwnd=hwnd or wait(bars)[0]
    im=ImageGrab.grab(window=hwnd)
    im.save(out/(name+'.png'))
    log('capture',name,im.size)


def focus():
    if u.GetForegroundWindow()!=h:
        u.ShowWindow(h,9)
        u.keybd_event(164,0,0,0)
        u.keybd_event(164,0,2,0)
        u.SetForegroundWindow(h)
    wait(lambda:u.GetForegroundWindow()==h,5)


def keys(*codes,hold=.08):
    assert u.GetForegroundWindow()==h
    try:
        for k in codes:u.keybd_event(k,0,0,0)
        time.sleep(hold)
    finally:
        for k in reversed(codes):u.keybd_event(k,0,2,0)
    time.sleep(.28)


def updates(notices):
    install=exe.parents[2]
    flag=install/'.yappr-update'
    before=flag.read_bytes()
    assert flag.parent.name=='install' and install.parent==root.parent
    def check():
        n=len(notices())
        rpc('check_updates')
        wait(lambda:len(notices())>n)
        log('manual update',notices()[n:])
    try:
        flag.write_text('releases')
        check()
        (root/'release.json').write_text('null')
        check()
        assert notices()[-1][1]=='You have '+rpc('state')['version']+'.'
        (root/'release.json').write_text(json.dumps(dict(tag_name='v99.9.9',html_url='https://example.invalid/release')))
        flag.write_text('foo')
        check()
        flag.write_text('releases')
        check()
        for record in [dict(ok=False,rolled_back=False,label='8'),dict(ok=False,rolled_back=True,label='9'),dict(ok=False,skipped=True,reason='busy')]:
            path=state/'last-update.json'
            tmp=path.with_suffix('.tmp')
            tmp.write_text(json.dumps(record))
            tmp.rename(path)
            wait(lambda:not path.exists())
        log('notice stream',notices())
        log('skipped',[l for l in (root/'yappr.log').read_text().splitlines() if 'update skipped' in l])
    finally:
        flag.write_bytes(before)


def click_bar(button=True):
    bar=wait(bars)[0]
    r=w.RECT()
    old=w.POINT()
    assert u.GetWindowRect(bar,c.byref(r)) and u.GetCursorPos(c.byref(old))
    try:
        assert u.SetCursorPos(r.right-30 if button else (r.left+r.right)//2,(r.top+r.bottom)//2)
        assert u.PostMessageW(bar,0x201,1,0)
        assert u.PostMessageW(bar,0x202,0,0)
        time.sleep(.35)
    finally:
        u.SetCursorPos(old.x,old.y)


def bar_controls():
    u.ShowWindow(h,6)
    wait(lambda:u.IsIconic(h))
    time.sleep(5)
    click_bar(False)
    wait(lambda:not u.IsIconic(h))
    log('bar center restored minimized window')
    frame('notes-button')
    click_bar()
    wait(lambda:rpc('state')['meeting_active'],6)
    frame('stop-meeting')
    click_bar()
    wait(lambda:not rpc('state')['meeting_active'],6)
    log('Notes and Stop toggled meeting',len(list(notes.glob('*/state.json'))))


def calendar(go,body,save):
    js('hideWelcome();true')
    rpc('finish_onboarding')
    go('today')
    focus()
    when=datetime.now(timezone.utc)+timedelta(seconds=103)
    local=when+timedelta(hours=1)  # CET during December
    feed.write_text('BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:broken\nDTSTART:invalid\nSUMMARY:ShouldNeverBeLogged\nEND:VEVENT\nBEGIN:VEVENT\nUID:fixture\nSUMMARY:Planning fixture\n'
                    f'DTSTART;TZID=W. Europe Standard Time:{local:%Y%m%dT%H%M%S}\nDTEND;TZID=W. Europe Standard Time:{local+timedelta(hours=1):%Y%m%dT%H%M%S}\nEND:VEVENT\nEND:VCALENDAR\n')
    before=u.GetForegroundWindow()
    save(calendar_ics_url=feed.as_uri(),calendar_prompt_min_before=5)
    wait(lambda:len(bars())==2,20)
    begin=time.monotonic()
    bar,prompt=bars()
    assert u.GetWindowLongW(prompt,-20)&0x08000000
    log('calendar foreground before/after',before,u.GetForegroundWindow(),'prompt',prompt)
    assert u.GetForegroundWindow()==before
    frame('prompt',prompt)
    frame('countdown-first',bar)
    go('today')
    log('CET Today',js("$('.next').innerText"))
    lines=(root/'yappr.log').read_text()
    assert 'ShouldNeverBeLogged' not in lines
    log('warnings',[l for l in lines.splitlines() if 'unreadable calendar' in l])
    time.sleep(62)
    frame('countdown-second',bar)
    go('today')
    log('later Today',js("$('.next').innerText"))
    assert u.IsWindowVisible(prompt)
    time.sleep(max(0,296-(time.monotonic()-begin)))
    log('visible at',time.monotonic()-begin,bool(u.IsWindowVisible(prompt)))
    wait(lambda:not u.IsWindowVisible(prompt),12)
    log('closed at',time.monotonic()-begin,'seconds, remaining bars',len(bars()))


def speech():
    original=clipboard()
    focus()
    wait(lambda:js("!!$('#try')"))
    js("$('#try').value='This is a fixture sentence about the weather. '.repeat(18);$('#try').select();true")
    keys(162,164,88)
    log("reading requested within",round(time.monotonic()-START,2),"s of launch")
    frame('read-first')
    time.sleep(4)
    frame('read-playing')
    for name in ['paused','resumed']:
        keys(162,164,80)
        frame(name)
        time.sleep(1.25)
    keys(162,164,88)
    time.sleep(1)
    frame('read-stopped')
    for key,name in [(221,'speed-up'),(219,'speed-down')]:
        keys(162,164,key)
        frame(name)
        log(name,rpc('state')['settings']['read_speed'])
        time.sleep(1.2)
    wait(lambda:clipboard()==original)
    js("$('#try').value='';$('#try').focus();true")
    keys(91,164,32)
    time.sleep(3)
    frame('handsfree')
    click_bar()
    wait(lambda:js("$('#try').value.length>0"),20)
    log('hands-free Stop',js("$('#try').value"))
    wait(lambda:clipboard()==original)
    js("$('#try').value='';$('#try').focus();true")
    keys(91,164,hold=3)
    wait(lambda:js("$('#try').value.length>0"),15)
    log('one subsequent hold',js("$('#try').value"))
    wait(lambda:clipboard()==original)
    log('speech events',[x for x in (root/'yappr.log').read_text().splitlines() if any(t in x for t in ('reader active','bar ','hotkey','read ','voice model','chars selected','dictation '))])


def trace(ctx,save,active,notices):
    from collections import Counter
    import ipaddress,threading
    import psutil
    original=clipboard()
    focus()
    phase='dictation'
    done=threading.Event()
    samples=Counter()
    audio=set()
    def observe():
        host=psutil.Process(proc.pid)
        while not done.is_set():
            for p in [host,*host.children(recursive=True)]:
                try:
                    name=p.name()
                    samples[phase,name,'samples']+=1
                    for conn in p.net_connections(kind='inet'):
                        dest='listener' if not conn.raddr else 'loopback' if ipaddress.ip_address(conn.raddr.ip).is_loopback else 'external'
                        samples[phase,name,dest]+=1
                except (psutil.NoSuchProcess,psutil.AccessDenied):
                    samples[phase,'unavailable','process']+=1
            for f in root.rglob('*'):
                if f.suffix.lower() in ('.wav','.flac','.pcm','.ogg','.mp3','.m4a','.raw') and f not in (root/'mic.wav',root/'sys.wav'):
                    audio.add((phase,f.suffix,'notes' if notes in f.parents else 'other'))
            done.wait(.08)
    observer=threading.Thread(target=observe,daemon=True)
    observer.start()
    flag=exe.parents[2]/'.yappr-update'
    assert flag.parent==root.parent/'install'
    old=flag.read_bytes()
    try:
        js("$('#try').value='';$('#try').focus();true")
        keys(91,164,hold=11)
        wait(lambda:js("$('#try').value.length>0"),15)
        wait(lambda:clipboard()==original)
        log('trace dictated',js("$('#try').value"))
        phase='reading'
        js("$('#try').select();true")
        keys(162,164,88)
        wait(lambda:'read finished' in (root/'yappr.log').read_text(encoding='utf8'))
        wait(lambda:clipboard()==original)
        phase='meeting'
        rpc('toggle_meeting')
        wait(active)
        time.sleep(5)
        rpc('toggle_meeting')
        wait(lambda:bool(list(notes.glob('*/summary.md'))))
        phase='calendar'
        save(calendar_ics_url='http://127.0.0.1:'+str(ctx['port'])+'/fixture.ics')
        wait(lambda:'fixture.ics' in (root/'llm.jsonl').read_text())
        phase='update'
        flag.write_text('releases')
        rpc('check_updates')
        wait(lambda:any(n[0]=='Yappr is up to date' for n in notices()))
        log('trace release file',notices()[-1])
        log('tray', [p.read_text() for p in (root/'driver').glob('tray-*.txt')])
        log('rail geometry',js("Array.from(document.querySelectorAll('.nav')).map(n=>[n.dataset.page,n.offsetLeft,n.offsetTop])"))
        log('brand',js("Array.from(document.images).map(n=>[n.alt,n.complete,n.naturalWidth])"))
        js("hideWelcome();true")
        js("go('settings');true")
        wait(lambda:js("!!$('#s-general')"))
        log('general settings',js("$('#s-general').innerText"))
        log('microphone labels',js("Array.from(document.querySelectorAll('[data-k=mic_device] option')).map(o=>[o.innerText==='Windows default',o.innerText.endsWith(', MME'),o.value.endsWith(', MME')])"))
        log('tray setup',bool(u.FindWindowW('Shell_TrayWnd',None)))
    finally:
        flag.write_bytes(old)
        done.set()
        observer.join()
        log('trace sockets',sorted(samples.items()),'audio files other than fixture inputs',sorted(audio))
        if (root/'llm.jsonl').exists():
            records=[json.loads(l) for l in (root/'llm.jsonl').read_text().splitlines()]
            for row in records:
                user=row.pop('user_text','')
                row['kind']='dictation' if '<transcript>' in user else 'meeting' if user.startswith('[') else 'calendar'
                if 'sha256' in row:
                    raw=(root/(row['sha256']+'.body')).read_bytes()
                    assert hashlib.sha256(raw).hexdigest()==row['sha256']
                    assert len(raw)==row['bytes'] and json.loads(raw)['messages'][-1]['content']==user
                log('trace request',row)
            assert {'meeting','dictation','calendar'} <= {row['kind'] for row in records}
            assert all(row.get('binary_bytes',0)==0 and row.get('message_types',['str'])==['str'] for row in records)
