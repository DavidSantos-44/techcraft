"""Actual extracted Windows wrapper/click/present QA. All copies disposable."""
import ctypes,hashlib,json,os,re,shutil,struct,subprocess,sys,time,zipfile,zlib
from pathlib import Path
from ctypes import wintypes
from disposable_stage_cleanup import owned_stage_dir
from vesper_native_process import png as t_png
repo=Path(__file__).resolve().parents[2]
def png(w,h,index,alpha=False):
    def section(kind,b):
        return struct.pack(">I",len(b))+kind+b+struct.pack(">I",zlib.crc32(kind+b)&0xffffffff)
    rows=[]
    for y in range(h):
        row=bytearray([0])
        for x in range(w):
            # High frequency authored fixture: native64 drop pages differ
            # from the nearest/averaged 16x16 hand sprite.
            row.extend(((index*37+x*13+y*3)%256,(index*73+x*5+y*11)%256,
                        (index*17+x*7+y*19)%256,0 if alpha and (x+y)%4!=0 else 255))
        rows.append(bytes(row))
    return b"\x89PNG\r\n\x1a\n"+section(b"IHDR",struct.pack(">IIBBBBB",w,h,8,6,0,0,0))+section(b"IDAT",zlib.compress(b"".join(rows)))+section(b"IEND",b"")
def fixture(path):
    rust=(repo/"jogo/src/texpack.rs").read_text(encoding="utf-8").split("const DROP_ITEM_ASSETS:",1)[1].split("\n};",1)[0]
    paths=list(dict.fromkeys(re.findall(r'"([^"\n]+/[^"\n]+)"',rust)))
    assert len(paths)>=40
    pixels={name:(64,64,False) for name in paths}
    for name in ["block/stone","block/dirt","block/grass_block_top","block/mycelium_top","block/mycelium_side","block/grass_block_snow","item/potion_overlay","item/tipped_arrow_head","item/spawn_egg_overlay"]:
        pixels[name]=(64,64,False)
    for name in ["item/tipped_arrow_base","item/lingering_potion","item/spawn_egg"]:
        pixels[name]=(64,64,True)
    for name in ["parrot_red_blue","parrot_blue","parrot_green","parrot_yellow_blue","parrot_grey"]:
        pixels["entity/parrot/"+name]=(64,64,False)
    pixels["entity/cat/ocelot"]=(64,32,False)
    for name in ["brown","white","black","white_splotched","gold","salt"]:
        pixels["entity/rabbit/"+name]=(64,32,False)
    pixels["models/armor/iron_layer_1"]=(64,32,False)
    with zipfile.ZipFile(path,"x",zipfile.ZIP_DEFLATED) as z:
        for i,(name,(w,h,a)) in enumerate(pixels.items()):
            z.writestr("assets/minecraft/textures/"+name+".png",png(w,h,i+1,a))
    print(f"FEEDBACK_STRESS_AUTHORED_PACK_OK optional_paths={len(paths)} sheets={len(pixels)} no_external_art=1")

def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def clean(root,art=False):
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper()!="TEXTURAS_MINECRAFT"}
    env.update(TECHCRAFT_UPDATE_URL="off",TECHCRAFT_BREJO="1",JOGO_SEM_PAUSA="1",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    if not art:env["TEXTURAS_MINECRAFT"]="off"
    (root/"empty-java").mkdir(exist_ok=True);(root/"empty-appdata").mkdir(exist_ok=True)
    return env
def wait_log(p,log,marker,sec=180):
    for _ in range(sec*2):
        if p.poll() is not None:raise RuntimeError(f"wrapper exited {p.returncode}")
        s=log.read_text(encoding="utf-8",errors="replace") if log.is_file() else ""
        if marker in s:return s
        time.sleep(.5)
    raise RuntimeError(f"missing {marker}: {s[-8000:]}")
def actual_child(exe,wrapper):
    # Read only exact CI executable and its parent chain, in UTF-8.
    def query(f):
        cmd="$OutputEncoding=[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); Get-CimInstance Win32_Process -Filter \""+f+"\" | Select-Object ProcessId,ParentProcessId,ExecutablePath,CommandLine | ConvertTo-Json -Compress"
        raw=subprocess.check_output(["powershell.exe","-NoProfile","-Command",cmd],encoding="utf-8",errors="strict")
        if not raw.strip():return []
        v=json.loads(raw);return v if isinstance(v,list) else [v]
    for r in query("Name='"+exe.name+"'"):
        if r.get("ExecutablePath") and Path(r["ExecutablePath"]).resolve()==exe.resolve():
            pid=int(r["ProcessId"]);ancestor=int(r["ParentProcessId"]);seen=set()
            while ancestor!=wrapper and ancestor not in seen:
                seen.add(ancestor);rows=query("ProcessId="+str(ancestor))
                if len(rows)!=1:break
                ancestor=int(rows[0]["ParentProcessId"])
            if ancestor==wrapper:return pid,r["CommandLine"]
    raise RuntimeError("no exact child executable under actual wrapper")
def click_row(pid,row,scroll=0):
    u=ctypes.windll.user32;u.SetProcessDPIAware()
    u.GetForegroundWindow.restype=wintypes.HWND
    u.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
    u.GetClientRect.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.RECT)]
    u.ClientToScreen.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.POINT)]
    u.SetForegroundWindow.argtypes=[wintypes.HWND]
    u.ShowWindowAsync.argtypes=[wintypes.HWND,ctypes.c_int]
    u.IsWindowVisible.argtypes=[wintypes.HWND]
    u.SetWindowPos.argtypes=[wintypes.HWND,wintypes.HWND,ctypes.c_int,ctypes.c_int,ctypes.c_int,ctypes.c_int,wintypes.UINT]
    cbtype=ctypes.WINFUNCTYPE(wintypes.BOOL,wintypes.HWND,wintypes.LPARAM);found=[]
    @cbtype
    def collect(h,l):
        owner=wintypes.DWORD();u.GetWindowThreadProcessId(h,ctypes.byref(owner))
        if owner.value==pid and u.IsWindowVisible(h):found.append(h);return False
        return True
    for _ in range(120):
        found.clear();u.EnumWindows(collect,0)
        if found:break
        time.sleep(.5)
    assert found;h=found[0];u.ShowWindowAsync(h,9);u.SetForegroundWindow(h);time.sleep(.5)
    if u.GetForegroundWindow()!=h:
        u.keybd_event(18,0,0,0);u.keybd_event(18,0,2,0);u.SetForegroundWindow(h);time.sleep(.5)
    assert u.GetForegroundWindow()==h
    sw,sh=u.GetSystemMetrics(0),u.GetSystemMetrics(1)
    u.SetWindowPos(h,None,4,4,min(1040,sw-8),min(750,sh-8),0x44);time.sleep(1)
    scan=u.MapVirtualKeyW(13,0);u.keybd_event(13,scan,0,0);time.sleep(.3);u.keybd_event(13,scan,2,0)
    time.sleep(8)
    r=wintypes.RECT();o=wintypes.POINT();assert u.GetClientRect(h,ctypes.byref(r)) and u.ClientToScreen(h,ctypes.byref(o))
    x=o.x+(r.right-r.left)//2;y=o.y+int((r.bottom-r.top)*.5)
    assert 0<=x<sw and 0<=y<sh
    u.SetCursorPos(x,y)
    for _ in range(scroll):u.mouse_event(0x0800,0,0,-120,0);time.sleep(.85)
    if scroll:time.sleep(3)
    # Native shell_click opens only the currently selected row; wheel above
    # actually moves selection for every non-first row, even on first page.
    assert row==min(scroll,5)
    print(f"G82_REAL_WORLD_SELECTED_INPUT wheel_steps={scroll} visible_row={row}",flush=True)
    y=o.y+int((r.bottom-r.top)*(.25375+.0775*row));assert 0<=y<sh
    assert u.GetForegroundWindow()==h
    u.SetCursorPos(x,y);time.sleep(.4);u.mouse_event(2,0,0,0,0);time.sleep(.3);u.mouse_event(4,0,0,0,0)
def save_hashes(root):return {p.relative_to(root).as_posix():sha(p) for p in root.rglob("mundo.dvxl")}
def gui(copy,wrapper,exe,log,row,scroll,markers,art=False,extra=()):
    before=save_hashes(copy);env=clean(copy,art)
    with (copy/"qa-ui.stdout").open("wb") as out:
        p=subprocess.Popen(["cmd.exe","/d","/c",wrapper,*map(str,extra)],cwd=copy,env=env,stdout=out,stderr=subprocess.STDOUT)
        try:
            s=wait_log(p,log,"primeiro frame apresentado",240)
            pid,command=actual_child(exe,p.pid);assert "--techcraft-" not in command and "--qa-" not in command,command
            click_row(pid,row,scroll)
            for marker in markers:s=wait_log(p,log,marker,180)
            assert "gpu: erro nao capturado" not in s and "gpu: device perdido" not in s
            assert "TECHCRAFT_LAUNCH_ROOT_REFUSED" not in s
            print(s,flush=True)
        finally:
            subprocess.run(["taskkill","/PID",str(p.pid),"/T","/F"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            try:p.wait(timeout=20)
            except subprocess.TimeoutExpired:p.kill();p.wait()
    assert save_hashes(copy)==before
    return s
def atlas(s,root):
    expected={"parrot":True,"ocelot":any((root/m).is_file() for m in ("ocelot-bancada.cfg","ocelot-breed-bancada.cfg","ocelot-natural-bancada.cfg","spawn-egg-bancada.cfg")),"eggs":(root/"spawn-egg-bancada.cfg").is_file(),"skeleton":(root/"skeleton-trap-bancada.cfg").is_file()}
    for key,v in expected.items():assert f"{key}={str(v).lower()}" in s
    for key,v in expected.items():
        if v:assert f"FEEDBACK_ATLAS_{key.upper()}_LOCAL true" in s,key
    l=re.search(r"FEEDBACK_ATLAS_LIVE parrot=(true|false) ocelot=(true|false) eggs=(true|false) skeleton=(true|false) held_min=(\d+) drop_end=(\d+) max=(\d+)",s);assert l
    mandatory,live_drop,actual=map(int,l.groups()[4:])
    b=re.search(r"FEEDBACK_ATLAS_BUDGET wanted=(\d+) reserved=(\d+) desired=(\d+) drop_end=(\d+) max=(\d+)",s);assert b
    wanted,reserved,desired,drop_end,cap=map(int,b.groups())
    assert cap==actual and reserved==wanted and drop_end==live_drop
    assert drop_end==min(desired,cap-reserved) and drop_end>=mandatory
    if all(expected.values()) and (root/"equine-egg-bancada.cfg").is_file():
        assert wanted==reserved==28
        if cap==2048:assert desired>drop_end
    print(f"G82_EXTRACTED_LOCAL_ATLAS_OK reserved={reserved} mandatory={mandatory} trimmed={desired-drop_end}")
def probe(root,base,slug,index,scroll,art,marker):
    copy=base/("normal-"+str(index)+"-"+str(int(art)));shutil.copytree(root,copy)
    if art:fixture(copy/"textures.zip")
    markers=["GENERAL82_NORMAL_VISIBLE_ROW_OK slug="+slug,"GENERAL82_NORMAL_GALLERY_OFF_OK"]
    if marker:markers.append(marker)
    s=gui(copy,"Jogar-Geral.cmd",copy/"TechCraft.exe",copy/"jogo.log",index-scroll,index,markers,art)
    if art:atlas(s,copy)
def t_root_check(copy,t,art):
    # Existing explicit read-only scope checker prints TECHCRAFT_LAUNCH_ROOT_OK.
    # The actual noargs GUI instead logs the same authenticated canonical root.
    before=save_hashes(copy)
    r=t/"qa-end-nativo";env=clean(copy,False);env.pop("TECHCRAFT_BREJO",None)
    assert not (r/"jogo.log").exists()
    env.update(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(r),
        TECHCRAFT_QA_END_NATIVO_ROOT=str(r),TECHCRAFT_QA_PHANTOM_ROOT=str(r),
        TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1",TECHCRAFT_JAVA_REF=str(art))
    q=subprocess.run([str(t/"techcraft-morcego-t.exe"),"--techcraft-launch-root-check"],cwd=r,env=env,capture_output=True,encoding="utf-8",errors="strict",timeout=60)
    data=q.stdout+q.stderr;print(data,flush=True)
    assert q.returncode==0
    m=re.search(r"TECHCRAFT_LAUNCH_ROOT_OK mode=T root=(.+)",data);assert m and same_root(m.group(1).strip(),r)
    assert save_hashes(copy)==before and not (r/"jogo.log").exists()
def same_root(value,expected):
    def norm(p):
        q=str(Path(p).resolve())
        if q.startswith("\\\\?\\"):q=q[4:]
        return os.path.normcase(q)
    return norm(value)==norm(expected)
def main(root):
    m=json.loads((root/"versao-geral82.json").read_text(encoding="utf-8"));slugs=m["normal_worlds"]
    before=save_hashes(root)
    with owned_stage_dir(prefix="g82-extracted-ui-") as td:
        base=Path(td)
        probe(root,base,slugs[0],0,0,False,"GENERAL82_GEODO_PRESENT_OK")
        probe(root,base,slugs[1],1,0,True,"GENERAL82_IRISARA_PRESENT_OK")
        probe(root,base,slugs[2],2,0,True,"GENERAL82_IRISARA_PRESENT_OK")
        if len(slugs)>3:
            i=len(slugs)-1;probe(root,base,slugs[i],i,max(0,i-5),False,None)
        # T local fixture is authored in CI only, not shipped. Both genuine signed rooms.
        art=base/"authored-local-T.jar"
        with zipfile.ZipFile(art,"x",zipfile.ZIP_DEFLATED) as z:
            z.writestr("assets/minecraft/textures/entity/bat.png",t_png(64,64))
            z.writestr("assets/minecraft/textures/entity/endermite.png",t_png(64,32))
        for i,marker in enumerate(("GENERAL82_VESPER_T_PRESENT_OK","GENERAL82_FENDA_T_PRESENT_OK")):
            copy=base/("T-"+str(i));shutil.copytree(root,copy);t=copy/"Morcego-T"
            t_root_check(copy,t,art)
            s=gui(copy,"Jogar-Morcego.cmd",t/"techcraft-morcego-t.exe",t/"qa-end-nativo"/"jogo.log",i,i,["raiz geral autenticada:",marker],False,(art,))
            m=re.search(r"raiz geral autenticada: (.+)",s);assert m and same_root(m.group(1).strip(),t/"qa-end-nativo")
            v=re.search(re.escape(marker)+r" indices=(\d+)",s);assert v and int(v.group(1))>0
            if i==1:assert "local_tile=1" in s
            print("G82_EXTRACTED_T_REAL_ROOT_OK noargs_authenticated_canonical=1 exact_mode_check_stdout=1",flush=True)
        print("G82_EXTRACTED_ACTUAL_LAUNCHERS_OK normal_cmd=1 actual_new_rows=3 last_scroll=1 T_two_rows=2 no_proof_args=1")
    assert save_hashes(root)==before
if __name__=="__main__":main(Path(sys.argv[1]).resolve())
