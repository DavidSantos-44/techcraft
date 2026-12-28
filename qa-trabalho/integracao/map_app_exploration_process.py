#!/usr/bin/env python3
"""Actual MGE App/Gfx OS input and two-state MCQ2 replacement. Disposable QA."""
import ctypes as C,hashlib,os,pathlib,shutil,struct,subprocess,sys,tempfile,time,zlib
sha=lambda b:hashlib.sha256(b).hexdigest()
def files(root):return {str(p.relative_to(root)):sha(p.read_bytes()) for p in root.rglob("*") if p.is_file()}
def wait(p,pred,seconds=180):
    until=time.monotonic()+seconds
    while time.monotonic()<until:
        v=pred()
        if v:return v
        if p.poll() is not None:break
        time.sleep(.1)
    raise AssertionError(f"missing actual GUI event/frame, rc={p.poll()}")
def stop(p):
    if p.poll() is None:
        p.terminate()
        try:p.wait(10)
        except subprocess.TimeoutExpired:p.kill();p.wait()
TITLE="TechCraft MGE QA - resident map"
class OSInput:
    def __init__(self,pid):
        if os.name=="nt":
            from ctypes import wintypes as W
            self.W=W;self.u=C.windll.user32;self.u.SetProcessDPIAware()
            u=self.u
            u.FindWindowW.restype=W.HWND;u.FindWindowW.argtypes=[W.LPCWSTR,W.LPCWSTR]
            u.GetForegroundWindow.restype=W.HWND
            u.SetForegroundWindow.argtypes=[W.HWND]
            u.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
            u.GetClientRect.argtypes=[W.HWND,C.POINTER(W.RECT)]
            u.GetWindowRect.argtypes=[W.HWND,C.POINTER(W.RECT)]
            u.SetWindowPos.argtypes=[W.HWND,W.HWND,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]
            u.GetSystemMetrics.argtypes=[C.c_int];u.GetSystemMetrics.restype=C.c_int
            u.GetClipCursor.argtypes=[C.POINTER(W.RECT)]
            u.ClientToScreen.argtypes=[W.HWND,C.POINTER(W.POINT)]
            u.GetCursorPos.argtypes=[C.POINTER(W.POINT)]
            u.WindowFromPoint.argtypes=[W.POINT];u.WindowFromPoint.restype=W.HWND
            u.GetAncestor.argtypes=[W.HWND,W.UINT];u.GetAncestor.restype=W.HWND
            u.GetAsyncKeyState.argtypes=[C.c_int];u.GetAsyncKeyState.restype=C.c_short
            u.MapVirtualKeyW.argtypes=[W.UINT,W.UINT];u.MapVirtualKeyW.restype=W.UINT
            u.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
            self.h=u.FindWindowW(None,TITLE);assert self.h
            owner=W.DWORD();assert u.GetWindowThreadProcessId(self.h,C.byref(owner)) and owner.value==pid,(owner.value,pid)
            # The harness uses actual OS mouse/key input; verifies the
            # foreground window, physical client target and insertion.
            # No App-event injection and no retry of any ownership click.
            ULONG_PTR=C.c_size_t
            class MI(C.Structure):_fields_=[("dx",W.LONG),("dy",W.LONG),("data",W.DWORD),("flags",W.DWORD),("time",W.DWORD),("extra",ULONG_PTR)]
            class KI(C.Structure):_fields_=[("vk",W.WORD),("scan",W.WORD),("flags",W.DWORD),("time",W.DWORD),("extra",ULONG_PTR)]
            class HI(C.Structure):_fields_=[("message",W.DWORD),("low",W.WORD),("high",W.WORD)]
            class U(C.Union):_fields_=[("mi",MI),("ki",KI),("hi",HI)]
            class I(C.Structure):_fields_=[("kind",W.DWORD),("data",U)]
            self.MI=MI;self.KI=KI;self.U=U;self.I=I
            u.SendInput.argtypes=[W.UINT,C.POINTER(I),C.c_int];u.SendInput.restype=W.UINT
            self.place_actual_window()
            self.focus()
        else:
            self.h=subprocess.check_output(["xdotool","search","--name","^"+TITLE+"$"],text=True).splitlines()[-1]
            self.x("windowfocus","--sync",self.h)
    def x(self,*args):subprocess.run(["xdotool",*map(str,args)],check=True,timeout=20)
    def place_actual_window(self):
        W=self.W;u=self.u
        a=W.RECT();win=W.RECT();origin=W.POINT(0,0)
        assert u.GetClientRect(self.h,C.byref(a)) and u.GetWindowRect(self.h,C.byref(win)) and u.ClientToScreen(self.h,C.byref(origin))
        width=a.right-a.left;height=a.bottom-a.top
        vx,vy,vw,vh=[u.GetSystemMetrics(i) for i in (76,77,78,79)]
        clip=W.RECT();assert u.GetClipCursor(C.byref(clip))
        bounds=(max(vx,clip.left),max(vy,clip.top),min(vx+vw,clip.right),min(vy+vh,clip.bottom))
        print(f"MGE_OS_WINDOW_BEFORE client_origin={origin.x},{origin.y} size={width}x{height} virtual={vx},{vy},{vw},{vh} clip={clip.left},{clip.top},{clip.right},{clip.bottom}",flush=True)
        assert width<=bounds[2]-bounds[0] and height<=bounds[3]-bounds[1],("actual full client cannot fit virtual desktop/clip",width,height,bounds)
        # Preserve the actual client size and its Gfx/layout. Move only
        # the existing CI window so its entire client lies on desktop.
        x=bounds[0]-(origin.x-win.left);y=bounds[1]-(origin.y-win.top)
        assert u.SetWindowPos(self.h,None,x,y,0,0,0x1|0x4|0x10),"OS window placement failed"
        time.sleep(.50)
        b=W.RECT();p=W.POINT(0,0);assert u.GetClientRect(self.h,C.byref(b)) and u.ClientToScreen(self.h,C.byref(p))
        assert (b.right-b.left,b.bottom-b.top)==(width,height),"OS placement changed actual client geometry"
        assert bounds[0]<=p.x and bounds[1]<=p.y and p.x+width<=bounds[2] and p.y+height<=bounds[3],("client clipped after placement",(p.x,p.y,width,height),bounds)
        self.bounds=bounds
        print(f"MGE_OS_WINDOW_PLACED client_origin={p.x},{p.y} size={width}x{height} full_client_visible=1",flush=True)
    def focus(self):
        if self.u.GetForegroundWindow()!=self.h:self.u.SetForegroundWindow(self.h)
        until=time.monotonic()+3
        while self.u.GetForegroundWindow()!=self.h and time.monotonic()<until:time.sleep(.05)
        assert self.u.GetForegroundWindow()==self.h,"MGE window is not the actual foreground"
    def send_mouse(self,flag):
        v=self.I();v.kind=0;v.data.mi=self.MI(0,0,0,flag,0,0)
        assert self.u.SendInput(1,C.byref(v),C.sizeof(v))==1,"OS mouse event not queued"
    def send_key(self,key):
        self.focus();assert not self.u.GetAsyncKeyState(key)&0x8000
        # Physical keys are independently verified in both directions
        # on the actual runner before the OS event is sent.
        raw=self.u.MapVirtualKeyW(key,4)
        expected={0x1b:0x01,0x20:0x39,0x0d:0x1c,0x31:0x02,0x32:0x03}[key]
        reverse=self.u.MapVirtualKeyW(expected,3)
        assert raw==expected and reverse==key,("native physical key roundtrip refused",key,hex(raw),hex(reverse),hex(expected))
        scan=expected;ext=0;flags=0x8
        v=self.I();v.kind=1;v.data.ki=self.KI(0,scan,flags,0,0)
        assert self.u.SendInput(1,C.byref(v),C.sizeof(v))==1
        time.sleep(.20)
        try:assert self.u.GetAsyncKeyState(key)&0x8000,"OS key down absent"
        finally:
            v.data.ki.flags=flags|2;assert self.u.SendInput(1,C.byref(v),C.sizeof(v))==1
        time.sleep(.45);assert not self.u.GetAsyncKeyState(key)&0x8000
        print(f'MGE_OS_PHYSICAL_KEY_OK vk={key} native_forward={raw:04x} native_reverse={reverse:02x} actual_scan={scan:02x} extended={ext} wVk=0 flags={flags} foreground=1 queued_down_up=2',flush=True)
    def click(self,x,y,right=False):
        if os.name=="nt":
            self.focus();W=self.W;u=self.u
            rect=W.RECT();assert u.GetClientRect(self.h,C.byref(rect))
            assert rect.left<=int(x)<rect.right and rect.top<=int(y)<rect.bottom,(x,y,rect.right,rect.bottom)
            p=W.POINT(int(x),int(y));assert u.ClientToScreen(self.h,C.byref(p))
            assert self.bounds[0]<=p.x<self.bounds[2] and self.bounds[1]<=p.y<self.bounds[3],("actual click outside virtual bounds",p.x,p.y,self.bounds)
            assert u.SetCursorPos(p.x,p.y);time.sleep(.35)
            actual=W.POINT();assert u.GetCursorPos(C.byref(actual))
            assert (actual.x,actual.y)==(p.x,p.y),("OS cursor clipped/mismatch",(p.x,p.y),(actual.x,actual.y),self.bounds)
            target=u.WindowFromPoint(actual);assert target and u.GetAncestor(target,2)==self.h,"OS cursor target not MGE window"
            self.focus();down,up,vk=(8,16,2) if right else (2,4,1)
            assert not u.GetAsyncKeyState(vk)&0x8000
            self.send_mouse(down);time.sleep(.20)
            try:assert u.GetAsyncKeyState(vk)&0x8000,"OS mouse down absent"
            finally:self.send_mouse(up)
            time.sleep(.45);assert not u.GetAsyncKeyState(vk)&0x8000
            print(f'MGE_OS_MOUSE_OK client={int(x)},{int(y)} screen={p.x},{p.y} right={int(right)} foreground=1 target=1 queued_down_up=2',flush=True)
        else:self.x("mousemove","--window",self.h,x,y,"sleep",".15","click",3 if right else 1)
        time.sleep(.25)
    def key(self,name):
        if os.name=="nt":self.send_key({"Escape":0x1b,"space":0x20,"Return":0x0d,"1":0x31,"2":0x32}[name])
        else:self.x("key",name)
    def close(self):
        if os.name=="nt":self.focus();assert self.u.PostMessageW(self.h,0x10,0,0)
        else:
            # Actual WM_DELETE_WINDOW client message (Xvfb has no window manager).
            lib=C.CDLL("libX11.so.6");lib.XOpenDisplay.restype=C.c_void_p
            d=lib.XOpenDisplay(None);assert d
            lib.XInternAtom.argtypes=[C.c_void_p,C.c_char_p,C.c_int];lib.XInternAtom.restype=C.c_ulong
            class Data(C.Union):_fields_=[("b",C.c_char*20),("s",C.c_short*10),("l",C.c_long*5)]
            class Msg(C.Structure):_fields_=[("type",C.c_int),("serial",C.c_ulong),("send_event",C.c_int),("display",C.c_void_p),("window",C.c_ulong),("message_type",C.c_ulong),("format",C.c_int),("data",Data)]
            class Event(C.Union):_fields_=[("client",Msg),("pad",C.c_long*24)]
            e=Event();e.client.type=33;e.client.display=d;e.client.window=int(self.h)
            e.client.message_type=lib.XInternAtom(d,b"WM_PROTOCOLS",0);e.client.format=32;e.client.data.l[0]=lib.XInternAtom(d,b"WM_DELETE_WINDOW",0)
            lib.XSendEvent.argtypes=[C.c_void_p,C.c_ulong,C.c_int,C.c_long,C.POINTER(Event)]
            lib.XFlush.argtypes=[C.c_void_p];lib.XCloseDisplay.argtypes=[C.c_void_p]
            assert lib.XSendEvent(d,int(self.h),0,0,C.byref(e));lib.XFlush(d);lib.XCloseDisplay(d)


def run():
    normal,mg,mgr,mga,mgt,mgc,mge,outer,native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final,mgc_initial,mgc_crafted,mgc_final,published,source=sys.argv[1:]
    initial,native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final,mgc_initial,mgc_crafted,mgc_final=[pathlib.Path(x).read_bytes() for x in [outer,native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final,mgc_initial,mgc_crafted,mgc_final]]
    initial_sha=sha(initial);assert initial.startswith(b"MCQ2") and native.startswith(b"DVXL") and stripped[:8]==b"DVXLMQO2"
    with tempfile.TemporaryDirectory(prefix="tc-mge-") as d:
        tmp=pathlib.Path(d).resolve();name="TechCraft.exe" if os.name=="nt" else "TechCraft"
        dirs=[tmp/x for x in ["ordinary","mg","mgr","mga","mgt","mgc","mge"]];bins=[]
        for path,exe in zip(dirs,[normal,mg,mgr,mga,mgt,mgc,mge]):
            path.mkdir();dest=path/name;shutil.copy2(exe,dest);(path/"atualizador.txt").write_bytes(b"off\n");bins.append(dest)
        ordinary,mgexe,mgrexe,mgaexe,mgtexe,mgcexe,exe=bins;p=dirs[-1]
        root=p/"qa-map-app-exploration";room=root/"mundos"/"qa-map-app-exploration";room.mkdir(parents=True)
        save=room/"mundo.dvxl";save.write_bytes(initial);temp=room/"mundo.mge-tmp"
        roommark=room/"qa-map-app-exploration-room.txt";rbytes=b"TECHCRAFT MAP APP EXPLORATION ROOM 1\nseed=815429\nscoped resident raster\n";roommark.write_bytes(rbytes)
        rmark=root/"qa-map-app-exploration-root.txt";manifest=p/"map-app-exploration-manifest.txt";esha=sha(exe.read_bytes())
        def bind(hash=esha,init=initial_sha):
            manifest.write_bytes(f"TECHCRAFT MAP APP EXPLORATION MANIFEST 1\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815429\nupdater=off\n".encode())
            rmark.write_bytes(f"TECHCRAFT MAP APP EXPLORATION ROOT 1\nmode=MGE\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815429\nrelative=qa-map-app-exploration\n".encode())
        bind()
        base={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update({"TECHCRAFT_UPDATE_URL":"off","TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off","SONS_MINECRAFT":"off","JOGO_SEM_PAUSA":"1","MINECRAFT_HOME":str(tmp/"missing-java")})
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MGE",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_MAP_APP_EXPLORATION="1")
        arg="--techcraft-map-app-exploration";rejected=0
        def refused(bin,args,e,cwd):
            nonlocal rejected
            before=files(tmp);r=subprocess.run([str(bin),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
            assert r.returncode!=0 and b"MGE_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(tmp)==before,"refusal wrote files";rejected+=1
        refused(exe,[],base,p);refused(exe,[arg],base,p)
        for old in [ordinary,mgexe,mgrexe,mgaexe,mgtexe,mgcexe]:refused(old,[arg],env,root)
        for a in ["--techcraft-map-runtime","--techcraft-map-app-readonly","--techcraft-map-graphics","--techcraft-map-app-transaction","--techcraft-map-app-craft"]:refused(exe,[a],env,root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_MODE="MGC"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_RUNTIME="1"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_APP_EXPLORATION="0"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT="qa-map-app-exploration"),root)
        refused(exe,[arg],env,p);refused(exe,[arg],dict(env,TEXTURAS_MINECRAFT="on"),root)
        bind("0"*64);refused(exe,[arg],env,root);bind()
        for foreign in [native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final,mgc_initial,mgc_crafted,mgc_final,initial[:-1]+bytes([initial[-1]^1])]:
            save.write_bytes(foreign);refused(exe,[arg],env,root)
        save.write_bytes(initial);bind(esha,"0"*64);refused(exe,[arg],env,root);bind()
        roommark.write_bytes(b"wrong");refused(exe,[arg],env,root);roommark.write_bytes(rbytes)
        oldroot=p/"qa-map-app-craft";oldroot.mkdir();refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT=str(oldroot)),oldroot);oldroot.rmdir()
        temp.write_bytes(b"do not delete");refused(exe,[arg],env,root);assert temp.read_bytes()==b"do not delete";temp.unlink()
        before=files(p);assert rejected>=30
        seq=0
        def session(fn):
            nonlocal seq
            seq+=1;out=tmp/f"mge-{seq}.txt"
            with out.open("wb") as f:
                proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
                def logs():return out.read_text(errors="replace").splitlines()
                def frame(step=None,selected=None,done=None):
                    def pred():
                        lines=[l for l in logs() if l.startswith("MGE_FRAME_OK ")]
                        if not lines:return None
                        kv=dict(x.split("=",1) for x in lines[-1].split()[1:])
                        if step is not None and kv["step"]!=str(step):return None
                        if selected is not None and kv["selected"]!=str(selected):return None
                        if done is not None and kv["done"]!=str(done):return None
                        assert kv["actual_surface_copy"]=="1" and kv["pixels"]=="98304" and kv["resident"]=="4" and int(kv["drawn"])>0 and int(kv["quads"])>0 and kv["workers"]=="0" and kv["maps"]=="1" and kv["map_id"]=="0"
                        print(lines[-1],flush=True);return kv
                    return wait(proc,pred)
                try:
                    first=frame();ui=OSInput(proc.pid);fn(proc,ui,frame,logs,first)
                except Exception:
                    print(out.read_text(errors="replace")[-30000:],flush=True);raise
                finally:stop(proc)
        def expected(stagebytes):
            return dict(before,**{str(save.relative_to(p)):sha(stagebytes)})
        def exact(stagebytes):
            assert save.read_bytes()==stagebytes and files(p)==expected(stagebytes) and not temp.exists()
        def check_initial(k):
            assert k["done"]=="0" and k["step"]=="0" and k["nonzero"]=="0" and k["native_store_sha"]==k["store_sha"] and k["save_sha"]==initial_sha and k["tracker_live"]=="1"
            exact(initial)
            return k["native_store_sha"]
        def steps(ui,frame,k,n):
            native_store=k["native_store_sha"]
            start=int(k["step"])
            for i in range(start+1,n+1):
                ui.key("space");k=frame(i,0,0)
                assert k["save_sha"]==initial_sha and k["native_store_sha"]==native_store and k["input_writes"]=="0" and k["tracker_live"]=="1"
                exact(initial)
            return k
        def negative(proc,ui,frame,logs,k):
            check_initial(k);ui.key("Return");wait(proc,lambda:any("reason=incomplete_or_inactive" in x for x in logs()));exact(initial)
            ui.key("2");k=frame(0,1,0);assert k["active"]=="0"
            ui.key("space");wait(proc,lambda:any("MGE_INACTIVE_STEP_OK selected=1 step=0 bytes_exact=1" in x for x in logs()));exact(initial)
            ui.key("Return");wait(proc,lambda:sum("reason=incomplete_or_inactive" in x for x in logs())==2);exact(initial)
            ui.key("1");k=frame(0,0,0);assert k["active"]=="1"
            k=steps(ui,frame,k,3);assert int(k["nonzero"])>0
            ui.key("Escape");k=frame(0,0,0);assert k["nonzero"]=="0";exact(initial)
            k=steps(ui,frame,k,2);ui.close();assert proc.wait(20)==0
            assert sum("MGE_CANCEL_OK" in x for x in logs())==2;exact(initial)
        session(negative)
        def corrupt(kind):
            def f(proc,ui,frame,logs,k):
                check_initial(k);k=steps(ui,frame,k,16);assert k["nonzero"]=="992";exact(initial)
                if kind=="temp":temp.write_bytes(b"foreign temp")
                else:save.write_bytes(old_outer)
                assert proc.wait(30)!=0
                reason="Tree" if kind=="temp" else "Marker"
                assert any("MGE_REFUSED MGE_STALE_OR_NATIVE_STATE "+reason in x for x in logs()),logs()[-12:]
                assert not any("MGE_COMMIT_OK" in x for x in logs())
                if kind=="temp":
                    assert save.read_bytes()==initial and temp.read_bytes()==b"foreign temp" and files(p)==dict(expected(initial),**{str(temp.relative_to(p)):sha(b"foreign temp")})
                    temp.unlink()
                else:
                    assert save.read_bytes()==old_outer and not temp.exists() and files(p)==expected(old_outer);save.write_bytes(initial)
                exact(initial);print(f"MGE_NEGATIVE_PROCESS_OK reason={reason} bytes_exact=1 no_input_retry=1",flush=True)
            return f
        session(corrupt("temp"));session(corrupt("stale"))
        final=None;final_frame=None
        def explore(proc,ui,frame,logs,k):
            nonlocal final,final_frame
            check_initial(k);k=steps(ui,frame,k,16)
            assert k["nonzero"]=="992" and k["store_sha"]!=k["native_store_sha"] and k["save_sha"]==initial_sha
            actual_steps=[x for x in logs() if x.startswith("MGE_STEP_OK ")]
            assert len(actual_steps)==16 and "step=16" in actual_steps[-1] and "total_changed=992" in actual_steps[-1]
            assert any("unknown_columns=" in x and int(x.split("unknown_columns=")[1].split()[0])>0 for x in actual_steps)
            assert any("unloaded=" in x and int(x.split("unloaded=")[1].split()[0])>0 for x in actual_steps)
            ui.key("space");wait(proc,lambda:any("reason=sixteen_steps_complete" in x for x in logs()));exact(initial)
            ui.key("Return");k=frame(16,0,1);final=save.read_bytes();final_frame=k
            assert final!=initial and k["nonzero"]=="992" and k["store_sha"]==k["native_store_sha"] and k["save_sha"]==sha(final) and k["input_writes"]=="1" and k["tracker_live"]=="0"
            assert sum("MGE_COMMIT_OK" in x for x in logs())==1;exact(final)
            ui.key("space");wait(proc,lambda:any("reason=already_saved" in x for x in logs()));exact(final)
            ui.close();assert proc.wait(20)==0;exact(final)
        session(explore)
        def cold(proc,ui,frame,logs,k):
            assert k["done"]=="1" and k["step"]=="16" and k["tracker_live"]=="0" and k["nonzero"]=="992" and k["input_writes"]=="0" and k["map_id"]=="0"
            assert all(k[n]==final_frame[n] for n in ["raw_sha","store_sha","native_store_sha","save_sha","surface_sha"])
            exact(final);ui.close();assert proc.wait(20)==0;exact(final)
        session(cold);session(cold)
        legacy=0
        for mode,leaf,binary,package in [("MG","qa-map-graphics",mgexe,dirs[1]),("MGR","qa-map-runtime",mgrexe,dirs[2]),("MGA","qa-map-app-readonly",mgaexe,dirs[3]),("MGT","qa-map-app-transaction",mgtexe,dirs[4]),("MGC","qa-map-app-craft",mgcexe,dirs[5])]:
            r=package/leaf;rr=r/"mundos"/leaf;rr.mkdir(parents=True);sv=rr/"mundo.dvxl";es=sha(binary.read_bytes())
            for foreign in [initial,final]:
                sv.write_bytes(foreign)
                if mode=="MG":
                    sh=sha(foreign);(rr/(leaf+"-room.txt")).write_bytes(b"TECHCRAFT MAP GRAPHICS PREFLIGHT ROOM 1\nseed=815425\nno map runtime\n")
                    (package/"map-graphics-manifest.txt").write_bytes(f"TECHCRAFT MAP GRAPHICS MANIFEST 1\nsource={source}\nexe_sha256={es}\nnative_sha256={sh}\nseed=815425\nupdater=off\n".encode())
                    (r/(leaf+"-root.txt")).write_bytes(f"TECHCRAFT MAP GRAPHICS ROOT 1\nmode=MG\nsource={source}\nexe_sha256={es}\nnative_sha256={sh}\nrelative={leaf}\n".encode())
                    flag="TECHCRAFT_QA_MAP_GRAPHICS";arg0="--techcraft-map-graphics";refusal=b"MAP_GRAPHICS_REFUSED"
                elif mode=="MGR":
                    (rr/(leaf+"-room.txt")).write_bytes(b"TECHCRAFT MAP RUNTIME ROOM 1\nseed=815426\nread-only native map carrier\n")
                    (package/"map-runtime-manifest.txt").write_bytes(f"TECHCRAFT MAP RUNTIME MANIFEST 1\nsource={source}\nexe_sha256={es}\nseed=815426\nupdater=off\n".encode())
                    (r/(leaf+"-root.txt")).write_bytes(f"TECHCRAFT MAP RUNTIME ROOT 1\nmode=MGR\nsource={source}\nexe_sha256={es}\nseed=815426\nrelative={leaf}\n".encode())
                    flag="TECHCRAFT_QA_MAP_RUNTIME";arg0="--techcraft-map-runtime";refusal=b"MGR_REFUSED"
                elif mode=="MGA":
                    sh=sha(mgr_outer);(rr/(leaf+"-room.txt")).write_bytes(b"TECHCRAFT MAP APP READONLY ROOM 1\nseed=815426\nexact MGR import\n")
                    (package/"map-app-readonly-manifest.txt").write_bytes(f"TECHCRAFT MAP APP READONLY MANIFEST 1\nsource={source}\nexe_sha256={es}\nimport_sha256={sh}\nseed=815426\nupdater=off\n".encode())
                    (r/(leaf+"-root.txt")).write_bytes(f"TECHCRAFT MAP APP READONLY ROOT 1\nmode=MGA\nsource={source}\nexe_sha256={es}\nimport_sha256={sh}\nseed=815426\nrelative={leaf}\n".encode())
                    flag="TECHCRAFT_QA_MAP_APP_READONLY";arg0="--techcraft-map-app-readonly";refusal=b"MGA_REFUSED"
                elif mode=="MGT":
                    sh=sha(mgt_initial);(rr/(leaf+"-room.txt")).write_bytes(b"TECHCRAFT MAP APP TRANSACTION ROOM 1\nseed=815427\nsingle scoped zoom\n")
                    (package/"map-app-transaction-manifest.txt").write_bytes(f"TECHCRAFT MAP APP TRANSACTION MANIFEST 1\nsource={source}\nexe_sha256={es}\ninitial_sha256={sh}\nseed=815427\nupdater=off\n".encode())
                    (r/(leaf+"-root.txt")).write_bytes(f"TECHCRAFT MAP APP TRANSACTION ROOT 1\nmode=MGT\nsource={source}\nexe_sha256={es}\ninitial_sha256={sh}\nseed=815427\nrelative={leaf}\n".encode())
                    flag="TECHCRAFT_QA_MAP_APP_TRANSACTION";arg0="--techcraft-map-app-transaction";refusal=b"MGT_REFUSED"
                else:
                    sh=sha(mgc_initial);(rr/(leaf+"-room.txt")).write_bytes(b"TECHCRAFT MAP APP CRAFT ROOM 1\nseed=815428\nscoped craft and activate\n")
                    (package/"map-app-craft-manifest.txt").write_bytes(f"TECHCRAFT MAP APP CRAFT MANIFEST 1\nsource={source}\nexe_sha256={es}\ninitial_sha256={sh}\nseed=815428\nupdater=off\n".encode())
                    (r/(leaf+"-root.txt")).write_bytes(f"TECHCRAFT MAP APP CRAFT ROOT 1\nmode=MGC\nsource={source}\nexe_sha256={es}\ninitial_sha256={sh}\nseed=815428\nrelative={leaf}\n".encode())
                    flag="TECHCRAFT_QA_MAP_APP_CRAFT";arg0="--techcraft-map-app-craft";refusal=b"MGC_REFUSED"
                er=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE=mode,TECHCRAFT_GERAL_LAUNCH_ROOT=str(r));er[flag]="1"
                b=files(tmp);r0=subprocess.run([str(binary),arg0],cwd=r,env=er,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
                assert r0.returncode!=0 and refusal in r0.stdout,(mode,r0.returncode,r0.stdout[-2000:])
                assert files(tmp)==b;legacy+=1
        assert legacy==10
        def unseal(envelope):
            n=struct.unpack_from("<I",envelope,4)[0];stripped=envelope[288:288+n];assert stripped[:8]==b"DVXLMQO2"
            native=bytearray(stripped);native[4:8]=envelope[28:32];native[-4:]=struct.pack("<I",zlib.crc32(native[:-4]))
            return bytes(native),stripped
        assert unseal(initial)==(native,stripped) and unseal(final)[0]==native
        dest=pathlib.Path(published);dest.mkdir(parents=True,exist_ok=True)
        nat,strip=unseal(final);(dest/"outer.mcq2").write_bytes(final);(dest/"positive-native.dvxl").write_bytes(nat);(dest/"stripped.dvxl").write_bytes(strip)
        print(f"MGE_PROCESS_OK rejected={rejected} actual_os_keys=1 logical_steps=16 independent_pixels=16384 changed=992 raw_surface_exact=1 held_map_id=0 inactive=1 cancel_esc_close=2 stale_temp=2 atomic_replace=1 cold_final=2 legacy_scope_refused=10 no_generation=1 no_workers=1 no_ordinary_handlers=1 tracker_persisted=0 final_sha={sha(final)} full_game=0")
def windows_ci_display_run():
    # Never touch an owner's desktop. Only this explicit disposable Actions
    # proof may request a supported temporary native display mode. No
    # CDS_UPDATEREGISTRY, no persistent settings, no fabricated dimensions.
    assert os.name=="nt" and os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("RUNNER_OS")=="Windows" and os.environ.get("TECHCRAFT_QA_MGE_CI_DISPLAY")=="1","MGE mode setup only on disposable CI"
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
    print(f"MGE_CI_DISPLAY_BEFORE mode={original_mode} virtual={original_virtual}",flush=True)
    if original_virtual[2]>=1280 and original_virtual[3]>=720:
        print("MGE_CI_DISPLAY_KEEP supported_actual_bounds=1",flush=True);run();return
    modes=[];i=0
    while True:
        assert i<4096,"too many native modes; stop bounded enumeration"
        d=enum(i)
        if d is None:break
        modes.append(d);i+=1
    unique=sorted(set(physical(d) for d in modes))
    print(f"MGE_CI_DISPLAY_SUPPORTED modes={unique}",flush=True)
    def preference(d):
        wh=(int(d.dmPelsWidth),int(d.dmPelsHeight))
        rank=0 if wh==(1600,900) else 1 if wh==(1920,1080) else 2 if wh[0]>1280 and wh[1]>720 else 3
        return (rank,wh[0]*wh[1],d.dmBitsPerPel!=original.dmBitsPerPel,d.dmDisplayFrequency!=original.dmDisplayFrequency)
    candidates=sorted([d for d in modes if d.dmDriverExtra==0 and d.dmPelsWidth>=1280 and d.dmPelsHeight>=720 and d.dmBitsPerPel>=24 and d.u1.display.dmDisplayOrientation==original.u1.display.dmDisplayOrientation],key=preference)
    chosen=None
    for d in candidates:
        # CDS_TEST only queries driver acceptance, does not change display.
        code=u.ChangeDisplaySettingsW(C.byref(d),0x2)
        print(f"MGE_CI_DISPLAY_TEST mode={physical(d)} status={code}",flush=True)
        if code==0:chosen=d;break
    assert chosen is not None,"no supported native CI display mode fits original 1280x720 client"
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
            if current is not None and physical(current)==physical(chosen) and v[2]>=1280 and v[3]>=720:break
            time.sleep(.2)
        current=enum(0xffffffff);v=virtual()
        assert current is not None and physical(current)==physical(chosen) and v[2]>=1280 and v[3]>=720,("applied real mode/virtual bounds mismatch",physical(chosen),physical(current) if current else None,v)
        print(f"MGE_CI_DISPLAY_ACTIVE mode={physical(current)} virtual={v} temporary=1",flush=True)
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
            print(f"MGE_CI_DISPLAY_RESTORED mode={physical(current)} virtual={virtual()} verified=1",flush=True)
if __name__=="__main__":
    if os.name=="nt" and os.environ.get("TECHCRAFT_QA_MGE_CI_DISPLAY")=="1":windows_ci_display_run()
    else:run()
