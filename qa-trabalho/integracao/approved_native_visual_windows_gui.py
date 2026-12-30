"""Windows-only extracted optimized binary physical-input, same-App/cold validation."""
import ctypes,hashlib,json,os,re,subprocess,sys,time
from ctypes import wintypes
from pathlib import Path
from approved_native_visual_package import (PRODUCT,EXE,ROWS,PRIVATE,PRIVATE_BYTES,
    extract,synthetic,sha,inventory,plain,write,copy,clean_env,process)

u=ctypes.windll.user32
u.SetProcessDPIAware()
u.GetForegroundWindow.restype=wintypes.HWND
u.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
u.GetClientRect.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.RECT)]
u.ClientToScreen.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.POINT)]
u.SetForegroundWindow.argtypes=[wintypes.HWND]
u.ShowWindowAsync.argtypes=[wintypes.HWND,ctypes.c_int]
u.IsWindowVisible.argtypes=[wintypes.HWND]
u.SetWindowPos.argtypes=[wintypes.HWND,wintypes.HWND,ctypes.c_int,ctypes.c_int,ctypes.c_int,ctypes.c_int,wintypes.UINT]
u.MapVirtualKeyW.argtypes=[wintypes.UINT,wintypes.UINT]
u.MapVirtualKeyW.restype=wintypes.UINT
u.PostMessageW.argtypes=[wintypes.HWND,wintypes.UINT,wintypes.WPARAM,wintypes.LPARAM]
class MOUSEINPUT(ctypes.Structure):
    _fields_=[("dx",wintypes.LONG),("dy",wintypes.LONG),("mouseData",wintypes.DWORD),("dwFlags",wintypes.DWORD),("time",wintypes.DWORD),("dwExtraInfo",ctypes.c_size_t)]
class KEYBDINPUT(ctypes.Structure):
    _fields_=[("wVk",wintypes.WORD),("wScan",wintypes.WORD),("dwFlags",wintypes.DWORD),("time",wintypes.DWORD),("dwExtraInfo",ctypes.c_size_t)]
class HARDWAREINPUT(ctypes.Structure):
    _fields_=[("uMsg",wintypes.DWORD),("wParamL",wintypes.WORD),("wParamH",wintypes.WORD)]
class UNION(ctypes.Union):
    _fields_=[("mi",MOUSEINPUT),("ki",KEYBDINPUT),("hi",HARDWAREINPUT)]
class INPUT(ctypes.Structure):
    _fields_=[("type",wintypes.DWORD),("union",UNION)]
u.SendInput.argtypes=[wintypes.UINT,ctypes.POINTER(INPUT),ctypes.c_int]
u.SendInput.restype=wintypes.UINT
assert ctypes.sizeof(INPUT)==(40 if ctypes.sizeof(ctypes.c_void_p)==8 else 28)
def key(hwnd,vk):
    assert u.GetForegroundWindow()==hwnd
    scan=u.MapVirtualKeyW(vk,4);assert scan
    assert u.MapVirtualKeyW(scan,3)==vk,(vk,scan)
    flags=8|(1 if scan>>8==0xe0 else 0);assert scan>>8 in (0,0xe0)
    for f in (flags,flags|2):
        i=INPUT();i.type=1;i.union.ki=KEYBDINPUT(0,scan&255,f,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
        time.sleep(.18)
    time.sleep(.32)

def wait(p,predicate,seconds=180):
    for _ in range(seconds*2):
        if p.poll() is not None:raise RuntimeError(f"launcher exited {p.returncode}")
        result=predicate()
        if result:return result
        time.sleep(.5)
    raise RuntimeError("physical GUI wait timed out")
def read(p):
    return p.read_text(encoding="utf-8",errors="replace") if p.is_file() else ""
def query(filter):
    cmd="$OutputEncoding=[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);Get-CimInstance Win32_Process -Filter \""+filter+"\"|Select-Object ProcessId,ParentProcessId,ExecutablePath,CommandLine|ConvertTo-Json -Compress"
    t=subprocess.check_output(["powershell.exe","-NoProfile","-Command",cmd],encoding="utf-8",errors="strict")
    if not t.strip():return []
    j=json.loads(t);return j if isinstance(j,list) else [j]
def child(exe,wrapper):
    for r in query("Name='"+exe.name+"'"):
        if not r.get("ExecutablePath") or Path(r["ExecutablePath"]).resolve()!=exe.resolve():continue
        pid=int(r["ProcessId"]);ancestor=int(r["ParentProcessId"]);seen=set()
        while ancestor!=wrapper and ancestor not in seen:
            seen.add(ancestor);rr=query("ProcessId="+str(ancestor))
            if len(rr)!=1:break
            ancestor=int(rr[0]["ParentProcessId"])
        if ancestor==wrapper:
            assert "--techcraft-" not in r["CommandLine"] and "--qa-" not in r["CommandLine"]
            return pid
    return None
def hwnd_for(pid):
    found=[];CB=ctypes.WINFUNCTYPE(wintypes.BOOL,wintypes.HWND,wintypes.LPARAM)
    @CB
    def collect(h,l):
        owner=wintypes.DWORD();u.GetWindowThreadProcessId(h,ctypes.byref(owner))
        if owner.value==pid and u.IsWindowVisible(h):found.append(h);return False
        return True
    u.EnumWindows(collect,0)
    return found[0] if found else None
def focus(h):
    u.ShowWindowAsync(h,9);u.SetForegroundWindow(h);time.sleep(.4)
    if u.GetForegroundWindow()!=h:
        # Standard runner foreground permission nudge; no game mutation.
        u.keybd_event(18,0,0,0);u.keybd_event(18,0,2,0);u.SetForegroundWindow(h);time.sleep(.4)
    assert u.GetForegroundWindow()==h
    sw,sh=u.GetSystemMetrics(0),u.GetSystemMetrics(1)
    u.SetWindowPos(h,None,4,4,min(1040,sw-8),min(750,sh-8),0x44);time.sleep(.8)

def screenshot(h,path):
    assert u.GetForegroundWindow()==h
    rect=wintypes.RECT();p=wintypes.POINT();assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(p))
    w,height=rect.right-rect.left,rect.bottom-rect.top
    assert w>=400 and height>=300
    # Actual visible HWND pixels (not fixture or renderer test image).
    cmd=f"""Add-Type -AssemblyName System.Drawing
$b=New-Object Drawing.Bitmap({w},{height})
$g=[Drawing.Graphics]::FromImage($b)
$g.CopyFromScreen({p.x},{p.y},0,0,$b.Size)
$colors=New-Object 'System.Collections.Generic.HashSet[int]'
for($x=0;$x -lt {w};$x+=12){{for($y=0;$y -lt {height};$y+=12){{$null=$colors.Add($b.GetPixel($x,$y).ToArgb())}}}}
$b.Save('{str(path).replace("'","''")}',[Drawing.Imaging.ImageFormat]::Png)
$g.Dispose();$b.Dispose()
$colors.Count"""
    colors=int(subprocess.check_output(["powershell.exe","-NoProfile","-Command",cmd],text=True).strip())
    assert colors>=32 and plain(path).stat().st_size>1000,(path,colors)
    return sha(path)

def order(root):
    # Exact native shell.rs list_worlds comparator: save modified seconds,
    # then ASCII-fold name, then slug. All six selected names are ASCII.
    return sorted(ROWS,key=lambda r:(-int((root/"mundos"/r["slug"]/"mundo.dvxl").stat().st_mtime),r["name"].lower(),r["slug"]))
def save_map(root):
    return {r["slug"]:sha(root/"mundos"/r["slug"]/"mundo.dvxl") for r in ROWS}
def wait_path(p,stdout,marker,path,offset):
    def get():
        for line in read(stdout)[offset:].splitlines():
            if marker in line:
                value=line.split(marker,1)[1].strip()
                actual=Path(value);actual=actual if actual.is_absolute() else path.parents[2]/actual
                assert actual.resolve()==path.resolve(),(marker,actual,path)
                return True
        return False
    wait(p,get,240)
def enter(p,h,root,row,stdout,screens,label):
    before=save_map(root);offset=len(read(stdout));path=root/"mundos"/row["slug"]/"mundo.dvxl"
    key(h,13);time.sleep(1.4) # Title Play -> native Worlds
    for _ in range(6):key(h,38)
    index=order(root).index(row)
    for _ in range(index):key(h,40)
    screenshot(h,screens/(label+"-menu.png"))
    key(h,13);wait_path(p,stdout,"Mundo carregado de ",path,offset)
    time.sleep(7)
    screenshot(h,screens/(label+"-playing.png"))
    assert save_map(root)==before,"open unexpectedly modified save"
    offset=len(read(stdout))
    key(h,27);time.sleep(1.4);key(h,40);key(h,40);key(h,13)
    wait_path(p,stdout,"Mundo e jogador salvos em ",path,offset);time.sleep(2)
    screenshot(h,screens/(label+"-saved-title.png"))
    now=save_map(root)
    assert all(before[k]==now[k] for k in before if k!=row["slug"])
    print(f"COMPOSITE_RELEASE_PHYSICAL_ROOM_OK slug={row['slug']} native_rank={index} true_open_save_title=1",flush=True)

def run(root,out,env,rows,tag):
    stdout=out/(tag+"-stdout.log");log=root/"jogo.log"
    exe=root/EXE;digest=sha(exe)
    if log.exists():log.rename(out/(tag+"-prior-game.log"))
    with stdout.open("xb") as f:
        p=subprocess.Popen(["cmd.exe","/d","/c","Jogar-Modelos.cmd"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
        try:
            wait(p,lambda:"COMPOSITE_LAUNCHER_PREFLIGHT_OK updater_exact_off=1" in read(stdout),60)
            wait(p,lambda:"primeiro frame apresentado" in read(log),240)
            pid=wait(p,lambda:child(exe,p.pid),90);h=wait(p,lambda:hwnd_for(pid),90);focus(h)
            title=screenshot(h,out/(tag+"-title.png"))
            for n,row in enumerate(rows):enter(p,h,root,row,stdout,out,f"{tag}-{n}")
            assert u.PostMessageW(h,0x0010,0,0)
            p.wait(timeout=45);assert p.returncode==0
        except Exception:
            print("COMPOSITE_RELEASE_FAILED_STDOUT\n"+read(stdout),flush=True)
            print("COMPOSITE_RELEASE_FAILED_GAME_LOG\n"+read(log),flush=True)
            raise
        finally:
            if p.poll() is None:
                subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],capture_output=True);p.wait(timeout=20)
    s=read(log);assert "gpu: erro nao capturado" not in s and "gpu: device perdido" not in s and "TECHCRAFT_LAUNCH_ROOT_REFUSED" not in s
    assert "texturas externas:" in s and "carregado:" in s and "textures.zip" in s
    assert sha(exe)==digest
    copy(log,out/(tag+"-game.log"))
    print(f"COMPOSITE_RELEASE_PHYSICAL_PROCESS_OK tag={tag} same_pid={pid} rows={len(rows)} clean_close=1 title_sha={title}",flush=True)

def guard_negatives(root,out,env):
    # Exercise the SAME delivered .cmd on an isolated extracted clone.
    # Restore exact bytes before the first positive physical launch.
    before=inventory(root)
    manifest=root/"manifesto-modelos.json";backup=out/"guard-manifest-saved.json"
    updater=root/"atualizador.txt";updater_bytes=updater.read_bytes()
    assert updater_bytes==b"off\n"
    def rejected(tag,marker):
        path=out/(tag+"-guard-stdout.log")
        with path.open("xb") as f:
            p=subprocess.Popen(["cmd.exe","/d","/c","Jogar-Modelos.cmd"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
            try:p.wait(timeout=30)
            finally:
                if p.poll() is None:
                    subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],capture_output=True);p.wait(timeout=20)
        data=read(path);print(data,flush=True)
        assert p.returncode==1 and marker in data and "COMPOSITE_LAUNCHER_PREFLIGHT_OK" not in data,(tag,p.returncode,data)
        assert not (root/"jogo.log").exists(),"negative guard started player"
    manifest.rename(backup)
    try:rejected("missing-manifest","COMPOSITE_LAUNCHER_REFUSED manifest")
    finally:backup.rename(manifest)
    for tag,b in (("updater-extra",b"off\nextra\n"),("updater-crlf",b"off\r\n")):
        try:
            updater.write_bytes(b)
            rejected(tag,"COMPOSITE_LAUNCHER_REFUSED updater_exact_bytes")
        finally:updater.write_bytes(updater_bytes)
    assert inventory(root)==before
    print("COMPOSITE_LAUNCHER_NEGATIVE_GUARDS_OK missing_manifest=1 updater_extra=1 updater_crlf=1 exact_restore=1",flush=True)

def main(archive,work,on,off):
    assert os.name=="nt";work.mkdir()
    for art in ("local","absent"):
        case=work/art;case.mkdir();root=extract(archive,case/"extracted")
        # Deliberately hostile inherited QA flags point at an isolated
        # synthetic personal sentinel. No actual user filesystem touched.
        outside=case/"outside-personal";outside.mkdir();(outside/"mundos").mkdir()
        write(outside/"mundos"/"personal-save.dvxl",b"PERSONAL SENTINEL NOT A REAL USER SAVE")
        write(outside/"atualizador.txt",b"outside untouched\n")
        env=clean_env(case)
        env.update(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(outside),
            TECHCRAFT_QA_END_NATIVO_ROOT=str(outside),TECHCRAFT_BREJO="1",
            TECHCRAFT_NASCENTES_NOVO_MUNDO="1",TECHCRAFT_NASCENTES_RUNTIME_SESSION="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
        before=inventory(outside);external_appdata=inventory(case/"empty-appdata")
        pack=root/"textures.zip";digest=synthetic(pack,art=="local")
        # Auto-detection in local case; explicit ordinary selection in
        # absent case. The delivered launcher must preserve either.
        if art=="absent":env["TEXTURAS_MINECRAFT"]=str(pack)
        out=case/"evidence";out.mkdir()
        guard_negatives(root,out,env)
        assert inventory(outside)==before and sha(pack)==digest
        run(root,out,env,ROWS+[ROWS[0]],art+"-same-app")
        run(root,out,env,ROWS,art+"-cold")
        assert sha(pack)==digest and inventory(outside)==before and inventory(case/"empty-appdata")==external_appdata
        # Read actual optimized-exe saves using native current and rig-off
        # readers on this disposable copy, never distribute test binaries.
        write(root/PRIVATE,PRIVATE_BYTES)
        reader_env=clean_env(case);reader_env["TEXTURAS_MINECRAFT"]=str(pack)
        for label,reader in (("current",on),("prior",off)):
            ex=root/(label+"-reader.exe");copy(reader,ex)
            msg=process(ex,"approved_composite_package_reader",root,dict(reader_env,COMPOSITE_PACKAGE_READER="release"),out/(label+"-reader.log"))
            assert "COMPOSITE_PACKAGE_READER_OK" in msg
        assert inventory(outside)==before and sha(pack)==digest
        assert {p.name for p in (root/"mundos").iterdir()}=={r["slug"] for r in ROWS}
        print(f"COMPOSITE_RELEASE_EXTRACTED_OK art={art} all_six_same_app=6 all_six_cold=6 inherited_flags_cleared=1 outside_unchanged=1",flush=True)
if __name__=="__main__":main(*(Path(x).resolve() for x in sys.argv[1:]))
