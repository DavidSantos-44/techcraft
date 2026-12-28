#!/usr/bin/env python3
"""Actual MGC App/Gfx OS input and three-state MCQ2 replacement. Disposable QA."""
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
TITLE="TechCraft MGC QA - craft"
class OSInput:
    def __init__(self):
        if os.name=="nt":
            from ctypes import wintypes as W
            self.u=C.windll.user32;self.u.SetProcessDPIAware()
            self.u.FindWindowW.restype=W.HWND;self.u.FindWindowW.argtypes=[W.LPCWSTR,W.LPCWSTR]
            self.h=self.u.FindWindowW(None,TITLE);assert self.h
            self.u.SetForegroundWindow(self.h)
        else:
            self.h=subprocess.check_output(["xdotool","search","--name","^"+TITLE+"$"],text=True).splitlines()[-1]
            self.x("windowfocus","--sync",self.h)
    def x(self,*args):subprocess.run(["xdotool",*map(str,args)],check=True,timeout=20)
    def click(self,x,y,right=False):
        if os.name=="nt":
            from ctypes import wintypes as W
            p=W.POINT(int(x),int(y));assert self.u.ClientToScreen(self.h,C.byref(p))
            assert self.u.SetCursorPos(p.x,p.y);time.sleep(.15)
            down,up=(8,16) if right else (2,4)
            self.u.mouse_event(down,0,0,0,0);time.sleep(.12);self.u.mouse_event(up,0,0,0,0)
        else:self.x("mousemove","--window",self.h,x,y,"sleep",".15","click",3 if right else 1)
        time.sleep(.25)
    def esc(self):
        if os.name=="nt":self.u.keybd_event(0x1b,0,0,0);time.sleep(.12);self.u.keybd_event(0x1b,0,2,0)
        else:self.x("key","Escape")
    def right_arrow(self):
        if os.name=="nt":self.u.keybd_event(0x27,0,0,0);time.sleep(.12);self.u.keybd_event(0x27,0,2,0)
        else:self.x("key","Right")
    def close(self):
        if os.name=="nt":assert self.u.PostMessageW(self.h,0x10,0,0)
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
    normal,mg,mgr,mga,mgt,mgc,outer,native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final,published,source=sys.argv[1:]
    initial,native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final=[pathlib.Path(x).read_bytes() for x in [outer,native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final]]
    initial_sha=sha(initial);assert initial.startswith(b"MCQ2") and native.startswith(b"DVXL") and stripped[:8]==b"DVXLMQO2"
    with tempfile.TemporaryDirectory(prefix="tc-mgc-") as d:
        tmp=pathlib.Path(d).resolve();name="TechCraft.exe" if os.name=="nt" else "TechCraft"
        dirs=[tmp/x for x in ["ordinary","mg","mgr","mga","mgt","mgc"]];bins=[]
        for path,exe in zip(dirs,[normal,mg,mgr,mga,mgt,mgc]):
            path.mkdir();dest=path/name;shutil.copy2(exe,dest);(path/"atualizador.txt").write_bytes(b"off\n");bins.append(dest)
        ordinary,mgexe,mgrexe,mgaexe,mgtexe,exe=bins;p=dirs[-1]
        root=p/"qa-map-app-craft";room=root/"mundos"/"qa-map-app-craft";room.mkdir(parents=True)
        save=room/"mundo.dvxl";save.write_bytes(initial);temp=room/"mundo.mgc-tmp"
        roommark=room/"qa-map-app-craft-room.txt";rbytes=b"TECHCRAFT MAP APP CRAFT ROOM 1\nseed=815428\nscoped craft and activate\n";roommark.write_bytes(rbytes)
        rmark=root/"qa-map-app-craft-root.txt";manifest=p/"map-app-craft-manifest.txt";esha=sha(exe.read_bytes())
        def bind(hash=esha,init=initial_sha):
            manifest.write_bytes(f"TECHCRAFT MAP APP CRAFT MANIFEST 1\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815428\nupdater=off\n".encode())
            rmark.write_bytes(f"TECHCRAFT MAP APP CRAFT ROOT 1\nmode=MGC\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815428\nrelative=qa-map-app-craft\n".encode())
        bind()
        base={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update({"TECHCRAFT_UPDATE_URL":"off","TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off","SONS_MINECRAFT":"off","JOGO_SEM_PAUSA":"1","MINECRAFT_HOME":str(tmp/"missing-java")})
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MGC",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_MAP_APP_CRAFT="1")
        arg="--techcraft-map-app-craft";rejected=0
        def refused(bin,args,e,cwd):
            nonlocal rejected
            before=files(tmp);r=subprocess.run([str(bin),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
            assert r.returncode!=0 and b"MGC_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(tmp)==before,"refusal wrote files";rejected+=1
        refused(exe,[],base,p);refused(exe,[arg],base,p)
        for old in [ordinary,mgexe,mgrexe,mgaexe,mgtexe]:refused(old,[arg],env,root)
        for a in ["--techcraft-map-runtime","--techcraft-map-app-readonly","--techcraft-map-graphics","--techcraft-map-app-transaction"]:refused(exe,[a],env,root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_MODE="MGT"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_RUNTIME="1"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_APP_CRAFT="0"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT="qa-map-app-craft"),root)
        refused(exe,[arg],env,p);refused(exe,[arg],dict(env,TEXTURAS_MINECRAFT="on"),root)
        bind("0"*64);refused(exe,[arg],env,root);bind()
        for foreign in [native,stripped,mgr_outer,old_outer,mgt_initial,mgt_final,initial[:-1]+bytes([initial[-1]^1])]:
            save.write_bytes(foreign);refused(exe,[arg],env,root)
        save.write_bytes(initial);bind(esha,"0"*64);refused(exe,[arg],env,root);bind()
        roommark.write_bytes(b"wrong");refused(exe,[arg],env,root);roommark.write_bytes(rbytes)
        oldroot=p/"qa-map-app-transaction";oldroot.mkdir();refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT=str(oldroot)),oldroot);oldroot.rmdir()
        temp.write_bytes(b"do not delete");refused(exe,[arg],env,root);assert temp.read_bytes()==b"do not delete";temp.unlink()
        before=files(p);assert rejected>=25
        seq=0
        def session(fn):
            nonlocal seq
            seq+=1;out=tmp/f"mgc-{seq}.txt"
            with out.open("wb") as f:
                proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
                def logs():return out.read_text(errors="replace").splitlines()
                def frame(pattern=None,opened=None,stage=None,view=None):
                    def pred():
                        lines=[l for l in logs() if l.startswith("MGC_FRAME_OK ")]
                        if not lines:return None
                        kv=dict(x.split("=",1) for x in lines[-1].split()[1:])
                        if pattern is not None and kv["slots"]!=pattern:return None
                        if opened is not None and kv["open"]!=str(opened):return None
                        if stage is not None and kv["stage"]!=str(stage):return None
                        if view is not None and kv["view"]!=view:return None
                        assert kv["actual_surface_copy"]=="1" and kv["pixels"]=="229376" and kv["chunks"]=="1" and int(kv["quads"])>0 and kv["workers"]=="0"
                        print(lines[-1],flush=True);return kv
                    return wait(proc,pred)
                try:
                    first=frame();ui=OSInput();fn(proc,ui,frame,logs,first)
                except Exception:
                    print(out.read_text(errors="replace")[-30000:],flush=True);raise
                finally:stop(proc)
        def hit(ui,k,idx,right=False):
            x,y=map(int,k["coords"].split(";")[idx].split(","));ui.click(x,y,right)
        def center(ui,k):
            w,h=map(int,k["size"].split("x"));ui.click(w//2,h//2,True)
        def slots(inv,grid=None,out="E",cursor="E"):return ",".join(inv+(grid or ["E"]*9)+[out,cursor])
        A=slots(["P8","C1","S64"]);B=slots(["B1","E","S64"]);F=slots(["M0x1","E","S64"])
        staged_grid=["P1"]*9;staged_grid[4]="C1"
        def expected(stagebytes):
            return dict(before,**{str(save.relative_to(p)):sha(stagebytes)})
        def exact(stagebytes):
            assert save.read_bytes()==stagebytes and files(p)==expected(stagebytes) and not temp.exists()
        def open_bench(ui,frame,k):
            center(ui,k);return frame(A,1,0,"table")
        def fill(ui,frame,k):
            k=open_bench(ui,frame,k)
            grid=["E"]*9;inv=["E","C1","S64"]
            hit(ui,k,0);k=frame(slots(inv,grid,cursor="P8"),1,0)
            remaining=8
            for i in range(9):
                if i==4:continue
                hit(ui,k,3+i,True);grid[i]="P1";remaining-=1
                k=frame(slots(inv,grid,cursor=f"P{remaining}" if remaining else "E"),1,0)
            hit(ui,k,1);inv[1]="E";k=frame(slots(inv,grid,cursor="C1"),1,0)
            hit(ui,k,7);grid[4]="C1"
            return frame(slots(inv,grid,out="B?"),1,0)
        def craft_cursor(ui,frame,k):
            hit(ui,k,12);return frame(slots(["E","E","S64"],cursor="B1"),1,0)
        def negative_a(proc,ui,frame,logs,k):
            assert k["slots"]==A and k["maps"]=="0";k=open_bench(ui,frame,k)
            hit(ui,k,12);wait(proc,lambda:any("reason=wrong_or_stale_recipe" in l for l in logs()));exact(initial)
            # wrong native pattern, then Esc returns all.
            hit(ui,k,1);k=frame(slots(["P8","E","S64"],cursor="C1"),1,0)
            hit(ui,k,3);wrong=["C1"]+["E"]*8;k=frame(slots(["P8","E","S64"],wrong),1,0)
            hit(ui,k,12);exact(initial);ui.esc();k=frame(A,0,0);exact(initial)
            k=fill(ui,frame,k)
            hit(ui,k,2);k=frame(slots(["E","E","E"],staged_grid,out="B?",cursor="S64"),1,0)
            hit(ui,k,12);wait(proc,lambda:any("reason=occupied_cursor" in l for l in logs()));exact(initial)
            hit(ui,k,0);k=frame(slots(["S64","E","E"],staged_grid,out="B?"),1,0)
            hit(ui,k,12);wait(proc,lambda:any("reason=occupied_destination" in l for l in logs()));exact(initial)
            hit(ui,k,0);k=frame(slots(["E","E","E"],staged_grid,out="B?",cursor="S64"),1,0)
            hit(ui,k,2);k=frame(slots(["E","E","S64"],staged_grid,out="B?"),1,0)
            k=craft_cursor(ui,frame,k);exact(initial)
            hit(ui,k,1);wait(proc,lambda:any("reason=staged_blank_only_slot0" in l for l in logs()));exact(initial)
            ui.esc();frame(A,0,0);exact(initial)
            ui.close();assert proc.wait(20)==0;exact(initial)
        session(negative_a)
        def close_a(proc,ui,frame,logs,k):
            k=craft_cursor(ui,frame,fill(ui,frame,k));exact(initial)
            ui.close();assert proc.wait(20)==0;assert any("MGC_CANCEL_OK" in x for x in logs());exact(initial)
        session(close_a)
        def corrupt_test(stagebytes,stage,kind):
            def f(proc,ui,frame,logs,k):
                if stage==0:k=craft_cursor(ui,frame,fill(ui,frame,k))
                else:
                    ui.right_arrow();k=frame(B,0,1,"air")
                exact(stagebytes)
                if kind=="temp":temp.write_bytes(b"foreign temp")
                else:save.write_bytes(old_outer)
                try:
                    if stage==0:hit(ui,k,0)
                    else:center(ui,k)
                except Exception:
                    if proc.poll() is None:raise
                assert proc.wait(30)!=0 and not any("MGC_CRAFT_COMMIT_OK" in x or "MGC_ACTIVATE_COMMIT_OK" in x for x in logs())
                if kind=="temp":
                    assert save.read_bytes()==stagebytes and temp.read_bytes()==b"foreign temp";temp.unlink()
                else:
                    assert save.read_bytes()==old_outer and not temp.exists();save.write_bytes(stagebytes)
                exact(stagebytes)
            return f
        session(corrupt_test(initial,0,"temp"));session(corrupt_test(initial,0,"stale"))
        crafted=None
        def craft_test(proc,ui,frame,logs,k):
            nonlocal crafted
            k=craft_cursor(ui,frame,fill(ui,frame,k));exact(initial)
            assert k["maps"]=="0" and k["input_writes"]=="0" and k["save_sha"]==initial_sha
            hit(ui,k,0);k=frame(B,0,1,"table")
            crafted=save.read_bytes();assert crafted!=initial and crafted.startswith(b"MCQ2")
            assert k["maps"]=="0" and k["input_writes"]=="1" and k["save_sha"]==sha(crafted)
            assert sum("MGC_CRAFT_COMMIT_OK " in x for x in logs())==1
            exact(crafted);ui.close();assert proc.wait(20)==0;exact(crafted)
        session(craft_test)
        def cold_b(proc,ui,frame,logs,k):
            assert k["slots"]==B and k["stage"]=="1" and k["maps"]=="0" and k["input_writes"]=="0";exact(crafted)
            center(ui,k);wait(proc,lambda:any("reason=actual_air_view_required" in l for l in logs()));exact(crafted)
            ui.right_arrow();frame(B,0,1,"air");exact(crafted);ui.esc();frame(B,0,1,"table");exact(crafted)
            ui.close();assert proc.wait(20)==0;exact(crafted)
        session(cold_b);session(cold_b)
        session(corrupt_test(crafted,1,"temp"));session(corrupt_test(crafted,1,"stale"))
        final=None
        def activate(proc,ui,frame,logs,k):
            nonlocal final
            assert k["slots"]==B and k["maps"]=="0";ui.right_arrow();k=frame(B,0,1,"air");exact(crafted)
            center(ui,k);k=frame(F,0,2,"table");final=save.read_bytes()
            assert final!=crafted and k["maps"]=="1" and k["input_writes"]=="1" and k["save_sha"]==sha(final)
            assert sum("MGC_ACTIVATE_COMMIT_OK " in x for x in logs())==1
            exact(final);center(ui,k);wait(proc,lambda:any("reason=already_activated" in l for l in logs()));exact(final)
            ui.close();assert proc.wait(20)==0;exact(final)
        session(activate)
        def cold_c(proc,ui,frame,logs,k):
            assert k["slots"]==F and k["stage"]=="2" and k["maps"]=="1" and k["input_writes"]=="0";exact(final)
            ui.close();assert proc.wait(20)==0;exact(final)
        session(cold_c);session(cold_c)
        # Old own-mode roots receive each exact actual MGC state.
        legacy=0
        for mode,leaf,binary,package in [("MG","qa-map-graphics",mgexe,dirs[1]),("MGR","qa-map-runtime",mgrexe,dirs[2]),("MGA","qa-map-app-readonly",mgaexe,dirs[3]),("MGT","qa-map-app-transaction",mgtexe,dirs[4])]:
            r=package/leaf;rr=r/"mundos"/leaf;rr.mkdir(parents=True);sv=rr/"mundo.dvxl";es=sha(binary.read_bytes())
            for foreign in [initial,crafted,final]:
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
                else:
                    sh=sha(mgt_initial);(rr/(leaf+"-room.txt")).write_bytes(b"TECHCRAFT MAP APP TRANSACTION ROOM 1\nseed=815427\nsingle scoped zoom\n")
                    (package/"map-app-transaction-manifest.txt").write_bytes(f"TECHCRAFT MAP APP TRANSACTION MANIFEST 1\nsource={source}\nexe_sha256={es}\ninitial_sha256={sh}\nseed=815427\nupdater=off\n".encode())
                    (r/(leaf+"-root.txt")).write_bytes(f"TECHCRAFT MAP APP TRANSACTION ROOT 1\nmode=MGT\nsource={source}\nexe_sha256={es}\ninitial_sha256={sh}\nseed=815427\nrelative={leaf}\n".encode())
                    flag="TECHCRAFT_QA_MAP_APP_TRANSACTION";arg0="--techcraft-map-app-transaction";refusal=b"MGT_REFUSED"
                er=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE=mode,TECHCRAFT_GERAL_LAUNCH_ROOT=str(r));er[flag]="1"
                b=files(tmp);r0=subprocess.run([str(binary),arg0],cwd=r,env=er,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
                assert r0.returncode!=0 and refusal in r0.stdout,(mode,r0.returncode,r0.stdout[-2000:])
                assert files(tmp)==b;legacy+=1
        assert legacy==12
        def unseal(envelope):
            n=struct.unpack_from("<I",envelope,4)[0];stripped=envelope[288:288+n];assert stripped[:8]==b"DVXLMQO2"
            native=bytearray(stripped);native[4:8]=envelope[28:32];native[-4:]=struct.pack("<I",zlib.crc32(native[:-4]))
            return bytes(native),stripped
        assert unseal(initial)==(native,stripped)
        dest=pathlib.Path(published)
        for name,bs in [("crafted",crafted),("activated",final)]:
            p=dest/name;p.mkdir(parents=True,exist_ok=True);nat,strip=unseal(bs)
            (p/"outer.mcq2").write_bytes(bs);(p/"positive-native.dvxl").write_bytes(nat);(p/"stripped.dvxl").write_bytes(strip)
        assert unseal(crafted)[0]==unseal(final)[0] and unseal(crafted)[0]!=native
        print(f"MGC_PROCESS_OK rejected={rejected} actual_os_click=1 workbench_ray=1 exact_recipe=1 staged_cursor=1 full_refused=2 cancel_esc_close=3 stale_temp=4 craft_commit=1 use_commit=1 actual_air=1 cold_states=3 cold_b=2 cold_c=2 repeated_refused=1 legacy_scope_refused=12 atomic_replace=2 pre_rename_unchanged=1 no_workers=1 no_ordinary_handlers=1 crafted_sha={sha(crafted)} final_sha={sha(final)} full_game=0")
if __name__=="__main__":run()
