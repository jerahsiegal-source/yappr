"""Integration test of installed Yappr, including the native scheduler and detached helper."""
import hashlib, json, os, shutil, subprocess, time, uuid, zipfile, sys
from pathlib import Path
import psutil, wave

repo = Path(__file__).resolve().parents[1]
work = repo/'target'/('update-'+uuid.uuid4().hex[:8])
data = work/'profile'
data.mkdir(parents=True)
app = work/'install'
src = repo/'target/install'
for name in ('espeak-ng-data','versions'):
    shutil.copytree(src/name,app/name,copy_function=os.link)
for name in ('yappr.exe','current.txt','espeak-ng.dll'):
    shutil.copyfile(src/name,app/name)
channel = app/'.yappr-update'
channel.write_text('releases')
pointer = app/'current.txt'
old = pointer.read_text()
feed = work/'feed.json'
archive = repo/'dist/yappr-windows-x64.zip'
env = dict(os.environ,YAPPR_API_KEY='fixture-key',YAPPR_INSTALL_DIR=str(app),YAPPR_TEST_VAULT=f"YapprFixture-{os.getpid()}", YAPPR_DATA_DIR=str(data),YAPPR_START_MENU=str(work/'menu'),
    YAPPR_RUN_FILE=str(work/'run'),YAPPR_TEST_CHORD='alt+win',YAPPR_UPDATE_RELEASES_URL=feed.as_uri(),
    YAPPR_UPDATE_FIRST_CHECK_S='12',YAPPR_UPDATE_IDLE_S='0',YAPPR_UPDATE_POLL_S='.25',
    YAPPR_UPDATE_HEALTHY_WAIT_S='60',YAPPR_WINDOW_TEST_DIR=str(data),
    YAPPR_TEST_OPEN_WINDOW='settings',YAPPR_FAKE_MEETING=str(data),YAPPR_FAKE_MIC=str(data/'no-input.wav'))
for key in ('ORT_DYLIB_PATH','ESPEAK_DIR','PORTAUDIO_DLL'):
    env.pop(key,None)
(data/'.onboarded').touch()
(data/'settings.json').write_text(json.dumps(dict(meetings_dir=str(data/'notes'),retention_days=39,llm_base_url='http://127.0.0.1:1/v1')))
for name in ['mic','sys']:
    with wave.open(str(data/(name+'.wav')),'wb') as f:
        f.setparams((1,2,16000,0,'NONE','NONE'))
        f.writeframes(bytes(32000))

def publish(tag,mode='good'):
    path=archive
    if mode!='good':
        path=work/(tag+'.zip')
        with zipfile.ZipFile(archive) as base,zipfile.ZipFile(path,'w',zipfile.ZIP_DEFLATED) as z:
            if mode=='badcheck':
                for item in base.namelist():
                    if item!='onnxruntime.dll':z.writestr(item,base.read(item))
            else:
                z.writestr('launcher.exe',base.read('launcher.exe'))
                z.write(work/'fault.exe','yappr.exe')
                z.writestr('mode',mode)
    digest=work/(tag+'.sha256')
    digest.write_text(hashlib.sha256(path.read_bytes()).hexdigest())
    assets=[dict(name=archive.name+s,browser_download_url=f.as_uri()) for s,f in [('',path),('.sha256',digest)]]
    feed.write_text(json.dumps(dict(tag_name=tag,body='- Faster voice',assets=assets)))

def wait(f,why,seconds=420):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if f():
            print('PASS',why,flush=True)
            return
        time.sleep(.25)
    raise TimeoutError(why)

def log():
    p=data/'yappr.log'
    return p.read_text(encoding='utf8') if p.exists() else ''

def js(script,attempts=45):
    wait(lambda:log().count('window opened')>=log().count('Yappr started'),'window running')
    time.sleep(1)
    p=data/(str(time.time_ns())+'.js')
    tmp=p.with_suffix('.tmp')
    tmp.write_text(script)
    tmp.replace(p)
    q=p.with_suffix('.out')
    wait(q.exists,'window '+script[:40])
    time.sleep(.3)
    result=json.loads(q.read_text())
    if not result['ok'] and attempts and ('not defined' in result['value'] or 'undefined' in result['value']):
        return js(script,attempts-1)
    assert result['ok'],result

def manual():
    js("void window.pywebview.api.call('check_updates',[])")

def running(label):
    wait(lambda:label in log(),label)

print(work.name,flush=True)
(work/'fault.rs').write_text('''#![windows_subsystem="windows"]
fn main(){
    if std::path::Path::new("launcher-original.exe").is_file() {
        if std::path::Path::new("dropped").is_file() {
            std::process::Command::new("./launcher-original.exe").spawn().unwrap();
        } else {
            std::fs::write("dropped","first launch lost").unwrap();
        }
        return
    }
    if std::env::args().any(|a|a=="--selfcheck"){return}
    if std::fs::read_to_string("mode").unwrap()=="hang"{
        std::thread::sleep(std::time::Duration::from_secs(300))
    }
    std::process::exit(2)
}''')
subprocess.run(['rustc','--edition','2021','fault.rs','-o','fault.exe'],cwd=work,check=True)
try:
    if '--drop-relaunch' in sys.argv:
        env.pop('YAPPR_TEST_OPEN_WINDOW')
        env.update(YAPPR_UPDATE_FIRST_CHECK_S='1',YAPPR_UPDATE_HEALTHY_WAIT_S='10')
        publish('v0.6.0','hang')
        (app/'yappr.exe').rename(app/'launcher-original.exe')
        shutil.copyfile(work/'fault.exe',app/'yappr.exe')
        subprocess.run([app/'launcher-original.exe'],env=env,check=True)
        running("couldn't update to 0.6.0")
        assert pointer.read_text()==old and (app/'dropped').exists()
        assert 'retrying launcher' in next((data/'update').glob('*/helper.log')).read_text()
        assert 'v0.6.0' in json.loads(next((data/'update').glob('*/bad-versions.json')).read_text())
        print('PASS automatic retry after intentionally lost launcher start')
        sys.exit(0)
    publish('v0.3.0')
    subprocess.run([app/'yappr.exe'],env=env,check=True)
    running('window opened')
    wait(lambda:any((data/'update').glob('*/plan-*.json')),'automatic check')
    if '--app5' in sys.argv:
        import ctypes as c
        from ctypes import wintypes as w
        from PIL import ImageGrab
        u=c.windll.user32
        u.SetProcessDPIAware()
        plan=next((data/'update').glob('*/plan-*.json'))
        host=psutil.Process(int(plan.stem.split('-')[1]))
        assert Path(host.exe())==app/'versions'/old/'yappr.exe'
        print('old host',host.pid,'plan fields',sorted(json.loads(plan.read_text())),flush=True)
        bars=[]
        @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
        def each(hwnd,_):
            pid=w.DWORD()
            u.GetWindowThreadProcessId(hwnd,c.byref(pid))
            if pid.value==host.pid:
                name=c.create_unicode_buffer(128)
                u.GetClassNameW(hwnd,name,128)
                if name.value=='YapprBar' and u.IsWindowVisible(hwnd):bars.append(hwnd)
            return True
        u.EnumWindows(each,0)
        assert len(bars)==1
    time.sleep(2)
    assert pointer.read_text()==old and 'Updating Yappr' not in log()
    print('PASS open window deferred automatic install')
    js("void window.pywebview.api.call('toggle_meeting',[])")
    wait(lambda:any((data/'notes').glob('*/state.json')),'recording')
    time.sleep(3)
    manual()
    running('0.3.0 is ready')
    time.sleep(2)
    assert pointer.read_text()==old and 'Updating Yappr' not in log()
    print('PASS manual check deferred during meeting')
    js("void window.pywebview.api.call('toggle_meeting',[])")
    if '--app5' in sys.argv:
        wait(lambda:'Updating Yappr' in log(),'update started')
        start=time.monotonic()
        time.sleep(.15)
        frame=ImageGrab.grab(window=bars[0])
        assert frame.width<1800 and frame.height<180
        frame.save(Path(env['YAPPR_EVIDENCE'])/'updating.png')
        for child in host.children():
            try:
                if '--update-helper' in child.cmdline():
                    assert Path(child.exe())==app/'versions'/old/'yappr.exe'
                    print('PASS retained original helper',child.pid,flush=True)
            except psutil.NoSuchProcess:pass
        host.wait(timeout=12)
        if (data/'tray-delete.txt').exists():print((data/'tray-delete.txt').read_text())
        print('old host exited seconds from log observation',round(time.monotonic()-start,3),'bar still open',bool(u.IsWindow(bars[0])),flush=True)
    wait(lambda:'Yappr updated to 0.3.0' in log() or "couldn't update to 0.3.0" in log(),'post-update restart')
    assert 'Yappr updated to 0.3.0' in log()
    current=pointer.read_text()
    assert current!=old
    assert (app/'versions'/current/'tag').read_text()=='v0.3.0'
    assert not list((data/'update').glob('*/last-update.json'))
    print('PASS healthy nonce, launcher pointer, result consumed')
    if '--app5' in sys.argv:sys.exit(0)
    js("void window.pywebview.api.call('save_settings',[{auto_update:false}])")
    wait(lambda:json.loads((data/'settings.json').read_text()).get('auto_update')==False,'disabled automatic updates')
    for tag,mode in [('v0.4.0','badcheck'),('v0.5.0','crash'),('v0.6.0','hang')]:
        publish(tag,mode)
        manual()
        running(tag[1:]+' is ready')
        running("couldn't update to "+tag[1:])
        assert pointer.read_text()==current
        assert tag in json.loads(next((data/'update').glob('*/bad-versions.json')).read_text())
        print('PASS rollback',mode)
    manual()
    running('Yappr is up to date')
    feed.unlink()
    manual()
    running("Couldn't check for updates")
    publish('v0.7.0')
    channel.write_text('unknown')
    manual()
    running('0.7.0 is out')
    assert json.loads((data/'settings.json').read_text())['retention_days']==39
finally:
    print(log())
    for p in psutil.process_iter(['name']):
        try:
            if p.info['name']=='yappr.exe' and Path(p.exe()).is_relative_to(app):p.terminate()
        except psutil.Error:pass

