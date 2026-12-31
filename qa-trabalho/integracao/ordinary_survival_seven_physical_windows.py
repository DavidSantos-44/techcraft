"""Private Windows optimized release-foreground initial room/settings gate.
R10 native helper provenance: b4f78fdc4dadc46e8ecc4bf0b8c80003f63445a3,
approved_native_visual_windows_gui.py blob b15a6ef907d497c3b18f961fd302322da744bde1.
No package delivery, no synthetic player input state, no external media.
"""
import ctypes,hashlib,json,os,re,subprocess,sys,time,stat,shutil,struct,zlib
import ordinary_seven_world_menu as menu7
import ordinary_seven_menu_safe as safe_menu
from ctypes import wintypes
from pathlib import Path

PRODUCT="TechCraft-Sobrevivencia-Teste"
EXE=PRODUCT+".exe"
CMD="Jogar-Sobrevivencia-Teste.cmd"
MANIFEST="manifesto-sobrevivencia-teste.json"
ROOT_MARKER="qa-survival-infestation-root.txt"
ROOT_SIGN=b"TECHCRAFT SURVIVAL INFESTATION AUTHOR 1\n"
SLUGS=["01-fome","02-pacifico","03-nado","04-toque-suave","05-prata-tijolos","06-prata-musgo","07-magma"]
NAMES=list(menu7.NAMES)
SEVEN_AUTHOR_SHA="3b4d24500d1e6b6801908ac7473991e074d497c7"
SEVEN_INITIAL_MANIFEST="03cae36c2610f84d26819313849fb35fb0280ee2ed81da7511dd3f0968ac0861"
OLD_AUTHOR_PARENT="32d27ae261515fc42c60cc78fe0d7124ea11b103"
ROWS=[{"slug":slug,"name":name,"seed":197} for slug,name in zip(SLUGS,NAMES)]
DIFFICULTIES=["pacifico","facil","normal","dificil"]
R2_SHA="731f62dfb34a6a458153e6bf6627d3eb6d998e50"
R2_INITIAL_MANIFEST="e5348400e85068c0c2e3e6071b259653f7820be2d365bb2ee410056fb51fb616"
def sha(p):
    h=hashlib.sha256()
    with p.open("rb") as f:
        for b in iter(lambda:f.read(1024*1024),b""):h.update(b)
    return h.hexdigest()
def plain(p,dir=False):
    st=p.lstat();assert not p.is_symlink() and not getattr(st,"st_file_attributes",0)&0x400,p
    assert (stat.S_ISDIR(st.st_mode) if dir else stat.S_ISREG(st.st_mode)),p
    return p
def write(p,b):
    with p.open("xb") as f:f.write(b)
def copy(src,dst):
    plain(src)
    with src.open("rb") as f,dst.open("xb") as g:shutil.copyfileobj(f,g)
    assert sha(src)==sha(dst)
def inventory(root):
    plain(root,True);out={};seen=set()
    for base,dirs,files in os.walk(root,followlinks=False):
        b=Path(base);plain(b,True)
        for n in dirs:plain(b/n,True)
        for n in files:
            p=plain(b/n);k=p.relative_to(root).as_posix()
            assert k.casefold() not in seen;seen.add(k.casefold())
            out[k]={"size":p.stat().st_size,"sha256":sha(p)}
    return out
def dirs(root):
    actual=set()
    for b,ds,fs in os.walk(root,followlinks=False):
        for n in ds:
            p=plain(Path(b)/n,True);actual.add(p.relative_to(root).as_posix())
    return actual
def copytree_exact(src,dst):
    before=inventory(src);expected_dirs=dirs(src);dst.mkdir()
    for d in sorted(expected_dirs,key=lambda x:(x.count("/"),x)):(dst/d).mkdir()
    for k in before:copy(src/k,dst/k)
    assert inventory(dst)==before and dirs(dst)==expected_dirs
def clean_env(work):
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper() not in ("TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT")}
    for n in ("empty-java","empty-appdata"):(work/n).mkdir()
    env.update(MINECRAFT_HOME=str(work/"empty-java"),APPDATA=str(work/"empty-appdata"),
        TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1")
    return env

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
u.SetCursorPos.argtypes=[ctypes.c_int,ctypes.c_int]
u.SetCursorPos.restype=wintypes.BOOL
u.GetCursorPos.argtypes=[ctypes.POINTER(wintypes.POINT)]
u.GetCursorPos.restype=wintypes.BOOL
u.GetAsyncKeyState.argtypes=[ctypes.c_int]
u.GetAsyncKeyState.restype=ctypes.c_short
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
    # A generic VK can map to a nonextended keypad scan (R1 actual
    # Down -> 0x50). Winit dispatches PhysicalKey::Code, so the four
    # dedicated navigation arrows require their E0 prefix instead.
    arrows={37:0xe04b,38:0xe048,39:0xe04d,40:0xe050}
    if vk in arrows:
        extended=arrows[vk];base=extended&255
        assert scan in (base,extended),(vk,scan,extended)
        base_reverse=u.MapVirtualKeyW(base,3)
        reverse=u.MapVirtualKeyW(extended,3)
        assert reverse==vk,(vk,extended,reverse)
        print(f"SURV_PHYSICAL_ARROW_MAPPING vk={vk} mapped={scan:x} base={base:x} base_reverse={base_reverse} extended={extended:x} reverse={reverse}",flush=True)
        scan=extended
    flags=8|(1 if scan>>8==0xe0 else 0);assert scan>>8 in (0,0xe0)
    if vk in arrows:assert flags==9 and (flags|2)==11
    assert not u.GetAsyncKeyState(vk)&0x8000,("key already held",vk)
    def emit(f):
        i=INPUT();i.type=1;i.union.ki=KEYBDINPUT(0,scan&255,f,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
    emit(flags)
    try:
        time.sleep(.18);assert u.GetForegroundWindow()==hwnd and u.GetAsyncKeyState(vk)&0x8000
    finally:emit(flags|2)
    time.sleep(.32);assert u.GetForegroundWindow()==hwnd and not u.GetAsyncKeyState(vk)&0x8000
    print(f"SURV_PHYSICAL_KEY_OK vk={vk} scan={scan:x} async_down_up=1",flush=True)
    if vk in arrows:print(f"SURV_PHYSICAL_ARROW_INPUT_OK vk={vk} scan={scan:x} flags=9/11 async_down_up=1 foreground=1",flush=True)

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

def native_gold(row):
    # Native COLOR_GOLD inner diamond. Same geometry/color threshold
    # independently observed on R8/R9 Title and R8 Worlds screenshots.
    return all(r>=200 and g>=160 and b<=180 and r>g and g-b>=25 for r,g,b in row)

def screenshot(h,path,menu=False,pause=False,title=False,readiness=False):
    assert sum((menu,pause,title))<=1 and (not readiness or menu)
    assert u.GetForegroundWindow()==h
    rect=wintypes.RECT();p=wintypes.POINT();assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(p))
    w,height=rect.right-rect.left,rect.bottom-rect.top
    assert w>=400 and height>=300
    # Native shell.rs world_row_rects: width=clamp(1.62/aspect,.66,1.84),
    # top=.56, row_h=.135, gap=.020 in NDC. Sample inside the right edge,
    # outside the fitted text. Active push_card fill is green; normal and
    # hover are blue. Ambiguous pixels are a failed observation, not rank.
    sampling=""
    if menu:
        width=max(.66,min(1.84,1.62/(w/height)))
        x=int(w*(1+width/2)/2-.007*height)
        sampling="$samples=@()\n"
        for i in range(6):
            y=int(height*(.25375+.0775*i))
            for dx in (-2,0,2):
                for dy in (-3,0,3):
                    sampling+=f'$px=$b.GetPixel({x+dx},{y+dy});$samples+="$($px.R),$($px.G),$($px.B)"\n'
        if readiness:
            # Additional selected-card diamond witness, not a relaxation
            # of the original six-card right-edge color classifier.
            aspect=w/height
            diamond=round(w*(1-width/2+.030/aspect)/2)
            assert height*.014/2>3.,("world diamond too small",w,height)
            for i in range(6):
                y=round(height*(.25375+.0775*i))
                for dx in (-1,0,1):
                    for dy in (-1,0,1):
                        sampling+=f'$px=$b.GetPixel({diamond+dx},{y+dy});$samples+="$($px.R),$($px.G),$($px.B)"\n'
        sampling+="Write-Output ($samples -join ';')\n"
    elif title:
        # Native title_buttons_with_update, updater off: four cards,
        # width=clamp(1.28/aspect,.42,1.84), h=.125 gap=.042 top=.175.
        # Right-edge body samples avoid fitted text, selected Jogar has
        # a native gold right-side diamond at x1+.034/aspect.
        aspect=w/height;width=max(.42,min(1.84,1.28/aspect))
        x=int(w*(1+width/2)/2-.012*height)
        diamond=round(w*(1+width/2+.034/aspect)/2)
        assert height*.015/2>3.,("title diamond too small",w,height)
        sampling="$samples=@()\n"
        for i in range(4):
            y=round(height*(.44375+.0835*i))
            for dx in (-2,0,2):
                for dy in (-2,0,2):
                    sampling+=f'$px=$b.GetPixel({x+dx},{y+dy});$samples+="$($px.R),$($px.G),$($px.B)"\n'
        for i in range(4):
            y=round(height*(.44375+.0835*i))
            for dx in (-1,0,1):
                for dy in (-1,0,1):
                    sampling+=f'$px=$b.GetPixel({diamond+dx},{y+dy});$samples+="$($px.R),$($px.G),$($px.B)"\n'
        sampling+="Write-Output ($samples -join ';')\n"
    elif pause:
        # Native centered_buttons: 3 enabled cards, width=clamp(1.02/aspect,.36,1.84),
        # h=.11, gap=.035, top=.10. Body samples avoid bevel and fitted text.
        # Native right diamond center is x1+.034/aspect and uses white
        # only for an unselected, actually hovered button.
        aspect=w/height;width=max(.36,min(1.84,1.02/aspect))
        x=int(w*(1+width/2)/2-.012*height)
        # Round to the closest pixel so each 3x3 diamond sample stays
        # inside its native .010 vertical-radius white inner diamond.
        assert height*.010/2>3.,("pause diamond too small",w,height)
        diamond=round(w*(1+width/2+.034/aspect)/2)
        sampling="$samples=@()\n"
        for sample_x,deltas in ((x,(-2,0,2)),(diamond,(-1,0,1))):
            for i in range(3):
                y=round(height*(.4775+.0725*i))
                for dx in deltas:
                    for dy in deltas:
                        sampling+=f'$px=$b.GetPixel({sample_x+dx},{y+dy});$samples+="$($px.R),$($px.G),$($px.B)"\n'
        sampling+="Write-Output ($samples -join ';')\n"
    # Actual visible HWND pixels (not fixture or renderer test image).
    cmd=f"""Add-Type -AssemblyName System.Drawing
$b=New-Object Drawing.Bitmap({w},{height})
$g=[Drawing.Graphics]::FromImage($b)
$g.CopyFromScreen({p.x},{p.y},0,0,$b.Size)
$colors=New-Object 'System.Collections.Generic.HashSet[int]'
for($x=0;$x -lt {w};$x+=12){{for($y=0;$y -lt {height};$y+=12){{$null=$colors.Add($b.GetPixel($x,$y).ToArgb())}}}}
$b.Save('{str(path).replace("'","''")}',[Drawing.Imaging.ImageFormat]::Png)
$colors.Count
{sampling}
$g.Dispose();$b.Dispose()"""
    result=subprocess.check_output(["powershell.exe","-NoProfile","-Command",cmd],text=True,timeout=30).strip().splitlines()
    colors=int(result[0]);assert colors>=32 and plain(path).stat().st_size>1000,(path,colors)
    digest=sha(path)
    if not(menu or pause or title):return digest
    assert len(result)==2,(path,result)
    pixels=[tuple(map(int,x.split(","))) for x in result[1].split(";")]
    assert len(pixels)==(72 if title else 108 if readiness else 54) and all(len(p)==3 and all(0<=v<=255 for v in p) for p in pixels)
    def category(rgb):
        r,g,b=rgb
        if g-r>=20 and g-b>=20:return "active"
        if b-g>=12 and g-r>=12:return "blue" # includes hover
        return "ambiguous"
    if title:
        rows=[{category(p) for p in pixels[i*9:(i+1)*9]} for i in range(4)]
        golds=[native_gold(pixels[(i+4)*9:(i+5)*9]) for i in range(4)]
        correct=rows.count({"active"})==1 and rows.count({"blue"})==3
        selected=rows.index({"active"}) if correct else None
        correct=correct and golds.count(True)==1 and golds[selected]
        print(f"SURV_PHYSICAL_TITLE_PIXELS file={path.name} rows={rows} golds={golds} samples={pixels}",flush=True)
        return digest,selected if correct else None
    if pause:
        body=[pixels[i*9:(i+1)*9] for i in range(3)]
        diamonds=[pixels[(i+3)*9:(i+4)*9] for i in range(3)]
        rows=[{category(p) for p in row} for row in body]
        print(f"COMPOSITE_PHYSICAL_PAUSE_PIXELS file={path.name} rows={rows} body={body} diamonds={diamonds}",flush=True)
        return digest,rows,body,diamonds
    rows=[{category(p) for p in pixels[i*9:(i+1)*9]} for i in range(6)]
    print(f"COMPOSITE_PHYSICAL_WORLD_CARD_COLORS file={path.name} rows={rows} samples={pixels}",flush=True)
    correct=rows.count({"active"})==1 and rows.count({"blue"})==5
    if readiness:
        golds=[native_gold(pixels[(i+6)*9:(i+7)*9]) for i in range(6)]
        selected=rows.index({"active"}) if correct else None
        correct=correct and golds.count(True)==1 and golds[selected]
        print(f"COMPOSITE_PHYSICAL_WORLDS_READY_PIXELS file={path.name} selected={selected} golds={golds} exact_pattern={correct}",flush=True)
        return digest,selected if correct else None
    assert correct,(path,rows)
    return digest,rows.index({"active"})

def click_world_row(h,row):
    assert 0<=row<6 and u.GetForegroundWindow()==h
    rect=wintypes.RECT();origin=wintypes.POINT()
    assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(origin))
    w,height=rect.right-rect.left,rect.bottom-rect.top
    x=origin.x+w//2;y=origin.y+int(height*(.25375+.0775*row))
    assert u.SetCursorPos(x,y);time.sleep(.4)
    actual=wintypes.POINT();assert u.GetCursorPos(ctypes.byref(actual)) and (actual.x,actual.y)==(x,y)
    assert not u.GetAsyncKeyState(1)&0x8000
    def emit(flag):
        assert u.GetForegroundWindow()==h
        i=INPUT();i.type=0;i.union.mi=MOUSEINPUT(0,0,0,flag,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
    emit(2)
    try:
        time.sleep(.18);assert u.GetForegroundWindow()==h and u.GetAsyncKeyState(1)&0x8000
    finally:emit(4)
    time.sleep(.18);assert not u.GetAsyncKeyState(1)&0x8000
    time.sleep(.7)
    print(f"COMPOSITE_PHYSICAL_WORLD_ROW_CLICK row={row} cursor={x},{y}",flush=True)
def save_map(root):
    return {r["slug"]:sha(root/"mundos"/r["slug"]/"mundo.dvxl") for r in ROWS}
def wait_path(p,stdout,marker,path,offset):
    def get():
        step_log=read(stdout)[offset:]
        assert "Você morreu." not in step_log,"native player died before requested physical transition"
        for line in step_log.splitlines():
            if marker in line:
                value=line.split(marker,1)[1].strip()
                actual=Path(value);actual=actual if actual.is_absolute() else path.parents[2]/actual
                assert actual.resolve()==path.resolve(),(marker,actual,path)
                return True
        return False
    wait(p,get,240)

def physical_escape_once(h):
    # Same native physical scan path as prior keys, plus actual OS
    # async transition witness used in the accepted Bow physical proof.
    vk=27;assert u.GetForegroundWindow()==h
    assert not (u.GetAsyncKeyState(vk)&0x8000),"Escape already held"
    scan=u.MapVirtualKeyW(vk,4);assert scan==0x01 and u.MapVirtualKeyW(scan,3)==vk
    def emit(flags):
        i=INPUT();i.type=1;i.union.ki=KEYBDINPUT(0,scan,flags,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
    emit(8)
    try:
        time.sleep(.18)
        assert u.GetForegroundWindow()==h and u.GetAsyncKeyState(vk)&0x8000,"OS Escape press not observed"
    finally:
        emit(10)
    time.sleep(.32)
    assert u.GetForegroundWindow()==h and not(u.GetAsyncKeyState(vk)&0x8000),"OS Escape release not observed"
    print("COMPOSITE_PHYSICAL_ESCAPE_OK scan=01 reverse=27 flags=8/10 async_down_up=1 foreground=1 queued=2",flush=True)

def pause_pointer(h,fx,fy):
    assert u.GetForegroundWindow()==h
    rect=wintypes.RECT();origin=wintypes.POINT()
    assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(origin))
    x=origin.x+int((rect.right-rect.left)*fx)
    y=origin.y+int((rect.bottom-rect.top)*fy)
    assert u.SetCursorPos(x,y);time.sleep(.4)
    actual=wintypes.POINT()
    assert u.GetCursorPos(ctypes.byref(actual)) and (actual.x,actual.y)==(x,y) and u.GetForegroundWindow()==h
    return x,y

def observe_pause(h,screens,label,phase,baseline=None):
    # Only observe, never repeat a key/click. A stale/ambiguous real
    # presentation fails after bounded samples and retains every PNG.
    def median(row,channel):
        return sorted(p[channel] for p in row)[len(row)//2]
    def white(row):
        return all(min(rgb)>=180 for rgb in row)
    for attempt in range(6):
        digest,rows,body,diamonds=screenshot(h,screens/(f"{label}-pause-{phase}-{attempt}.png"),pause=True)
        correct=rows==[{"active"},{"blue"},{"blue"}]
        if correct and phase=="clear":
            correct=not white(diamonds[2])
        if correct and phase=="target":
            assert baseline is not None
            old_body,old_diamonds=baseline
            # Native hover is brighter blue (G/B both increase), plus
            # a white right-side diamond absent in the clear observation.
            correct=(not white(old_diamonds[2]) and white(diamonds[2])
                and all(median(body[2],c)-median(old_body[2],c)>=8 for c in (1,2)))
        if correct:
            print(f"COMPOSITE_PHYSICAL_PAUSE_OBSERVED phase={phase} selected=0 target=2 sha={digest} attempt={attempt} verified_native_pixels=1",flush=True)
            return body,diamonds
        time.sleep(.5)
    raise AssertionError(f"actual pause presentation/hover ambiguous: {label} phase={phase}; no further input")

def click_pause_save_once(h,cursor):
    assert u.GetForegroundWindow()==h
    rect=wintypes.RECT();origin=wintypes.POINT()
    assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(origin))
    expected=(origin.x+(rect.right-rect.left)//2,origin.y+int((rect.bottom-rect.top)*.6225))
    assert cursor==expected,"pause target moved since hover observation"
    actual=wintypes.POINT();assert u.GetCursorPos(ctypes.byref(actual)) and (actual.x,actual.y)==cursor
    def emit(flag):
        i=INPUT();i.type=0;i.union.mi=MOUSEINPUT(0,0,0,flag,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
    emit(2)
    try:
        time.sleep(.18)
        assert u.GetForegroundWindow()==h
    finally:
        emit(4)
    time.sleep(.7)
    print(f"COMPOSITE_PHYSICAL_PAUSE_SAVE_CLICK verified_hover=1 one_click=1 cursor={cursor[0]},{cursor[1]}",flush=True)

def observed_save_title(p,h,stdout,path,offset,screens,label):
    try:
        physical_escape_once(h)
        observe_pause(h,screens,label,"initial")
        # Move clear of all three native cards first, no click; then
        # hover exact SaveAndTitle center and prove the native state.
        pause_pointer(h,.10,.40)
        clear=observe_pause(h,screens,label,"clear")
        target=pause_pointer(h,.50,.6225)
        observe_pause(h,screens,label,"target",clear)
        click_pause_save_once(h,target)
        screenshot(h,screens/(label+"-post-save-click.png"))
        wait_path(p,stdout,"Mundo e jogador salvos em ",path,offset)
    except Exception:
        # Preserve actual final screen, including an engine error screen,
        # before parent kills the isolated process. Never submit again.
        try:
            if p.poll() is None and u.GetForegroundWindow()==h:
                screenshot(h,screens/(label+"-pause-final-failure.png"))
            else:
                print(f"COMPOSITE_PHYSICAL_PAUSE_FAILURE_CAPTURE_UNAVAILABLE launcher={p.poll()} foreground={u.GetForegroundWindow()==h}",flush=True)
        except Exception as err:
            print(f"COMPOSITE_PHYSICAL_PAUSE_FAILURE_CAPTURE_ERROR {err}",flush=True)
        raise


def physical_play_enter_once(h):
    vk=13;assert u.GetForegroundWindow()==h
    assert not(u.GetAsyncKeyState(vk)&0x8000),"Enter already held before Title transition"
    scan=u.MapVirtualKeyW(vk,4);assert scan==0x1c and u.MapVirtualKeyW(scan,3)==vk
    def emit(flags):
        i=INPUT();i.type=1;i.union.ki=KEYBDINPUT(0,scan,flags,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
    emit(8)
    try:
        time.sleep(.18)
        assert u.GetForegroundWindow()==h and u.GetAsyncKeyState(vk)&0x8000,"OS Title Enter press not observed"
    finally:
        emit(10)
    time.sleep(.32)
    assert u.GetForegroundWindow()==h and not(u.GetAsyncKeyState(vk)&0x8000),"OS Title Enter release not observed"
    print("COMPOSITE_PHYSICAL_TITLE_ENTER_OK scan=1c reverse=13 flags=8/10 async_down_up=1 foreground=1 queued=2 one_submit=1",flush=True)

def observe_worlds(h,screens,label):
    for attempt in range(6):
        digest,selected=screenshot(h,screens/(f"{label}-worlds-ready-{attempt}.png"),menu=True,readiness=True)
        if selected is not None:
            print(f"COMPOSITE_PHYSICAL_WORLDS_READY selected={selected} six_cards_exact=1 gold_diamond=1 sha={digest} attempt={attempt}",flush=True)
            return
        time.sleep(.5)
    raise AssertionError(f"actual Worlds presentation ambiguous: {label}; no further input")

# wgpu 22.1.0 invokes the registered callback on Device::drop. The
# renderer records every callback at ERRO, including that clean terminal
# notification. Only the identical native terminal sequence is admitted;
# live errors, another reason, or an incomplete/changed log are fatal.
LOOP_END="event loop encerrado sem erro de inicializacao"
DROP_END="gpu: device perdido (Dropped): Device dropped."
NORMAL_END="encerramento normal"
DIAG_LINE=re.compile(r"\[unix=([0-9]+) \+([0-9]+)\.([0-9]{3})s\] \[(INFO|ERRO|AVISO)\] (.*)")
def diagnostic_lines(raw):
    assert raw and raw.endswith(b"\n"),"missing or incomplete diagnostic bytes"
    text=raw.decode("utf-8","strict").replace("\r\n","\n")
    assert "\r" not in text
    return text[:-1].split("\n")
def native_diag(line):
    m=DIAG_LINE.fullmatch(line)
    assert m is not None,("not an exact complete native diagnostic line",line)
    unix,seconds,fraction,level,msg=m.groups()
    return int(unix),1000*int(seconds)+int(fraction),level,msg
def preclose_guard(raw):
    lines=diagnostic_lines(raw)
    forbidden=("[ERRO]","gpu: erro nao capturado","gpu: device perdido","TECHCRAFT_LAUNCH_ROOT_REFUSED","Você morreu.",LOOP_END,NORMAL_END)
    assert not any(token in line for token in forbidden for line in lines),"pre-close live error, death, root refusal or premature termination"
    records=[native_diag(line) for line in lines if line.startswith("[unix=")]
    assert records,"native diagnostics absent before close"
    return max(r[0] for r in records),max(r[1] for r in records)
def terminal_suffix(before,after):
    last_unix,last_elapsed=preclose_guard(before)
    assert after.startswith(before),"raw pre-close log prefix changed"
    records=[native_diag(line) for line in diagnostic_lines(after[len(before):])]
    payload=[(r[2],r[3]) for r in records]
    assert payload in ([("INFO",LOOP_END),("INFO",NORMAL_END)],
        [("INFO",LOOP_END),("ERRO",DROP_END),("INFO",NORMAL_END)]),("unrecognized terminal diagnostic sequence",payload)
    for unix,elapsed,level,msg in records:
        assert unix>=last_unix and elapsed>last_elapsed,("nonmonotonic terminal diagnostic",unix,elapsed,last_unix,last_elapsed)
        last_unix,last_elapsed=unix,elapsed
    return records
def verify_shutdown_pair(pre_game,post_game,pre_stdout,post_stdout):
    game=terminal_suffix(pre_game,post_game)
    stdout=terminal_suffix(pre_stdout,post_stdout)
    assert game==stdout,"file and process terminal diagnostic sequences differ"
    assert post_game[len(pre_game):]==post_stdout[len(pre_stdout):],"raw terminal diagnostic bytes differ"
    return len(game)==3
def shutdown_policy_self_test():
    # Pure classifier controls; no executable or external artifact is
    # needed in CI for these refusals. Actual historical log replay is
    # independent QA evidence, not a retroactive pass for an old run.
    prefix=b"[unix=100 +1.000s] [INFO] actual frame fixture\n"
    begin=b"[unix=102 +2.000s] [INFO] event loop encerrado sem erro de inicializacao\n"
    dropped=b"[unix=102 +2.100s] [ERRO] gpu: device perdido (Dropped): Device dropped.\n"
    end=b"[unix=102 +2.200s] [INFO] encerramento normal\n"
    suffix=begin+dropped+end
    assert verify_shutdown_pair(prefix,prefix+suffix,prefix,prefix+suffix)
    assert not verify_shutdown_pair(prefix,prefix+begin+end,prefix,prefix+begin+end)
    refuses=[
        (prefix+dropped,prefix+dropped+begin+end), # live/premature drop
        (prefix+b"TECHCRAFT_LAUNCH_ROOT_REFUSED Flags\n",prefix+b"TECHCRAFT_LAUNCH_ROOT_REFUSED Flags\n"+suffix),
        (prefix+b"[unix=101 +1.100s] [ERRO] gpu: erro nao capturado do wgpu: validation\n",prefix+b"[unix=101 +1.100s] [ERRO] gpu: erro nao capturado do wgpu: validation\n"+suffix),
        (prefix,prefix+begin+dropped.replace(b"Dropped",b"Unknown")+end),
        (prefix,prefix+begin+dropped.replace(b"Device dropped.",b"Device is dying.")+end),
        (prefix,prefix+begin+dropped+dropped+end),
        (prefix,prefix+dropped+begin+end),
        (prefix,prefix+begin+dropped),
        (prefix,prefix+begin+dropped+b"extra\n"+end),
        (prefix,prefix+begin+dropped.replace(b"+2.100s",b"+1.900s")+end),
        (prefix,prefix+begin+dropped.replace(b"unix=102",b"unix=99")+end),
        (prefix,prefix+begin+dropped+end+b"extra\n"),
        (prefix,prefix.replace(b"actual",b"edited")+suffix),
        (prefix,prefix+begin+dropped+end.rstrip(b"\n")),
    ]
    for before,after in refuses:
        try:terminal_suffix(before,after)
        except AssertionError:pass
        else:raise AssertionError("terminal policy negative unexpectedly accepted")
    try:verify_shutdown_pair(prefix,prefix+suffix,prefix,prefix+begin+end)
    except AssertionError:pass
    else:raise AssertionError("different file/stdout terminal sequences accepted")
    try:verify_shutdown_pair(prefix,prefix+suffix,prefix,prefix+suffix.replace(b"\n",b"\r\n"))
    except AssertionError:pass
    else:raise AssertionError("different raw terminal bytes accepted")
    print(f"COMPOSITE_SHUTDOWN_POLICY_CONTROL_OK exact_positive=2 refusals={len(refuses)+2} no_live_error_waiver=1",flush=True)
def preclose_exact_paths(raw,root,rows):
    wanted=[]
    for row in rows:
        path=(root/"mundos"/row["slug"]/"mundo.dvxl").resolve()
        wanted.extend((("Mundo carregado de ",path),("Mundo e jogador salvos em ",path)))
    actual=[]
    for line in diagnostic_lines(raw):
        for marker in ("Mundo carregado de ","Mundo e jogador salvos em "):
            if line.startswith(marker):
                path=Path(line[len(marker):].strip())
                actual.append((marker,(path if path.is_absolute() else root/path).resolve()))
    assert actual==wanted,("physical native load/save pair order changed",actual,wanted)


def native_args(args):
    normalized=[str(x) for x in args]
    assert not any(x.startswith("--") for x in normalized)
    return normalized

def native_read(exe,args,env):
    normalized=native_args(args)
    r=subprocess.run([str(exe),*normalized],cwd=exe.parent,env=env,capture_output=True,encoding="utf-8",errors="strict",timeout=60)
    assert r.returncode==0,(r.returncode,r.stdout,r.stderr)
    if r.stderr:
        # Native pure UI geometry calls hud_sprites; with local assets
        # explicitly off it emits this single known INFO diagnostic.
        # Other modes and all other/extra stderr remain refused.
        assert normalized and normalized[0]=="ui" and env.get("TEXTURAS_MINECRAFT")=="off",r.stderr
        assert re.fullmatch(r"\[unix=[0-9]+ \+[0-9]+\.[0-9]{3}s\] \[INFO\] texturas externas: desligadas pelo ambiente; usando arte procedural\n",r.stderr),r.stderr
        print(r.stderr,end="",flush=True)
        print("SURV_PHYSICAL_NATIVE_UI_OFF_INFO_OK exact_single_line=1 exit0=1",flush=True)
    return r.stdout

UI_CACHE={}
def geometry(h,on,env):
    rect=wintypes.RECT();assert u.GetClientRect(h,ctypes.byref(rect))
    w,ht=rect.right-rect.left,rect.bottom-rect.top
    assert w>=800 and ht>=600
    if (w,ht) not in UI_CACHE:
        raw=native_read(on,["ui",w,ht],env)
        rows=[];diff=[];heart=[];cross=[]
        for line in raw.splitlines():
            p=line.split()
            if p[0]=="ROWPOINT":rows.append(tuple(map(int,p[1:])))
            elif p[0]=="DIFFPOINT":diff.append(tuple(map(int,p[1:])))
            elif p[0]=="HEARTPOINT":heart.append((int(p[1]),int(p[2]),tuple(map(float,p[3:]))))
            elif p[0]=="CROSSPOINT":cross.append(tuple(map(int,p[1:])))
            elif p[0]!="SURV_PHYSICAL_UI_GEOMETRY_OK":raise AssertionError(line)
        assert "SURV_PHYSICAL_UI_GEOMETRY_OK" in raw and len(rows)==33 and len(heart)>=4 and len(cross)>=4
        assert sum(m==15 for x,y,m in diff)>=4
        UI_CACHE[w,ht]=(rows,diff,heart,cross)
    return UI_CACHE[w,ht]

def actual_samples(h,out,label,points):
    assert u.GetForegroundWindow()==h
    rect=wintypes.RECT();p=wintypes.POINT();assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(p))
    w,ht=rect.right-rect.left,rect.bottom-rect.top
    assert all(0<=x<w and 0<=y<ht for x,y in points)
    source=out/(label+"-points.txt");png=out/(label+".png");samples=out/(label+"-pixels.txt")
    write(source,("\n".join(f"{x},{y}" for x,y in points)+"\n").encode("ascii"))
    esc=lambda q:str(q).replace("'","''")
    cmd=f"""Add-Type -AssemblyName System.Drawing
$b=New-Object Drawing.Bitmap({w},{ht})
$g=[Drawing.Graphics]::FromImage($b)
$g.CopyFromScreen({p.x},{p.y},0,0,$b.Size)
$b.Save('{esc(png)}',[Drawing.Imaging.ImageFormat]::Png)
$lines=Get-Content -LiteralPath '{esc(source)}'
$vals=foreach($l in $lines){{$p=$l.Split(',');$v=$b.GetPixel([int]$p[0],[int]$p[1]);"$($v.R),$($v.G),$($v.B)"}}
[IO.File]::WriteAllLines('{esc(samples)}',[string[]]$vals,[Text.Encoding]::ASCII)
$g.Dispose();$b.Dispose()"""
    subprocess.check_call(["powershell.exe","-NoProfile","-Command",cmd],timeout=30)
    assert u.GetForegroundWindow()==h and plain(png).stat().st_size>1000
    pixels=[tuple(map(int,line.split(","))) for line in plain(samples).read_text(encoding="ascii").splitlines()]
    assert len(pixels)==len(points) and all(len(p)==3 and all(0<=x<=255 for x in p) for p in pixels)
    return sha(png),pixels

def enc(color,srgb):
    if srgb:return tuple(round(255*(12.92*c if c<=0.0031308 else 1.055*c**(1/2.4)-0.055)) for c in color)
    return tuple(round(255*c) for c in color)
def delta(a,b):return max(abs(x-y) for x,y in zip(a,b))

def settings_observe(h,on,env,out,label,wanted_row,wanted_value,attempts=32):
    rows,diff,_,_=geometry(h,on,env)
    points=[(x,y) for _,x,y in rows]+[(x,y) for x,y,_ in diff]
    for attempt in range(attempts):
        tag=f"{label}-settings-{attempt}"
        digest,px=actual_samples(h,out,tag,points)
        selected=[i for i in range(11) if native_gold(px[i*3:(i+1)*3])]
        vals=px[len(rows):];common=[p for p,(_,_,m) in zip(vals,diff) if m==15]
        # Foreground is the exact native value text color, opaque. The
        # actual common glyph pixels determine raw/sRGB transfer; no OCR
        # or assumed text based only on the config file.
        colors=[enc((.98,.85,.45),srgb) for srgb in (False,True)]
        candidates=[c for c in colors if all(delta(p,c)<=3 for p in common)]
        matching=[]
        if len(candidates)==1:
            c=candidates[0];classified=[1 if delta(p,c)<=3 else 0 if delta(p,c)>=24 else None for p in vals]
            if all(x is not None for x in classified):
                for n,state in enumerate(DIFFICULTIES):
                    if all(x==((mask>>n)&1) for x,(_,_,mask) in zip(classified,diff)):matching.append(state)
        print(f"SURV_PHYSICAL_SETTINGS_PIXELS selected={selected} glyph_values={matching} calibration={candidates} sha={digest} screenshot={tag}",flush=True)
        if selected==[wanted_row] and matching==[wanted_value]:return
        time.sleep(.25)
    raise AssertionError(("ambiguous actual settings UI",label,wanted_row,wanted_value))

def playing_observe(h,on,env,out,label,max_attempts):
    _,_,heart,cross=geometry(h,on,env)
    points=[(x,y) for x,y,_ in heart]+list(cross)
    for attempt in range(max_attempts):
        digest,px=actual_samples(h,out,f"{label}-playing-{attempt}",points)
        fit=[srgb for srgb in (False,True) if all(delta(p,enc(col,srgb))<=3 for p,(_,_,col) in zip(px[:len(heart)],heart))]
        # The crosshair is native white alpha .95; even black scene
        # contributes at least .95 white in native alpha blend.
        cross_ok=all(min(p)>=230 for p in px[len(heart):])
        print(f"SURV_PHYSICAL_PLAYING_PIXELS heart_transfer={fit} crosshair={cross_ok} sha={digest}",flush=True)
        if fit and cross_ok:return
        time.sleep(.2)
    raise AssertionError(("actual Playing HUD ambiguous",label))

def observe_title(h,out,label,selected,attempts=6):
    for attempt in range(attempts):
        digest,actual=screenshot(h,out/(f"{label}-title-{attempt}.png"),title=True)
        if actual==selected:
            print(f"SURV_PHYSICAL_TITLE_READY selected={selected} sha={digest}",flush=True);return
        time.sleep(.25)
    raise AssertionError(("actual title row ambiguous",label,selected))

def cfg_value(root):
    path=root/"configuracoes.cfg"
    if not path.exists():return "normal"
    raw=plain(path).read_text(encoding="utf-8")
    rows=[line.split("=",1) for line in raw.splitlines() if line.startswith("difficulty=")]
    assert len(rows)==1 and rows[0][1] in DIFFICULTIES
    return rows[0][1]

def click_selected_settings_once(h,out,label):
    # Native title_buttons_with_update: updater off, Settings index 2,
    # top=.175, card_h=.125, gap=.042. Selected dominates hovered in
    # push_button_styled, so a second hover color cannot prove this card.
    # Prove selected green/gold after moving the actual OS pointer to
    # the exact native center, and re-check pointer/window before input.
    assert u.GetForegroundWindow()==h
    clear=pause_pointer(h,.10,.40) # above all four native title cards
    cy=(1-(.175-2*(.125+.042)-.125/2))/2
    cursor=pause_pointer(h,.50,cy)
    assert cursor!=clear
    observe_title(h,out,label+"-settings-hover-target",2)
    def verify_target():
        rect=wintypes.RECT();origin=wintypes.POINT()
        assert u.GetForegroundWindow()==h
        assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(origin))
        w,height=rect.right-rect.left,rect.bottom-rect.top
        assert cursor==(origin.x+int(w*.5),origin.y+int(height*cy)),"title target moved"
        actual=wintypes.POINT()
        assert u.GetCursorPos(ctypes.byref(actual)) and (actual.x,actual.y)==cursor
        under=u.WindowFromPoint
        under.argtypes=[wintypes.POINT];under.restype=wintypes.HWND
        ancestor=u.GetAncestor
        ancestor.argtypes=[wintypes.HWND,wintypes.UINT];ancestor.restype=wintypes.HWND
        assert ancestor(under(actual),2)==h,"title pointer not over game window"
    verify_target()
    assert not u.GetAsyncKeyState(1)&0x8000,"left already held"
    def emit(flags):
        i=INPUT();i.type=0;i.union.mi=MOUSEINPUT(0,0,0,flags,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
    emit(2)
    try:
        time.sleep(.18)
        verify_target()
        assert u.GetAsyncKeyState(1)&0x8000,"OS left press not observed"
    finally:emit(4)
    time.sleep(.32)
    verify_target()
    assert not u.GetAsyncKeyState(1)&0x8000,"OS left release not observed"
    print(f"SURV_PHYSICAL_SETTINGS_TITLE_CLICK_OK label={label} selected=2 native_center=1 one_click=1 async_down_up=1 foreground=1 cursor={cursor[0]},{cursor[1]}",flush=True)

def set_difficulty(h,root,on,env,out,label,wanted):
    # Title index 2 = Settings in exact updater-off native menu.
    # Move deliberately one card at a time and verify observed selection.
    observe_title(h,out,label+"-before-settings",0)
    key(h,40);observe_title(h,out,label+"-settings-card-1",1,attempts=32)
    key(h,40);observe_title(h,out,label+"-settings-card-2",2,attempts=32)
    click_selected_settings_once(h,out,label)
    current=cfg_value(root)
    settings_observe(h,on,env,out,label+"-initial",0,current,attempts=32)
    print(f"SURV_PHYSICAL_SETTINGS_TITLE_ARRIVAL_OK label={label} row=0 native_glyph=1 after_one_click=1",flush=True)
    for row in range(1,10):
        key(h,40)
        settings_observe(h,on,env,out,f"{label}-row-{row}",row,current)
        assert cfg_value(root)==current
        print(f"SURV_PHYSICAL_SETTINGS_ROW_OK label={label} row={row} value={current} native_glyph=1 unchanged_cfg=1 one_arrow=1",flush=True)
    while current!=wanted:
        a=DIFFICULTIES.index(current);b=DIFFICULTIES.index(wanted)
        direction=1 if (b-a)%4<=2 else -1
        next_value=DIFFICULTIES[(a+direction)%4]
        key(h,39 if direction==1 else 37)
        settings_observe(h,on,env,out,f"{label}-change-{current}-to-{next_value}",9,next_value)
        assert plain(root/"configuracoes.cfg").is_file() and cfg_value(root)==next_value
        current=next_value
    assert cfg_value(root)==wanted
    settings_observe(h,on,env,out,label+"-final",9,wanted)
    print(f"SURV_PHYSICAL_VISIBLE_DIFFICULTY_OK label={label} value={wanted} native_glyph=1 persisted_cfg=1",flush=True)
    physical_escape_once(h);observe_title(h,out,label+"-back",0,attempts=32)

def native_order(root,on,off,env,out,label):
    before=inventory(root)
    current=native_read(on,["order",root],env)
    prior=native_read(off,["order",root],env)
    write(out/(label+"-current-native-order.log"),current.encode("utf-8"))
    write(out/(label+"-c1-native-order.log"),prior.encode("utf-8"))
    assert current==prior and inventory(root)==before
    fields=re.findall(r"^SURV_PHYSICAL_MENU_ROW rank=(\d+) slug=(\S+) seed=(\d+) name=(.+)$",current,re.M)
    assert len(fields)==7 and [int(t[0]) for t in fields]==list(range(7))
    order=[]
    for rank,slug,seed,name in fields:
        row=next(r for r in ROWS if r["slug"]==slug)
        assert int(seed)==row["seed"] and name==row["name"];order.append(row)
    assert len({r["slug"] for r in order})==7
    assert current.splitlines()[-1]=="SURV_PHYSICAL_MENU_ORDER_OK native_seven=7 read_only=1"
    return order

# One direct immutable RGB8 foreground capture. The native Win32 bitmap is
# acquired from the actual screen (not game renderer target or fixture).
# The PNG evidence serializes that SAME RGB buffer, not another capture.
class BITMAPINFOHEADER(ctypes.Structure):
    _fields_=[("biSize",ctypes.c_uint32),("biWidth",ctypes.c_int32),("biHeight",ctypes.c_int32),
              ("biPlanes",ctypes.c_uint16),("biBitCount",ctypes.c_uint16),("biCompression",ctypes.c_uint32),
              ("biSizeImage",ctypes.c_uint32),("biXPelsPerMeter",ctypes.c_int32),("biYPelsPerMeter",ctypes.c_int32),
              ("biClrUsed",ctypes.c_uint32),("biClrImportant",ctypes.c_uint32)]
class BITMAPINFO(ctypes.Structure):
    _fields_=[("bmiHeader",BITMAPINFOHEADER),("bmiColors",ctypes.c_uint32*1)]
gdi=ctypes.windll.gdi32
H=ctypes.c_void_p
u.GetDC.argtypes=[wintypes.HWND];u.GetDC.restype=H
u.ReleaseDC.argtypes=[wintypes.HWND,H];u.ReleaseDC.restype=ctypes.c_int
gdi.CreateCompatibleDC.argtypes=[H];gdi.CreateCompatibleDC.restype=H
gdi.CreateCompatibleBitmap.argtypes=[H,ctypes.c_int,ctypes.c_int];gdi.CreateCompatibleBitmap.restype=H
gdi.SelectObject.argtypes=[H,H];gdi.SelectObject.restype=H
gdi.BitBlt.argtypes=[H,ctypes.c_int,ctypes.c_int,ctypes.c_int,ctypes.c_int,H,ctypes.c_int,ctypes.c_int,wintypes.DWORD];gdi.BitBlt.restype=wintypes.BOOL
gdi.GetDIBits.argtypes=[H,H,wintypes.UINT,wintypes.UINT,H,ctypes.POINTER(BITMAPINFO),wintypes.UINT];gdi.GetDIBits.restype=ctypes.c_int
gdi.DeleteObject.argtypes=[H];gdi.DeleteObject.restype=wintypes.BOOL
gdi.DeleteDC.argtypes=[H];gdi.DeleteDC.restype=wintypes.BOOL
assert ctypes.sizeof(BITMAPINFOHEADER)==40

def foreground_extent(h):
    assert u.GetForegroundWindow()==h
    r=wintypes.RECT();origin=wintypes.POINT()
    assert u.GetClientRect(h,ctypes.byref(r)) and u.ClientToScreen(h,ctypes.byref(origin))
    assert r.left==0 and r.top==0
    return origin.x,origin.y,r.right,r.bottom

def same_rgb_png(frame):
    def chunk(tag,payload):
        return struct.pack(">I",len(payload))+tag+payload+struct.pack(">I",zlib.crc32(tag+payload)&0xffffffff)
    w,h=frame.width,frame.height
    scan=b"".join(b"\0"+frame.data[i:i+3*w] for i in range(0,len(frame.data),3*w))
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",w,h,8,2,0,0,0))+chunk(b"IDAT",zlib.compress(scan,6))+chunk(b"IEND",b"")

SEQUENCE=0
MENU_GEOMETRY={}
def menu_geometry(geometry_root,w,h):
    # No dynamic hash enrollment by live caller. Dimensions must have
    # previously reviewed complete native pins, and both actual builds'
    # byte streams are checked before any live menu input.
    assert (w,h) in menu7.PINS,("actual client size is not independently pinned",w,h)
    if (w,h) not in MENU_GEOMETRY:
        a=plain(geometry_root/f"current-{w}x{h}.txt").read_bytes()
        b=plain(geometry_root/f"c1-{w}x{h}.txt").read_bytes()
        c=plain(geometry_root/f"safe-current-{w}x{h}.txt").read_bytes()
        d=plain(geometry_root/f"safe-c1-{w}x{h}.txt").read_bytes()
        MENU_GEOMETRY[w,h]=safe_menu.parse_safe(a,b,c,d,w,h)
        print(f"SURV_SEVEN_SAFE_NATIVE_PIN_OK width={w} height={h} original_sha={MENU_GEOMETRY[w,h].digest} safe_sha={MENU_GEOMETRY[w,h].proof_digest} native_current_c1=1",flush=True)
    return MENU_GEOMETRY[w,h]

def capture_menu(h,out,label,geometry_root):
    global SEQUENCE
    x,y,w,ht=foreground_extent(h)
    geometry=menu_geometry(geometry_root,w,ht)
    src=u.GetDC(None);assert src
    mem=bmp=previous=None
    selected=False
    try:
        mem=gdi.CreateCompatibleDC(src);assert mem
        bmp=gdi.CreateCompatibleBitmap(src,w,ht);assert bmp
        previous=gdi.SelectObject(mem,bmp);assert previous and previous!=H(-1).value
        selected=True
        assert foreground_extent(h)==(x,y,w,ht)
        assert gdi.BitBlt(mem,0,0,w,ht,src,x,y,0x00cc0020|0x40000000)
        # GetDIBits requires that bmp is no longer selected into any DC.
        assert gdi.SelectObject(mem,previous)==bmp;selected=False
        info=BITMAPINFO()
        info.bmiHeader=BITMAPINFOHEADER(40,w,-ht,1,32,0,w*ht*4,0,0,0,0)
        raw=ctypes.create_string_buffer(w*ht*4)
        assert gdi.GetDIBits(mem,bmp,0,ht,raw,ctypes.byref(info),0)==ht
        assert foreground_extent(h)==(x,y,w,ht)
        bgrx=raw.raw
    finally:
        if selected:assert gdi.SelectObject(mem,previous)==bmp
        if bmp:assert gdi.DeleteObject(bmp)
        if mem:assert gdi.DeleteDC(mem)
        assert u.ReleaseDC(None,src)==1
    rgb=bytearray(w*ht*3)
    rgb[0::3]=bgrx[2::4];rgb[1::3]=bgrx[1::4];rgb[2::3]=bgrx[0::4]
    SEQUENCE+=1
    frame=menu7.Frame(w,ht,bytes(rgb),SEQUENCE)
    path=out/(label+".png")
    write(path,same_rgb_png(frame))
    assert plain(path).stat().st_size>1000
    print(f"SURV_SEVEN_FOREGROUND_RGB_OK label={label} width={w} height={ht} origin={x},{y} sequence={SEQUENCE} rgb_sha={frame.digest} png_sha={sha(path)} one_capture=1",flush=True)
    return frame,geometry,sha(path),(x,y,w,ht)


def describe_refused_frame(frame,geometry,names,reason):
    # Diagnostic-only, never consulted by the acceptance predicate.
    # Keep exact screen RGB and native mask coordinates, not a learned color.
    body,gold=menu7.card_points(frame.width,frame.height)
    report={"sequence":frame.sequence,"rgb_sha":frame.digest,"reason":reason,
        "native_order":names,"geometry_sha":geometry.digest,
        "body":[[(x,y,frame.pixel(x,y),menu7.category(frame.pixel(x,y))) for x,y in row] for row in body],
        "gold":[[(x,y,frame.pixel(x,y)) for x,y in row] for row in gold]}
    try:
        selected=menu7.selected_card(frame)
    except menu7.Refused as err:
        report["card_refusal"]=str(err);return report
    report["selected_row"]=selected
    masks=tuple(geometry.row(i,i==selected) for i in range(6))
    pixels=[frame.pixel(x,y) for mask in masks for x,y in mask.common]
    from collections import Counter
    report["common_total"]=len(pixels)
    hist=Counter(pixels)
    report["common_unique"]=len(hist)
    report["common_top"]=hist.most_common(8)
    try:
        fg,bg=menu7.calibrate(pixels)
    except menu7.Refused as err:
        report["calibration_refusal"]=str(err);return report
    report["foreground"]=fg;report["background_max"]=bg
    rows=[]
    for i,mask in enumerate(masks):
        possible=menu7.ALL
        unknown=[]
        count=0
        for x,y,bits in mask.points:
            rgb=frame.pixel(x,y)
            try:
                bit=menu7.classify_bit(rgb,fg,bg)
            except menu7.Refused:
                count+=1
                if len(unknown)<24:unknown.append((x,y,rgb,f"{bits:02x}"))
                continue
            possible &= bits if bit else (menu7.ALL ^ bits)
        rows.append({"row":i,"active":i==selected,"unknown_count":count,
            "unknown_first_24":unknown,"known_only_candidate_bits":f"{possible:02x}",
            "expected_offset_0":names[i],"expected_offset_1":names[i+1]})
    report["rows"]=rows
    return report

def preserve_refusal_evidence(out,label,refused):
    # Called only AFTER all 32 observations refused. No screenshot recapture,
    # mode change, key or retry. Existing full artifact is kept too.
    assert len(refused)==32
    target=out.parent/"world-menu-refusal-evidence";target.mkdir()
    # Last + first, then first/last of each reason newest first. At most
    # 8 exact already-written captures; total raw PNG <=24MiB regardless of
    # admitted geometry (including 1920x1080), allowing separate retrieval.
    picks=[31,0]
    reasons={}
    for i,rec in enumerate(refused):
        reason=rec[-1]
        reasons.setdefault(reason,[]).append(i)
    for indices in reversed(tuple(reasons.values())):
        for i in (indices[0],indices[-1]):
            if i not in picks:picks.append(i)
    report={"label":label,"attempts":len(refused),"reasons":{k:len(v) for k,v in reasons.items()},
            "records":[],"retained_png_bytes":0,"after_terminal_refusal":True}
    for i in picks[:8]:
        name,frame,geometry,png,extent,names,reason=refused[i]
        source=plain(out/(name+".png"));size=source.stat().st_size
        if report["retained_png_bytes"]+size>24*1024*1024:continue
        assert sha(source)==png and source.read_bytes()==same_rgb_png(frame)
        dest=target/source.name;copy(source,dest)
        assert sha(dest)==png
        sample=describe_refused_frame(frame,geometry,names,reason)
        sample.update({"attempt":i,"path":dest.name,"png_sha":png,"png_size":size,"extent":extent})
        report["records"].append(sample)
        report["retained_png_bytes"]+=size
    assert {r["attempt"] for r in report["records"]}>={0,31}
    raw=(json.dumps(report,ensure_ascii=False,sort_keys=True,separators=(",",":"))+"\n").encode("utf-8")
    assert len(raw)<=512*1024 and report["retained_png_bytes"]+len(raw)<25*1024*1024
    write(target/"refusal.json",raw)
    print(f"SURV_SEVEN_REFUSAL_EVIDENCE_OK label={label} attempts=32 exact_pngs={len(report['records'])} png_bytes={report['retained_png_bytes']} json_bytes={len(raw)} post_refusal_only=1",flush=True)

def observe_seven(h,root,on,off,env,out,label,geometry_root,step=None,want_rank=None):
    # The only retry here is passive observation, never another key/click.
    # Original R8 Title/Settings transitions proved >6 observed frames;
    # keep the same finite 32-observation bound for one arrow/world entry.
    refused=[]
    for attempt in range(32):
        name=f"{label}-worlds-{attempt}"
        before=native_order(root,on,off,env,out,name+"-before")
        frame,geometry,png,extent=capture_menu(h,out,name,geometry_root)
        after=native_order(root,on,off,env,out,name+"-after")
        assert before==after,"native world order changed across foreground acquisition"
        assert foreground_extent(h)==extent
        names=tuple(r["name"] for r in before)
        if step is not None:assert names==step.order,"native order changed after single arrow"
        try:
            observation=safe_menu.observe(frame,geometry,names)
            if step is not None:
                previous_rank=step.expected_rank-(1 if step.vk==40 else -1)
                assert observation.selected_rank in (previous_rank,step.expected_rank),"unexpected nonadjacent observed selection"
                menu7.verify_arrival(step,observation)
            if want_rank is not None:menu7.require(observation.selected_rank==want_rank,"wrong selected rank")
        except menu7.Refused as err:
            print(f"SURV_SEVEN_WORLD_OBSERVATION_REFUSED label={name} sequence={frame.sequence} reason={err}",flush=True)
            refused.append((name,frame,geometry,png,extent,names,str(err)))
            time.sleep(.5);continue
        masks=tuple(geometry.row(i,i==observation.selected_row) for i in range(6))
        fg,bg=menu7.calibrate([frame.pixel(x,y) for mask in masks for x,y in mask.common])
        transfer="direct" if all(abs(c-menu7.direct(v)*255)<=1 for c,v in zip(fg,(.98,.97,.92))) else "srgb"
        print(f"SURV_SEVEN_WORLD_OBSERVATION_OK label={name} offset={observation.offset} row={observation.selected_row} rank={observation.selected_rank} sequence={observation.sequence} native_six_names=1 current_c1_order=1 calibration={fg[0]},{fg[1]},{fg[2]} transfer={transfer} bg_bound={bg} png_sha={png} rgb_sha={observation.digest}",flush=True)
        return observation,before
    preserve_refusal_evidence(out,label,refused)
    raise AssertionError(("actual seven-world observation not proved; no further input",label))

def select_rank(h,root,on,off,env,out,label,geometry_root,observation,order,target_rank):
    target=order[target_rank]["name"]
    assert 0<=target_rank<7 and observation.order==tuple(r["name"] for r in order)
    distance=abs(target_rank-observation.selected_rank)
    for number in range(distance):
        plan=menu7.next_step(observation,target)
        assert plan is not None
        key(h,plan.vk)
        print(f"SURV_SEVEN_WORLD_ARROW_SENT label={label}-adjacent-{number} vk={plan.vk} rank={plan.expected_rank} one_native_arrow=1",flush=True)
        observation,got=observe_seven(h,root,on,off,env,out,f"{label}-adjacent-{number}",geometry_root,step=plan)
        assert got==order
        print(f"SURV_SEVEN_WORLD_ADJACENT_OK label={label}-adjacent-{number} vk={plan.vk} rank={observation.selected_rank} offset={observation.offset} row={observation.selected_row} one_arrow=1 native_fresh_frame=1",flush=True)
    assert observation.selected_rank==target_rank and menu7.next_step(observation,target) is None
    return observation

def read_actual(pristine,root,slug,phase,on,off,env,out,label):
    before=inventory(root);pr=inventory(pristine)
    current=native_read(on,["case",pristine,root,slug,phase],env)
    previous=native_read(off,["case",pristine,root,slug,phase],env)
    write(out/(label+"-current-reader.log"),current.encode("utf-8"))
    write(out/(label+"-c1-reader.log"),previous.encode("utf-8"))
    assert current==previous and inventory(root)==before and inventory(pristine)==pr
    line=next(l for l in current.splitlines() if l.startswith("SURV_PHYSICAL_ARCHIVE_OK "))
    assert f"slug={slug} phase={phase} " in line
    print(line,flush=True)
    return dict(v.split("=",1) for v in line.split()[1:])

def enter_save(p,h,root,row,stdout,out,label,on,off,env,phase,geometry_root):
    before=save_map(root);offset=len(read(stdout))
    path=root/"mundos"/row["slug"]/"mundo.dvxl"
    observe_title(h,out,label+"-before-play",0)
    physical_play_enter_once(h)
    observation,order=observe_seven(h,root,on,off,env,out,label+"-ready",geometry_root)
    rank=order.index(row)
    print(f"COMPOSITE_PHYSICAL_WORLDS_READY selected={observation.selected_row} six_cards_exact=1 gold_diamond=1 native_six_names=1 offset={observation.offset}",flush=True)
    if phase=="order-normal":
        observation=select_rank(h,root,on,off,env,out,label+"-top-proof",geometry_root,observation,order,0)
        assert (observation.offset,observation.selected_row,observation.selected_rank)==(0,0,0)
        observation=select_rank(h,root,on,off,env,out,label+"-bottom-proof",geometry_root,observation,order,6)
        assert (observation.offset,observation.selected_row,observation.selected_rank)==(1,5,6)
        print(f"SURV_SEVEN_BOTTOM_SCROLL_OK rank=6 offset=1 row=5 native_name={order[6]['name']!r} actual_six_cards=1 no_extra_world_open=1",flush=True)
        observation=select_rank(h,root,on,off,env,out,label+"-top-return",geometry_root,observation,order,0)
        assert (observation.offset,observation.selected_row,observation.selected_rank)==(0,0,0)
        print("SURV_SEVEN_TOP_SCROLL_RETURN_OK rank=0 offset=0 row=0 actual_six_cards=1 no_extra_world_open=1",flush=True)
    observation=select_rank(h,root,on,off,env,out,label+"-select",geometry_root,observation,order,rank)
    final,confirmed=observe_seven(h,root,on,off,env,out,label+"-confirm",geometry_root,want_rank=rank)
    assert (final.sequence>observation.sequence and confirmed==order and final.order==observation.order
            and final.labels[final.selected_row]==row["name"])
    print(f"SURV_PHYSICAL_WORLD_SELECTED slug={row['slug']} rank={rank} native_order_and_pixels=1 offset={final.offset} row={final.selected_row} exact_name=1",flush=True)
    key(h,13);wait_path(p,stdout,"Mundo carregado de ",path,offset)
    playing_observe(h,on,env,out,label,2 if row["slug"]=="03-nado" else 4)
    assert save_map(root)==before
    if phase=="order-normal":
        # Actual no-input ordinary starvation, not a timer injection.
        # Native archive reader must witness HP<11 while visible Normal.
        time.sleep(8)
        screenshot(h,out/(label+"-normal-idle.png"))
    offset=len(read(stdout))
    observed_save_title(p,h,stdout,path,offset,out,label)
    observe_title(h,out,label+"-saved-title",0)
    after=save_map(root)
    assert after[row["slug"]]!=before[row["slug"]] and all(after[k]==v for k,v in before.items() if k!=row["slug"])
    print(f"SURV_PHYSICAL_SAVE_OK slug={row['slug']} phase={phase} exact_other_saves=6 actual_native_path=1",flush=True)

def run_session(root,pristine,out,env,on,off,tag,actions,geometry_root):
    stdout=out/(tag+"-stdout.log");log=root/"jogo.log"
    exe=root/EXE;digest=sha(exe);expected_paths=[];receipts={}
    if log.exists():log.rename(out/(tag+"-prior-game.log"))
    with stdout.open("xb") as f:
        p=subprocess.Popen(["cmd.exe","/d","/c",CMD],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
        try:
            wait(p,lambda:"SURV_PHYSICAL_LAUNCHER_OK exact_root=1 updater_off=1" in read(stdout),60)
            wait(p,lambda:"primeiro frame apresentado" in read(log),240)
            pid=wait(p,lambda:child(exe,p.pid),90);h=wait(p,lambda:hwnd_for(pid),90);focus(h)
            observe_title(h,out,tag+"-initial",0)
            for n,(kind,value,phase) in enumerate(actions):
                label=f"{tag}-{n}"
                if kind=="setting":
                    set_difficulty(h,root,on,env,out,label,value)
                else:
                    row=next(r for r in ROWS if r["slug"]==value)
                    expected_paths.append(row)
                    wanted="normal" if phase=="order-normal" else "facil" if value=="01-fome" else "pacifico" if value=="02-pacifico" else "normal"
                    # Re-verify visible native difficulty before every
                    # ordinary action, not just once per process.
                    set_difficulty(h,root,on,env,out,label+"-mode",wanted)
                    enter_save(p,h,root,row,stdout,out,label,on,off,env,phase,geometry_root)
                    receipts[value]=read_actual(pristine,root,value,phase,on,off,env,out,label)
            assert p.poll() is None and u.GetForegroundWindow()==h and child(exe,p.pid)==pid
            pre_game=log.read_bytes();pre_stdout=stdout.read_bytes()
            write(out/(tag+"-preclose-game.log"),pre_game);write(out/(tag+"-preclose-stdout.log"),pre_stdout)
            preclose_guard(pre_game);preclose_guard(pre_stdout);preclose_exact_paths(pre_stdout,root,expected_paths)
            pre_saves=save_map(root)
            assert u.PostMessageW(h,0x0010,0,0);p.wait(timeout=45);assert p.returncode==0
        except Exception:
            print("SURV_PHYSICAL_FAILED_STDOUT\n"+read(stdout),flush=True)
            print("SURV_PHYSICAL_FAILED_GAME_LOG\n"+read(log),flush=True)
            raise
        finally:
            if p.poll() is None:
                subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],capture_output=True);p.wait(timeout=20)
            if log.is_file():copy(log,out/(tag+"-game.log"))
    post_game=log.read_bytes();post_stdout=stdout.read_bytes()
    dropped=verify_shutdown_pair(pre_game,post_game,pre_stdout,post_stdout)
    assert p.returncode==0 and save_map(root)==pre_saves and sha(exe)==digest
    print(f"SURV_PHYSICAL_PROCESS_OK tag={tag} actual_rows={len(expected_paths)} clean_exit0=1 native_terminal_dropped={int(dropped)} exact_load_save_pairs=1",flush=True)
    return receipts

def stage(pristine,initial_manifest,release,launcher,work,source):
    data=json.loads(initial_manifest.read_text(encoding="utf-8"))
    actual_manifest=initial_manifest.read_bytes()
    normalized=(json.dumps({**data,"source":SEVEN_AUTHOR_SHA},sort_keys=True,indent=2)+"\n").encode("utf-8")
    assert hashlib.sha256(normalized).hexdigest()==SEVEN_INITIAL_MANIFEST and data["source"]==source
    assert inventory(pristine)==data["files"] and len(data["files"])==22 and len(dirs(pristine))==8
    assert data["worlds"]==SLUGS
    first_six={k:v for k,v in data["files"].items() if not k.startswith("mundos/07-magma/")}
    old={**data,"source":R2_SHA,"integrated_parent":OLD_AUTHOR_PARENT,"worlds":SLUGS[:6],"files":first_six}
    old_bytes=(json.dumps(old,sort_keys=True,indent=2)+"\n").encode("utf-8")
    assert len(first_six)==19 and len(dirs(pristine)-{"mundos/07-magma"})==7
    assert hashlib.sha256(old_bytes).hexdigest()==R2_INITIAL_MANIFEST and initial_manifest.read_bytes()==actual_manifest
    print("SURV_SEVEN_INITIAL_MANIFEST_OK seven_exact=22 old_six_exact=19 unchanged_manifest=1",flush=True)
    stage=work/"staged-ordinary-initial";copytree_exact(pristine,stage)
    copy(release,stage/EXE);copy(launcher,stage/CMD);write(stage/"atualizador.txt",b"off\n")
    files=inventory(stage);assert len(files)==25
    manifest={"source":source,"initial_author":SEVEN_AUTHOR_SHA,"initial_manifest":SEVEN_INITIAL_MANIFEST,"prior_six_manifest":R2_INITIAL_MANIFEST,
        "features":["main-consolidada"],"exe_sha256":sha(stage/EXE),"files":files,"scope":"private_initial_physical_qa_only"}
    write(stage/MANIFEST,(json.dumps(manifest,sort_keys=True,indent=2)+"\n").encode("utf-8"))
    assert len(inventory(stage))==26 and dirs(stage)==dirs(pristine)
    print("SURV_PHYSICAL_STAGE_OK exact_files=26 native_worlds=7 no_release_archive=1",flush=True)
    return stage

def guard_negatives(root,out,env):
    before=inventory(root)
    for filename,new,marker in [
        (MANIFEST,None,"manifest_missing"),
        ("atualizador.txt",b"on\n","updater_exact_off"),
        (ROOT_MARKER,b"invalid\n","root_exact")]:
        path=root/filename;raw=path.read_bytes();path.unlink()
        if new is not None:write(path,new)
        try:
            r=subprocess.run(["cmd.exe","/d","/c",CMD],cwd=root,env=env,capture_output=True,timeout=30)
            write(out/f"guard-{marker}.log",r.stdout+r.stderr)
            assert r.returncode==1 and f"SURV_PHYSICAL_LAUNCHER_REFUSED {marker}".encode() in r.stdout
            assert not (root/"jogo.log").exists()
        finally:
            if path.exists():path.unlink()
            write(path,raw)
        assert inventory(root)==before
    print("SURV_PHYSICAL_LAUNCHER_NEGATIVES_OK exact=3 no_player_start=1",flush=True)

def persist_check(root,on,env,out,label,value):
    # The title native Settings value must be observed BEFORE the normal
    # reset. run_session's set_difficulty verifies the currently loaded
    # config against exact actual glyph before making any adjustment.
    assert cfg_value(root)==value
    print(f"SURV_PHYSICAL_CONFIG_PERSISTED checkpoint={label} value={value} no_config_edit=1",flush=True)

def main(pristine,manifest,release,launcher,work,on,off,geometry_root,source):
    assert os.name=="nt";work.mkdir();out=work/"evidence";out.mkdir()
    env=clean_env(work);shutdown_policy_self_test()
    assert (1000,711) in menu7.PINS,"1000x711 must be independently proved and pinned before physical start"
    for w,h in menu7.PINS:menu_geometry(geometry_root,w,h)
    initial=inventory(pristine)
    staged=stage(pristine,manifest,release,launcher,work,source)
    staged_before=inventory(staged)
    guard=work/"guard";copytree_exact(staged,guard);guard_negatives(guard,out,env)
    physical=work/"actual-seven";copytree_exact(staged,physical)
    settings=work/"actual-global-setting";copytree_exact(staged,settings)
    # Explicit dedicated out-of-order root: no game entered in process1.
    first=run_session(settings,pristine,out,env,on,off,"cfg-pac-first",[("setting","pacifico","")],geometry_root)
    assert first=={};persist_check(settings,on,env,out,"after_exit","pacifico")
    # Re-launch actual delivered cmd, physically observe persisted
    # Pacifico before resetting to Normal and doing ordinary behavior.
    order=run_session(settings,pristine,out,env,on,off,"cfg-reopen-normal",[("setting","normal",""),("room","01-fome","order-normal")],geometry_root)
    assert float(order["01-fome"]["health"])<11 and cfg_value(settings)=="normal"
    print("SURV_PHYSICAL_OUT_OF_ORDER_OK peaceful_exit_relaunch=1 visible_reset_normal=1 actual_normal_starvation_save=1",flush=True)
    same=run_session(physical,pristine,out,env,on,off,"same-app-seven",[("room",s,"same") for s in SLUGS],geometry_root)
    cold=run_session(physical,pristine,out,env,on,off,"cold-app-seven",[("room",s,"cold") for s in SLUGS],geometry_root)
    assert set(same)==set(cold)==set(SLUGS)
    for slug in SLUGS:
        assert int(cold[slug]["ticks"])>int(same[slug]["ticks"])
        if slug=="01-fome":assert float(cold[slug]["health"])<=float(same[slug]["health"])
        if slug=="02-pacifico":assert float(cold[slug]["health"])>=float(same[slug]["health"])
        if slug=="03-nado":assert float(cold[slug]["air"])<float(same[slug]["air"])
    assert inventory(pristine)==initial and inventory(staged)==staged_before and inventory(guard)==staged_before
    for root in (physical,settings):
        now=inventory(root)
        mutable={f"mundos/{s}/mundo.dvxl" for s in SLUGS}
        assert set(now)==set(staged_before)|{"jogo.log","configuracoes.cfg","audio.cfg"},(root,set(now)-set(staged_before))
        assert all(now[k]==v for k,v in staged_before.items() if k not in mutable)
        assert dirs(root)==dirs(staged)
    print("SURV_PHYSICAL_INITIAL_FINAL_OK actual_same_app_seven=7 actual_cold_seven=7 out_of_order_reset_normal=1 readers_each=2 pristine_exact=1 no_full_gameplay_package_claim=1",flush=True)

if __name__=="__main__":
    assert len(sys.argv)==10
    main(*(Path(x).resolve() for x in sys.argv[1:9]),sys.argv[9])
