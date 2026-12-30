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
        y=round(height*.44375)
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
    assert len(pixels)==(45 if title else 108 if readiness else 54) and all(len(p)==3 and all(0<=v<=255 for v in p) for p in pixels)
    def category(rgb):
        r,g,b=rgb
        if g-r>=20 and g-b>=20:return "active"
        if b-g>=12 and g-r>=12:return "blue" # includes hover
        return "ambiguous"
    if title:
        rows=[{category(p) for p in pixels[i*9:(i+1)*9]} for i in range(4)]
        selected_gold=native_gold(pixels[36:])
        print(f"COMPOSITE_PHYSICAL_TITLE_PIXELS file={path.name} rows={rows} selected_gold={selected_gold} samples={pixels}",flush=True)
        return digest,rows==[{"active"},{"blue"},{"blue"},{"blue"}] and selected_gold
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

def order(root,on,env,out,label):
    # Use the exact native list_worlds implementation via the already-built
    # read-only test helper from OUTSIDE the extraction, never a Python
    # timestamp guess or a second App opening the world. No priority
    # marker is present. Actual release remains the sole UI process.
    before=inventory(root)
    assert not on.resolve().is_relative_to(root.resolve())
    options={k:v for k,v in env.items() if not k.upper().startswith(("TECHCRAFT_","COMPOSITE_PACKAGE_"))}
    options["COMPOSITE_PACKAGE_MENU_ROOT"]=str(root.resolve())
    q=subprocess.run([str(on),"approved_composite_package_menu_order","--ignored","--nocapture","--test-threads=1"],
        cwd=on.parent,env=options,capture_output=True,encoding="utf-8",errors="strict",timeout=30)
    contents=q.stdout+q.stderr;write(out/(label+"-native-order.log"),contents.encode("utf-8"));print(contents,flush=True)
    assert inventory(root)==before,"native menu-order witness touched extracted tree"
    assert q.returncode==0 and "COMPOSITE_PACKAGE_MENU_ORDER_OK exact_six_native=6 old_priority_absent=1 read_only=1" in contents
    fields=re.findall(r"COMPOSITE_PACKAGE_MENU_ROW rank=(\d+) slug=(\S+) seed=(\d+) mtime=(\d+) name=([^\r\n]+)",contents)
    assert len(fields)==6 and [int(x[0]) for x in fields]==list(range(6)),fields
    by_slug={r["slug"]:r for r in ROWS};result=[]
    for rank,slug,seed,mtime,name in fields:
        row=by_slug[slug]
        assert int(seed)==row["seed"] and name.strip()==row["name"] and int(mtime)>0,(slug,seed,name)
        result.append(row)
    assert len({r["slug"] for r in result})==6
    clock=re.findall(r"COMPOSITE_PACKAGE_A_NATIVE_CLOCK health=20 daylight=1 day=(\d+) simulated=(\d+) remainder=(\d+) read_only=1",contents)
    assert len(clock)==1,clock
    day,ticks,remainder=map(int,clock[0])
    assert day==6000+ticks and 0<=remainder<1_000_000_000
    print(f"COMPOSITE_PHYSICAL_NATIVE_ORDER_OK unchanged_tree=1 actual_native_order={[r['slug'] for r in result]}",flush=True)
    return result,ticks

def click_world_row(h,row):
    assert 0<=row<6 and u.GetForegroundWindow()==h
    rect=wintypes.RECT();origin=wintypes.POINT()
    assert u.GetClientRect(h,ctypes.byref(rect)) and u.ClientToScreen(h,ctypes.byref(origin))
    w,height=rect.right-rect.left,rect.bottom-rect.top
    x=origin.x+w//2;y=origin.y+int(height*(.25375+.0775*row))
    assert u.SetCursorPos(x,y);time.sleep(.4)
    actual=wintypes.POINT();assert u.GetCursorPos(ctypes.byref(actual)) and (actual.x,actual.y)==(x,y)
    for flag in (2,4):
        assert u.GetForegroundWindow()==h
        i=INPUT();i.type=0;i.union.mi=MOUSEINPUT(0,0,0,flag,0,0)
        assert u.SendInput(1,ctypes.byref(i),ctypes.sizeof(i))==1
        time.sleep(.18)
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


def observe_title(h,screens,label,phase):
    # Read-only bounded observation, never repeat input while a real
    # frame is stale. Every raw sample and PNG remains in evidence.
    for attempt in range(6):
        digest,ready=screenshot(h,screens/(f"{label}-title-{phase}-{attempt}.png"),title=True)
        if ready:
            print(f"COMPOSITE_PHYSICAL_TITLE_READY phase={phase} selected_play=0 four_cards_exact=1 gold_diamond=1 sha={digest} attempt={attempt}",flush=True)
            return
        time.sleep(.5)
    raise AssertionError(f"actual Title/Jogar presentation ambiguous: {label} phase={phase}; no further input")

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

def enter(p,h,root,row,stdout,screens,label,on,env):
    before=save_map(root);offset=len(read(stdout));play_offset=offset;path=root/"mundos"/row["slug"]/"mundo.dvxl"
    observe_title(h,screens,label,"before-play")
    physical_play_enter_once(h)
    observe_worlds(h,screens,label)
    native_order,a_ticks_before=order(root,on,env,screens,label)
    index=native_order.index(row)
    is_a=row["slug"]=="qa-modelos-nativos-199-204"
    if is_a:
        if label.endswith("-same-app-0"):assert a_ticks_before==0
        else:assert a_ticks_before>0
    _,selected=screenshot(h,screens/(label+"-menu-before.png"),menu=True)
    if selected!=index:click_world_row(h,index)
    _,selected_after=screenshot(h,screens/(label+"-menu.png"),menu=True)
    assert selected_after==index,(row["slug"],index,selected,selected_after)
    print(f"COMPOSITE_PHYSICAL_WORLD_SELECTION_OK slug={row['slug']} native_rank={index} before={selected} after={selected_after}",flush=True)
    key(h,13);wait_path(p,stdout,"Mundo carregado de ",path,offset)
    time.sleep(7)
    screenshot(h,screens/(label+"-playing.png"))
    assert "Você morreu." not in read(stdout)[play_offset:],"native player died in actual playing interval"
    assert save_map(root)==before,"open unexpectedly modified save"
    offset=len(read(stdout))
    observed_save_title(p,h,stdout,path,offset,screens,label);time.sleep(2)
    screenshot(h,screens/(label+"-saved-title.png"))
    observe_title(h,screens,label,"after-save")
    now=save_map(root)
    assert all(before[k]==now[k] for k in before if k!=row["slug"])
    assert "Você morreu." not in read(stdout)[play_offset:],"native player died before physical save/title"
    if is_a:
        # Same read-only native witness outside the extraction: verify
        # the actual release saved full health and advanced daylight,
        # without loading a second App or writing the extracted save.
        _,a_ticks_after=order(root,on,env,screens,label+"-post-a")
        assert a_ticks_after>a_ticks_before,(label,a_ticks_before,a_ticks_after)
        assert save_map(root)==now
        print(f"COMPOSITE_PHYSICAL_A_SURVIVAL_OK label={label} health=20 daylight=1 before={a_ticks_before} after={a_ticks_after} no_death=1",flush=True)
    print(f"COMPOSITE_RELEASE_PHYSICAL_ROOM_OK slug={row['slug']} native_rank={index} true_open_save_title=1",flush=True)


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

def run(root,out,env,rows,tag,on):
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
            for n,row in enumerate(rows):enter(p,h,root,row,stdout,out,f"{tag}-{n}",on,env)
            assert p.poll() is None and u.GetForegroundWindow()==h and child(exe,p.pid)==pid
            pre_game=log.read_bytes();pre_stdout=stdout.read_bytes()
            write(out/(tag+"-preclose-game.log"),pre_game)
            write(out/(tag+"-preclose-stdout.log"),pre_stdout)
            preclose_guard(pre_game);preclose_guard(pre_stdout);preclose_exact_paths(pre_stdout,root,rows)
            pre_saves=save_map(root)
            print(f"COMPOSITE_PHYSICAL_PRECLOSE_OK tag={tag} same_pid={pid} exact_pairs={len(rows)} live_errors=0 raw_game_sha={hashlib.sha256(pre_game).hexdigest()} raw_stdout_sha={hashlib.sha256(pre_stdout).hexdigest()}",flush=True)
            assert u.PostMessageW(h,0x0010,0,0)
            p.wait(timeout=45);assert p.returncode==0
        except Exception:
            print("COMPOSITE_RELEASE_FAILED_STDOUT\n"+read(stdout),flush=True)
            print("COMPOSITE_RELEASE_FAILED_GAME_LOG\n"+read(log),flush=True)
            raise
        finally:
            if p.poll() is None:
                subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],capture_output=True);p.wait(timeout=20)
            # Preserve the full raw game log on both success and refusal.
            if log.is_file():copy(log,out/(tag+"-game.log"))
    post_game=log.read_bytes();post_stdout=stdout.read_bytes()
    assert (out/(tag+"-game.log")).read_bytes()==post_game
    dropped=verify_shutdown_pair(pre_game,post_game,pre_stdout,post_stdout)
    assert p.returncode==0 and save_map(root)==pre_saves
    s=post_game.decode("utf-8","strict")
    assert "texturas externas:" in s and "carregado:" in s and "textures.zip" in s
    assert sha(exe)==digest
    print(f"COMPOSITE_NATIVE_TERMINAL_SHUTDOWN_OK tag={tag} exit0=1 exact_prefixes=2 exact_terminal_dropped={int(dropped)} live_errors=0 unchanged_saves=1",flush=True)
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
    assert os.name=="nt";shutdown_policy_self_test();work.mkdir()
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
        run(root,out,env,ROWS+[ROWS[0]],art+"-same-app",on)
        run(root,out,env,ROWS,art+"-cold",on)
        assert sha(pack)==digest and inventory(outside)==before and inventory(case/"empty-appdata")==external_appdata
        # Read actual optimized-exe saves using native current and rig-off
        # readers on this disposable copy, never distribute test binaries.
        write(root/PRIVATE,PRIVATE_BYTES)
        reader_env=clean_env(case);reader_env["TEXTURAS_MINECRAFT"]=str(pack)
        for label,reader in (("current",on),("prior",off)):
            ex=root/(label+"-reader.exe");copy(reader,ex)
            msg=process(ex,"approved_composite_package_reader",root,dict(reader_env,COMPOSITE_PACKAGE_READER="release"),out/(label+"-reader.log"))
            assert "COMPOSITE_PACKAGE_READER_OK" in msg
            assert "COMPOSITE_PACKAGE_A_RELEASE_READER_OK health=20 daylight=1" in msg
        assert inventory(outside)==before and sha(pack)==digest
        assert {p.name for p in (root/"mundos").iterdir()}=={r["slug"] for r in ROWS}
        print(f"COMPOSITE_RELEASE_EXTRACTED_OK art={art} all_six_same_app=6 all_six_cold=6 inherited_flags_cleared=1 outside_unchanged=1",flush=True)
if __name__=="__main__":main(*(Path(x).resolve() for x in sys.argv[1:]))
