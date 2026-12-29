"""Read-only exact G82 artifact; OS input in disposable Windows extraction.
No external art, no release rebuild, no user save or published archive changes.
"""
import ctypes,hashlib,json,os,re,shutil,stat,subprocess,sys,time,zipfile
from ctypes import wintypes
from pathlib import Path,PurePosixPath
from disposable_stage_cleanup import owned_stage_dir
from g82_package_windows_ui import actual_child,fixture,wait_log,save_hashes,clean
from g82_zip_verify import verify

ID=18045827108
RUN=52280820823
HEAD="09d29cfb72d3249f16d7d8e4384acd54306c7748"
INNER_SHA="c4f523f0a0a71801e2ba28329955b59f4a5b666adbd4007285c365a024acf765"
OUTER_SHA="ac9e30fbe843d527dad5ba1819c217ac9851a8d6bfd1864f3d0ce596588466cb"
SLUG="ovos-de-geracao-animais"
SAVE="mundos/"+SLUG+"/mundo.dvxl"
ROW_MARKER="GENERAL82_NORMAL_VISIBLE_ROW_OK slug="+SLUG
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def exact_extract(base):
    ep=f"repos/DavidSantos-44/techcraft/actions/artifacts/{ID}"
    m=json.loads(subprocess.check_output(["gh","api",ep],encoding="utf8"))
    assert m["id"]==ID and m["name"]=="TechCraft-Geral-82" and not m["expired"]
    assert m["workflow_run"]["id"]==RUN and m["workflow_run"]["head_sha"]==HEAD
    assert m["digest"]=="sha256:"+OUTER_SHA and m["size_in_bytes"]==41258135
    raw=base/"artifact.zip"
    with raw.open("xb") as f:subprocess.check_call(["gh","api",ep+"/zip"],stdout=f)
    assert sha(raw)==OUTER_SHA and raw.stat().st_size==41258135
    inner=base/"TechCraft-Geral-82.zip"
    with zipfile.ZipFile(raw) as z:
        rows=z.infolist();assert len(rows)==1 and rows[0].filename==inner.name
        assert not stat.S_ISLNK(rows[0].external_attr>>16)
        assert rows[0].file_size==41357930
        inner.write_bytes(z.read(rows[0]))
    assert sha(inner)==INNER_SHA and inner.stat().st_size==41357930
    with zipfile.ZipFile(inner) as z:
        names=z.namelist();assert len(names)==len(set(names))
        for it in z.infolist():
            p=PurePosixPath(it.filename)
            assert not p.is_absolute() and p.parts[0]=="TechCraft-Geral-82" and all(x not in {".",".."} and ":" not in x and "\\" not in x for x in p.parts)
            assert not stat.S_ISLNK(it.external_attr>>16)
        z.extractall(base/"extracted")
    root=base/"extracted"/"TechCraft-Geral-82"
    m=verify(root);assert m["fonte"]=="3133f90e88db12899b69f91cd8ee162d1eda76ba"
    assert len(m["normal_worlds"])==14 and m["normal_worlds"][4]==SLUG
    print("G82_EGG_ORIGINAL_ARCHIVE_OK outer="+OUTER_SHA+" inner="+INNER_SHA+" manifest_all=1",flush=True)
    return root,raw,inner
def environment(root,art):
    env=clean(root,art)
    env.pop("TECHCRAFT_BREJO",None)
    for k in list(env):
        if k.startswith("G82_EGG_READ_") or k=="GH_TOKEN":env.pop(k)
    env["USERPROFILE"]=str(root/"empty-appdata")
    return env
def unchanged_except(before,copy):
    after=save_hashes(copy)
    assert set(before)==set(after)
    assert all(before[k]==after[k] for k in before if k!=SAVE)
    return after
def reader(root,base,exe,species,phase,source=None):
    r=base/f"reader-{species}-{phase}-{time.time_ns()}"
    shutil.copytree(root,r)
    if source is not None:shutil.copy2(source,r/SAVE)
    shutil.copy2(exe,r/"EggReadOnlyRunner.exe")
    before=save_hashes(r)
    env=environment(r,False)
    env.update(G82_EGG_READ_SPECIES=species,G82_EGG_READ_STATE=phase)
    p=subprocess.run([str(r/"EggReadOnlyRunner.exe"),"--exact","render::shell_ui::general82_extracted_three_egg_read_only","--nocapture","--test-threads=1"],cwd=r,env=env,capture_output=True,encoding="utf8",errors="replace",timeout=240)
    s=p.stdout+p.stderr;print(s,flush=True)
    assert p.returncode==0 and "G82_PHYSICAL_EGG_READ_ONLY_OK" in s
    assert save_hashes(r)==before
    if phase=="spent":
        m=re.search(r"G82_PHYSICAL_EGG_READER_BODY_OK species="+species+r" id=(\d+) stock=4 vertices=(\d+) identity=(.+)",s)
        assert m and int(m[2])>0
        return(m[1],m[3].strip())
    assert "G82_PHYSICAL_EGG_READER_PRISTINE_OK species="+species in s
class KEYBDINPUT(ctypes.Structure):
    _fields_=[("wVk",wintypes.WORD),("wScan",wintypes.WORD),("dwFlags",wintypes.DWORD),("time",wintypes.DWORD),("dwExtraInfo",ctypes.c_size_t)]
class MOUSEINPUT(ctypes.Structure):
    _fields_=[("dx",wintypes.LONG),("dy",wintypes.LONG),("mouseData",wintypes.DWORD),("dwFlags",wintypes.DWORD),("time",wintypes.DWORD),("dwExtraInfo",ctypes.c_size_t)]
class INPUT_UNION(ctypes.Union):
    _fields_=[("ki",KEYBDINPUT),("mi",MOUSEINPUT)]
class INPUT(ctypes.Structure):
    _fields_=[("type",wintypes.DWORD),("data",INPUT_UNION)]
def scan_input(u,scan,flags):
    i=INPUT();i.type=1;i.data.ki=KEYBDINPUT(0,scan,flags,0,0)
    u.SendInput.argtypes=[wintypes.UINT,ctypes.POINTER(INPUT),ctypes.c_int]
    u.SendInput.restype=wintypes.UINT
    assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1,(scan,flags)
class Window:
    def __init__(self,pid):
        u=self.u=ctypes.windll.user32
        u.SetProcessDPIAware()
        u.GetForegroundWindow.restype=wintypes.HWND
        u.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
        u.GetClientRect.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.RECT)]
        u.ClientToScreen.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.POINT)]
        u.SetForegroundWindow.argtypes=[wintypes.HWND];u.ShowWindowAsync.argtypes=[wintypes.HWND,ctypes.c_int]
        u.IsWindowVisible.argtypes=[wintypes.HWND]
        u.SetWindowPos.argtypes=[wintypes.HWND,wintypes.HWND,ctypes.c_int,ctypes.c_int,ctypes.c_int,ctypes.c_int,wintypes.UINT]
        u.SetCursorPos.argtypes=[ctypes.c_int,ctypes.c_int]
        u.GetCursorPos.argtypes=[ctypes.POINTER(wintypes.POINT)]
        cbtype=ctypes.WINFUNCTYPE(wintypes.BOOL,wintypes.HWND,wintypes.LPARAM);found=[]
        @cbtype
        def collect(h,l):
            owner=wintypes.DWORD();u.GetWindowThreadProcessId(h,ctypes.byref(owner))
            if owner.value==pid and u.IsWindowVisible(h):
                r=wintypes.RECT()
                if u.GetClientRect(h,ctypes.byref(r)) and r.right-r.left>=400 and r.bottom-r.top>=300:found.append(h);return False
            return True
        for _ in range(120):
            found.clear();u.EnumWindows(collect,0)
            if found:break
            time.sleep(.5)
        assert found;self.h=found[0]
        u.ShowWindowAsync(self.h,9);u.SetForegroundWindow(self.h);time.sleep(.5)
        if u.GetForegroundWindow()!=self.h:
            u.keybd_event(18,0,0,0);u.keybd_event(18,0,2,0);u.SetForegroundWindow(self.h);time.sleep(.5)
        self.focus()
        sw,sh=u.GetSystemMetrics(0),u.GetSystemMetrics(1)
        assert u.SetWindowPos(self.h,None,4,4,min(1040,sw-8),min(730,sh-8),0x44)
        time.sleep(1);self.bounds()
    def focus(self):assert self.u.GetForegroundWindow()==self.h,"lost foreground"
    def bounds(self):
        self.focus();u=self.u;r=wintypes.RECT();o=wintypes.POINT()
        assert u.GetClientRect(self.h,ctypes.byref(r)) and u.ClientToScreen(self.h,ctypes.byref(o))
        w,h=r.right-r.left,r.bottom-r.top
        assert 400<=w<=u.GetSystemMetrics(0) and 300<=h<=u.GetSystemMetrics(1)
        assert o.x>=0 and o.y>=0 and o.x+w<=u.GetSystemMetrics(0) and o.y+h<=u.GetSystemMetrics(1),(o.x,o.y,w,h)
        return o,w,h
    def position(self,x,y):
        o,w,h=self.bounds();px=o.x+round(x*w);py=o.y+round(y*h)
        assert o.x<=px<o.x+w and o.y<=py<o.y+h and self.u.SetCursorPos(px,py)
        time.sleep(.1);q=wintypes.POINT();assert self.u.GetCursorPos(ctypes.byref(q)) and (q.x,q.y)==(px,py)
        return px,py
    def key(self,vk,pause=.4):
        self.focus();u=self.u;scan=u.MapVirtualKeyW(vk,0)
        assert 0<scan<128 and u.MapVirtualKeyW(scan,3)==vk,(vk,scan,u.MapVirtualKeyW(scan,3))
        scan_input(u,scan,8);time.sleep(.12);scan_input(u,scan,10);time.sleep(pause);self.focus()
    def click(self,x=None,y=None,right=False,pause=.35):
        self.focus()
        if x is not None:self.position(x,y)
        self.focus();self.u.mouse_event(8 if right else 2,0,0,0,0);time.sleep(.10)
        self.u.mouse_event(16 if right else 4,0,0,0,0);time.sleep(pause);self.focus()
    def open_inventory(self,slot):
        self.key(0x45,1)
        # Authored synthetic fixture has no gui inventory sheet: fallback exact
        # inventory_layout(aspect,2,2) from hud.rs, not guessed Java pixels.
        _,w,h=self.bounds();aspect=w/h
        def center(i):
            col=i%9;row=3 if i<9 else (i-9)//9
            x=-(9*.105+8*.008)/(2*aspect)+(col*.113+.0525)/aspect
            top=((2*.105+.008)+.05+(4*.105+4*.008))/2
            y=top-(2*.105+.008)-.05-row*.113-(.008 if row==3 else 0)-.0525
            return ((1+x)/2,(1-y)/2)
        self.click(*center(slot));self.click(*center(5));self.key(0x45,.45)
        self.key(0x36,.25)
    def select(self):
        self.key(13,2);self.position(.5,.5)
        for _ in range(4):
            self.focus();self.u.mouse_event(0x0800,0,0,-120,0);time.sleep(.65)
        self.click(.5,.25375+.0775*4)
    def save_title(self):
        self.key(0x1b,.45);self.click(.5,.6225,pause=.3)
def child_handle(pid,exe):
    k=ctypes.windll.kernel32
    k.OpenProcess.argtypes=[wintypes.DWORD,wintypes.BOOL,wintypes.DWORD];k.OpenProcess.restype=wintypes.HANDLE
    k.QueryFullProcessImageNameW.argtypes=[wintypes.HANDLE,wintypes.DWORD,wintypes.LPWSTR,ctypes.POINTER(wintypes.DWORD)]
    k.WaitForSingleObject.argtypes=[wintypes.HANDLE,wintypes.DWORD];k.WaitForSingleObject.restype=wintypes.DWORD
    k.TerminateProcess.argtypes=[wintypes.HANDLE,wintypes.UINT];k.CloseHandle.argtypes=[wintypes.HANDLE]
    h=k.OpenProcess(0x00100000|0x1000|1,False,pid);assert h
    b=ctypes.create_unicode_buffer(32768);n=wintypes.DWORD(len(b))
    try:
        assert k.QueryFullProcessImageNameW(h,0,b,ctypes.byref(n))
        assert Path(b.value).resolve()==exe.resolve(),(b.value,str(exe))
    except BaseException:
        k.CloseHandle(h);raise
    return k,h
def session(copy,slot,do_click,expected_prior):
    log=copy/"jogo.log";log.unlink(missing_ok=True)
    env=environment(copy,True)
    with (copy/("gui-click.stdout" if do_click else "gui-cold.stdout")).open("xb") as out:
        p=subprocess.Popen(["cmd.exe","/d","/c","Jogar-Geral.cmd"],cwd=copy,env=env,stdout=out,stderr=subprocess.STDOUT)
        pid=None;owned=None
        try:
            wait_log(p,log,"primeiro frame apresentado",240)
            pid,command=actual_child(copy/"TechCraft.exe",p.pid)
            assert "--techcraft-" not in command and "--qa-" not in command
            owned=child_handle(pid,copy/"TechCraft.exe")
            w=Window(pid);w.select()
            s=wait_log(p,log,ROW_MARKER,180)
            assert "GENERAL82_NORMAL_GALLERY_OFF_OK" in s
            assert sha(copy/SAVE)==expected_prior
            if do_click:
                w.open_inventory(slot);w.click(right=True,pause=.08)
            w.save_title()
            # Exact normal save path and last write must change. Reader then
            # distinguishes native stock/body from mere clock changes.
            for _ in range(240):
                if sha(copy/SAVE)!=expected_prior:break
                time.sleep(.25)
            else:raise AssertionError("actual SaveAndTitle did not change target save")
            time.sleep(1)
            s=log.read_text(encoding="utf8",errors="replace")
            assert "gpu: erro nao capturado" not in s and "gpu: device perdido" not in s
            assert "TECHCRAFT_LAUNCH_ROOT_REFUSED" not in s
            print(s,flush=True)
            print(f"G82_PHYSICAL_EGG_GUI_SAVE_OK actual_launcher=1 actual_row5=1 clicked={int(do_click)} cold={int(not do_click)}",flush=True)
            # Actual title's Sair button after verified target save. This native
            # release may exit before the mouse-up focus check; use a held
            # verified process handle rather than racing tasklist.
            k,h=owned
            if k.WaitForSingleObject(h,0)==258 and w.u.GetForegroundWindow()==w.h:
                w.position(.5,.69425);w.focus()
                w.u.mouse_event(2,0,0,0,0);time.sleep(.10);w.u.mouse_event(4,0,0,0,0)
                status=k.WaitForSingleObject(h,10000);assert status in (0,258),status
                print("G82_PHYSICAL_EGG_REAL_QUIT attempted=1 exited="+str(int(status==0)),flush=True)
        finally:
            if owned:
                k,h=owned
                try:
                    status=k.WaitForSingleObject(h,0);assert status in (0,258),status
                    if status==258:
                        # Exact already-verified handle to CI-owned executable,
                        # not a process name/PID search and never a user's PC.
                        if not k.TerminateProcess(h,1):assert k.WaitForSingleObject(h,0)==0
                    assert k.WaitForSingleObject(h,20000)==0,"exact child not exited"
                finally:k.CloseHandle(h)
            elif p.poll() is None:
                # Failure before child identification: only own wrapper subtree.
                subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            try:p.wait(timeout=20)
            except subprocess.TimeoutExpired:p.kill();p.wait(timeout=20)
            assert p.poll() is not None
            print("G82_PHYSICAL_EGG_GUI_CLEANUP_OK held_exact_child="+str(int(owned is not None)),flush=True)
    assert sha(copy/"TechCraft.exe")==verify_exe
def physical(root,base,exe,species,slot):
    reader(root,base,exe,species,"pristine")
    copy=base/("physical-"+species);shutil.copytree(root,copy)
    before=save_hashes(copy);fixture(copy/"textures.zip")
    session(copy,slot,True,before[SAVE]);after=unchanged_except(before,copy)
    first=reader(root,base,exe,species,"spent",copy/SAVE)
    session(copy,slot,False,after[SAVE]);unchanged_except(before,copy)
    second=reader(root,base,exe,species,"spent",copy/SAVE)
    assert first==second, (first,second)
    print(f"G82_PHYSICAL_EGG_COLD_IDENTITY_OK species={species} id={first[0]} stock=4 native_traits_exact=1 no_replay=1",flush=True)
def released_station(root,base):
    copy=base/"released-station-mesh";shutil.copytree(root,copy)
    before=save_hashes(copy);fixture(copy/"textures.zip")
    (copy/"qa-station-focus-proof.txt").write_bytes(b"TECHCRAFT STATION FOCUS DISPOSABLE PROCESS 1\n")
    p=subprocess.run([str(copy/"TechCraft.exe"),"--techcraft-station-focus-proof"],cwd=copy,env=environment(copy,True),capture_output=True,encoding="utf8",errors="replace",timeout=600)
    s=p.stdout+p.stderr;print(s,flush=True)
    assert p.returncode==0
    assert "GENERAL79_COMPOSITE_FOCUS_APP_OK direct_parrot=1 direct_ocelot=1 direct_creeper=1 native_mesh=3 exact_cold=3" in s
    unchanged_except(before,copy);assert sha(copy/"TechCraft.exe")==verify_exe
    print("G82_RELEASED_STATION_NATIVE_MESH_OK separate_copy=1 direct_slot_camera=1 not_OS_physical=1",flush=True)
def main(exe):
    global verify_exe
    assert exe.is_file()
    with owned_stage_dir(prefix="g82-exact-three-eggs-") as td:
        base=Path(td);root,outer,inner=exact_extract(base);manifest=verify(root)
        verify_exe=manifest["normal_exe_sha256"]
        failed=[]
        for species,slot in (("parrot",13),("ocelot",14),("creeper",15)):
            try:physical(root,base,exe,species,slot)
            except Exception as e:
                print(f"G82_PHYSICAL_EGG_FAILED species={species} error={e!r}",flush=True);failed.append(species)
        try:released_station(root,base)
        except Exception as e:
            print(f"G82_RELEASED_STATION_FAILED error={e!r}",flush=True);failed.append("station")
        assert verify(root)==manifest and sha(outer)==OUTER_SHA and sha(inner)==INNER_SHA
        print(f"G82_EXACT_RELEASE_UNCHANGED failures={failed} no_external_assets=1 no_acer_claim=1",flush=True)
        assert not failed,failed
if __name__=="__main__":main(Path(sys.argv[1]).resolve())
