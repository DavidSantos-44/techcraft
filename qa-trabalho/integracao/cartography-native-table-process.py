#!/usr/bin/env python3
"""MCT private actual app physical placement/menu, no save or ordinary scope."""
import os,sys,pathlib,tempfile,shutil,subprocess,time,ctypes as C
import map_app_live_process as mgl
from map_app_live_craft_process import Input
mgl.TITLE="TechCraft MCT QA - bancada nativa"
sha=mgl.sha;files=mgl.files;wait=mgl.wait;stop=mgl.stop
LEAF="qa-cartography-table-native";ARG="--techcraft-cartography-table-native"
class CapturedInput(Input):
    def place_actual_window(self):
        # MCT begins in native Playing with App-owned cursor capture. The
        # inherited title-menu helper must not move or unclip this window.
        W=self.W;u=self.u;self.focus()
        rect=W.RECT();origin=W.POINT(0,0)
        assert u.GetClientRect(self.h,C.byref(rect)) and u.ClientToScreen(self.h,C.byref(origin))
        width=rect.right-rect.left;height=rect.bottom-rect.top
        vx,vy,vw,vh=[u.GetSystemMetrics(i) for i in (76,77,78,79)]
        assert width>0 and height>0 and vx<=origin.x and vy<=origin.y and origin.x+width<=vx+vw and origin.y+height<=vy+vh,("MCT actual captured client outside virtual desktop",origin.x,origin.y,width,height,vx,vy,vw,vh)
        clip=W.RECT();cursor=W.POINT();assert u.GetClipCursor(C.byref(clip)) and u.GetCursorPos(C.byref(cursor))
        assert clip.right-clip.left==clip.bottom-clip.top==1 and origin.x<=clip.left<origin.x+width and origin.y<=clip.top<origin.y+height,(clip.left,clip.top,clip.right,clip.bottom)
        assert (cursor.x,cursor.y)==(clip.left,clip.top)
        target=u.WindowFromPoint(cursor);assert target and u.GetAncestor(target,2)==self.h and u.GetForegroundWindow()==self.h
        # Later menu clicks still use inherited physical target/cursor/
        # foreground checks; the app itself must release its cursor.
        self.bounds=(vx,vy,vx+vw,vy+vh)
        print(f"MCT_OS_CAPTURED_WINDOW_OK client={origin.x},{origin.y},{width},{height} clip={clip.left},{clip.top},{clip.right},{clip.bottom} desktop={vx},{vy},{vw},{vh} foreground=1 cursor_owner=1 full_client=1 no_move_or_unclip=1",flush=True)
def run():
    app,ordinary,outer,marked,plain,source=sys.argv[1:]
    initial=pathlib.Path(outer).read_bytes();foreign=[pathlib.Path(x).read_bytes() for x in (marked,plain)]
    assert initial[:4]==b"MCT1" and foreign[0][:8]==b"DVXLMCO1" and foreign[1][:4]==b"DVXL"
    with tempfile.TemporaryDirectory(prefix="tc-mct-") as d:
        tmp=pathlib.Path(d).resolve();p=tmp/"package";p.mkdir();exe=p/("TechCraft.exe" if os.name=="nt" else "TechCraft")
        shutil.copy2(app,exe);(p/"atualizador.txt").write_bytes(b"off\n")
        root=p/LEAF;root.mkdir();save=root/"pristine.mct";save.write_bytes(initial)
        mark=root/(LEAF+"-root.txt");manifest=p/"cartography-table-native-manifest.txt";esha=sha(exe.read_bytes());init=sha(initial)
        def bind(hash=esha,initial_sha=init):
            manifest.write_bytes(f"TECHCRAFT MCT TRANSIENT MANIFEST 1\nsource={source}\nexe_sha256={hash}\ninitial_sha256={initial_sha}\nseed=815432\nupdater=off\n".encode())
            mark.write_bytes(f"TECHCRAFT MCT TRANSIENT ROOT 1\nmode=MCT\nsource={source}\nexe_sha256={hash}\ninitial_sha256={initial_sha}\nseed=815432\nrelative={LEAF}\n".encode())
        bind()
        base={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper() not in ("TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME")}
        base.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MCT",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE="1")
        rejected=0
        def refuse(args,e,cwd,binary=exe):
            nonlocal rejected
            old=files(p)
            r=subprocess.run([str(binary),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=35)
            assert r.returncode!=0 and b"MCT_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(p)==old;rejected+=1
        refuse([],base,p);refuse([ARG],base,root);refuse([ARG],env,p)
        refuse([ARG],env,root,pathlib.Path(ordinary).resolve())
        for bad in ("--techcraft-map-app-live-craft","--techcraft-map-app-transaction","--techcraft-cartography-table-native-proof"):refuse([bad],env,root)
        for k,v in {"TECHCRAFT_GERAL_LAUNCH_MODE":"MLC","TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE":"0","TECHCRAFT_QA_MAP_APP_LIVE_CRAFT":"1","TECHCRAFT_GERAL_LAUNCH_ROOT":LEAF,"TEXTURAS_MINECRAFT":"on","TECHCRAFT_ECOSSISTEMA":"1","MINECRAFT_HOME":str(tmp/"fake-java")}.items():refuse([ARG],dict(env,**{k:v}),root)
        bind("0"*64);refuse([ARG],env,root);bind()
        bind(esha,"0"*64);refuse([ARG],env,root);bind()
        marker=mark.read_bytes();mark.write_bytes(b"foreign");refuse([ARG],env,root);mark.write_bytes(marker)
        for b in foreign+[initial[:-1]+bytes([initial[-1]^1])]:
            save.write_bytes(b);refuse([ARG],env,root)
        save.write_bytes(initial)
        extra=root/"foreign-temp";extra.write_bytes(b"preserve");refuse([ARG],env,root);assert extra.read_bytes()==b"preserve";extra.unlink()
        before=files(p)
        def exact():assert files(p)==before and save.read_bytes()==initial
        seq=0
        def session(fn):
            nonlocal seq
            seq+=1;out=tmp/f"mct-{seq}.log"
            with out.open("wb") as log:
                proc=subprocess.Popen([str(exe),ARG],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT)
                def logs():return out.read_text(errors="replace").splitlines()
                def frame(pred=lambda k:True):
                    def get():
                        rows=[x for x in logs() if x.startswith("MCT_FRAME_OK ")]
                        if not rows:return None
                        k=dict(x.split("=",1) for x in rows[-1].split()[1:])
                        assert k["saves"]=="0" and k["resident"]=="1" and int(k["drawn"])>0 and int(k["quads"])>0 and k["input_sha"]==init and k["source"]==source
                        if not pred(k):return None
                        print(rows[-1],flush=True);return k
                    return wait(proc,get)
                try:
                    first=frame(lambda k:k["placed"]==k["menu"]=="0" and k["stock"]=="1" and k["ray"]=="3")
                    ui=CapturedInput(proc.pid);assert any("MCT_SAVE_REFUSED transient_no_save=1" in x for x in logs());exact()
                    fn(proc,ui,frame,logs,first)
                except Exception:
                    print(out.read_text(errors="replace")[-60000:],flush=True);raise
                finally:stop(proc)
        def refuse_input(proc,ui,logs,action):
            n=sum(x.startswith("MCT_INPUT_REFUSED ") for x in logs());action()
            wait(proc,lambda:sum(x.startswith("MCT_INPUT_REFUSED ") for x in logs())>n);exact()
        def left_game(ui):
            if os.name=="nt":
                ui.focus();assert not ui.u.GetAsyncKeyState(1)&0x8000
                ui.send_mouse(2);time.sleep(.2)
                try:assert ui.u.GetAsyncKeyState(1)&0x8000
                finally:ui.send_mouse(4)
                time.sleep(.25);assert not ui.u.GetAsyncKeyState(1)&0x8000
            else:ui.x("click",1)
        def full(proc,ui,frame,logs,first):
            for action in [lambda:ui.key("w"),lambda:ui.key("q"),lambda:ui.key("Escape"),lambda:left_game(ui)]:
                refuse_input(proc,ui,logs,action)
            assert frame()["stock"]=="1"
            ui.look(-240);frame(lambda k:k["ray"]=="0")
            refuse_input(proc,ui,logs,ui.mouse_right);assert frame()["stock"]=="1"
            ui.look(240);restored=frame(lambda k:k["ray"]=="3" and abs(float(k["pitch"])-float(first["pitch"]))<.005 and abs(float(k["yaw"])-float(first["yaw"]))<.005)
            assert restored["placed"]=="0";exact()
            ui.mouse_right();placed=frame(lambda k:k["placed"]=="1" and k["stock"]=="0" and k["ray"]=="4206")
            assert placed["mesh"]!=first["mesh"] and placed["menu"]=="0"
            assert any(x.startswith("MCT_NATIVE_PLACE_OK support=stone actual_voxel=4206 target=5,150,5 survival_debit=1 sentinel=1 no_save=1") for x in logs())
            assert any(x.startswith("MCT_NATIVE_MESH_OK placed=1 ") and "workers=0" in x for x in logs());exact()
            ui.mouse_right();menu=frame(lambda k:k["menu"]==k["menu_proven"]=="1" and k["serial"]=="1")
            w,h=map(int,menu["size"].split("x"))
            for x,y in [(-.42,.17),(-.15,.17),(.35,.17)]:
                px=round((x+1)*.5*w);py=round((1-y)*.5*h)
                for right in (False,True):refuse_input(proc,ui,logs,lambda px=px,py=py,right=right:ui.click(px,py,right=right))
            refuse_input(proc,ui,logs,ui.close)
            still=frame(lambda k:k["menu"]==k["menu_proven"]=="1" and k["serial"]=="1");assert still["stock"]=="0"
            ui.key("Escape");frame(lambda k:k["menu"]=="0")
            ui.mouse_right();frame(lambda k:k["menu"]==k["menu_proven"]=="1" and k["serial"]=="2")
            assert sum(x.startswith("MCT_MENU_GPU_OK ") for x in logs())==2
            ui.key("Escape");frame(lambda k:k["menu"]=="0")
            refuse_input(proc,ui,logs,lambda:ui.key("Escape"))
            exact();ui.close();assert proc.wait(35)==0 and any(x.startswith("MCT_NATIVE_CLOSE_OK") for x in logs());exact()
        session(full)
        def cold(proc,ui,frame,logs,first):
            assert first["stock"]=="1" and first["placed"]=="0"
            exact();ui.close();assert proc.wait(35)==0;exact()
        session(cold)
        def stale(proc,ui,frame,logs,first):
            exact();extra.write_bytes(b"foreign live temp");changed=files(p)
            assert proc.wait(35)!=0 and any("MCT_REFUSED" in x for x in logs());assert files(p)==changed and extra.read_bytes()==b"foreign live temp"
            extra.unlink();exact()
        session(stale)
        print(f"MCT_PROCESS_OK rejected={rejected} actual_native_place=1 survival_debit=1 actual_native_ray=1 actual_readonly_gpu_menu=2 native_close=1 cold_pristine=1 stale_unchanged=1 no_save=1 no_ordinary=1",flush=True)
def windows_ci_display_run():
    # Never touch an owner's desktop. Only this explicit disposable Actions
    # proof may request a supported temporary native display mode. No
    # CDS_UPDATEREGISTRY, no persistent settings, no fabricated dimensions.
    assert os.name=="nt" and os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("RUNNER_OS")=="Windows" and os.environ.get("TECHCRAFT_QA_MCT_CI_DISPLAY")=="1","MCT mode setup only on disposable CI"
    from ctypes import wintypes as W
    u=C.windll.user32;u.SetProcessDPIAware()
    class POINTL(C.Structure):_fields_=[("x",W.LONG),("y",W.LONG)]
    class DISPLAY(C.Structure):_fields_=[("dmPosition",POINTL),("dmDisplayOrientation",W.DWORD),("dmDisplayFixedOutput",W.DWORD)]
    class PRINTER(C.Structure):_fields_=[("dmOrientation",C.c_short),("dmPaperSize",C.c_short),("dmPaperLength",C.c_short),("dmPaperWidth",C.c_short),("dmScale",C.c_short),("dmCopies",C.c_short),("dmDefaultSource",C.c_short),("dmPrintQuality",C.c_short)]
    class U1(C.Union):_fields_=[("display",DISPLAY),("printer",PRINTER)]
    class U2(C.Union):_fields_=[("dmDisplayFlags",W.DWORD),("dmNup",W.DWORD)]
    class DM(C.Structure):
        _fields_=[("dmDeviceName",W.WCHAR*32),("dmSpecVersion",W.WORD),("dmDriverVersion",W.WORD),("dmSize",W.WORD),
                  ("dmDriverExtra",W.WORD),("dmFields",W.DWORD),("u1",U1),("dmColor",C.c_short),("dmDuplex",C.c_short),("dmYResolution",C.c_short),
                  ("dmTTOption",C.c_short),("dmCollate",C.c_short),("dmFormName",W.WCHAR*32),("dmLogPixels",W.WORD),
                  ("dmBitsPerPel",W.DWORD),("dmPelsWidth",W.DWORD),("dmPelsHeight",W.DWORD),("u2",U2),("dmDisplayFrequency",W.DWORD),
                  ("dmICMMethod",W.DWORD),("dmICMIntent",W.DWORD),("dmMediaType",W.DWORD),("dmDitherType",W.DWORD),("dmReserved1",W.DWORD),("dmReserved2",W.DWORD),("dmPanningWidth",W.DWORD),("dmPanningHeight",W.DWORD)]
    assert C.sizeof(DM)==220,("unexpected native DEVMODEW size",C.sizeof(DM))
    u.EnumDisplaySettingsW.argtypes=[W.LPCWSTR,W.DWORD,C.POINTER(DM)];u.EnumDisplaySettingsW.restype=W.BOOL
    u.ChangeDisplaySettingsW.argtypes=[C.POINTER(DM),W.DWORD];u.ChangeDisplaySettingsW.restype=W.LONG
    u.GetSystemMetrics.argtypes=[C.c_int];u.GetSystemMetrics.restype=C.c_int
    def enum(index):
        d=DM();d.dmSize=C.sizeof(DM);d.dmDriverExtra=0
        return d if u.EnumDisplaySettingsW(None,index,C.byref(d)) else None
    def physical(d):return (int(d.dmPelsWidth),int(d.dmPelsHeight),int(d.dmBitsPerPel),int(d.dmDisplayFrequency),int(d.u1.display.dmDisplayOrientation))
    def virtual():return tuple(u.GetSystemMetrics(i) for i in (76,77,78,79))
    original=enum(0xffffffff);assert original is not None and original.dmDriverExtra==0,"unable to inspect safe complete actual current CI display mode"
    original_mode=physical(original);original_virtual=virtual()
    print(f"MCT_CI_DISPLAY_BEFORE mode={original_mode} virtual={original_virtual}",flush=True)
    if original_mode[:2]==(1920,1080) and original_virtual[2:]==(1920,1080):
        print("MCT_CI_DISPLAY_KEEP supported_actual_bounds=1",flush=True);run();return
    modes=[];i=0
    while True:
        assert i<4096,"too many native modes; stop bounded enumeration"
        d=enum(i)
        if d is None:break
        modes.append(d);i+=1
    unique=sorted(set(physical(d) for d in modes))
    print(f"MCT_CI_DISPLAY_SUPPORTED modes={unique}",flush=True)
    def preference(d):
        return (d.dmBitsPerPel!=original.dmBitsPerPel,d.dmDisplayFrequency!=original.dmDisplayFrequency)
    candidates=sorted([d for d in modes if d.dmDriverExtra==0 and d.dmPelsWidth==1920 and d.dmPelsHeight==1080 and d.dmBitsPerPel>=24 and d.u1.display.dmDisplayOrientation==original.u1.display.dmDisplayOrientation],key=preference)
    chosen=None
    for d in candidates:
        # CDS_TEST only queries driver acceptance, does not change display.
        code=u.ChangeDisplaySettingsW(C.byref(d),0x2)
        print(f"MCT_CI_DISPLAY_TEST mode={physical(d)} status={code}",flush=True)
        if code==0:chosen=d;break
    assert chosen is not None,"exact supported 1920x1080 native CI mode unavailable"
    changed=False
    try:
        # One actual temporary change; flags zero intentionally avoid
        # CDS_UPDATEREGISTRY. Do not try another mode if this fails.
        code=u.ChangeDisplaySettingsW(C.byref(chosen),0)
        changed=code==0
        assert changed,("temporary CI mode apply refused",physical(chosen),code)
        until=time.monotonic()+10
        while time.monotonic()<until:
            current=enum(0xffffffff);v=virtual()
            if current is not None and physical(current)==physical(chosen) and v[2:]==(1920,1080):break
            time.sleep(.2)
        current=enum(0xffffffff);v=virtual()
        assert current is not None and physical(current)==physical(chosen) and v[2:]==(1920,1080),("applied real mode/virtual bounds mismatch",physical(chosen),physical(current) if current else None,v)
        print(f"MCT_CI_DISPLAY_ACTIVE mode={physical(current)} virtual={v} temporary=1",flush=True)
        run()
    finally:
        if changed:
            code=u.ChangeDisplaySettingsW(C.byref(original),0)
            assert code==0,("temporary CI display restore failed",code,original_mode)
            until=time.monotonic()+10
            while time.monotonic()<until:
                current=enum(0xffffffff)
                if current is not None and physical(current)==original_mode and virtual()==original_virtual:break
                time.sleep(.2)
            current=enum(0xffffffff)
            assert current is not None and physical(current)==original_mode and virtual()==original_virtual,("CI display restore mismatch",original_mode,physical(current) if current else None,original_virtual,virtual())
            print(f"MCT_CI_DISPLAY_RESTORED mode={physical(current)} virtual={virtual()} verified=1",flush=True)
if __name__=="__main__":
    if os.name=="nt":windows_ci_display_run()
    else:run()
