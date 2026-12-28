#!/usr/bin/env python3
"""Actual MGT App/Gfx OS input and two-state MCQ2 replacement. Disposable QA."""
import ctypes as C,hashlib,os,pathlib,shutil,struct,subprocess,sys,tempfile,time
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
TITLE="TechCraft MGT QA - zoom"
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
    normal,mg,mgr,mga,mgt,outer,native,stripped,mgr_outer,old_outer,published,source=sys.argv[1:]
    initial,native,stripped,mgr_outer,old_outer=[pathlib.Path(x).read_bytes() for x in [outer,native,stripped,mgr_outer,old_outer]]
    initial_sha=sha(initial);assert initial.startswith(b"MCQ2") and native.startswith(b"DVXL") and stripped.startswith(b"DVXL")
    with tempfile.TemporaryDirectory(prefix="tc-mgt-") as d:
        tmp=pathlib.Path(d).resolve();name="TechCraft.exe" if os.name=="nt" else "TechCraft"
        dirs=[tmp/x for x in ["ordinary","mg","mgr","mga","mgt"]];bins=[]
        for path,exe in zip(dirs,[normal,mg,mgr,mga,mgt]):
            path.mkdir();dest=path/name;shutil.copy2(exe,dest);(path/"atualizador.txt").write_bytes(b"off\n");bins.append(dest)
        ordinary,mgexe,mgrexe,mgaexe,exe=bins;p=dirs[-1]
        root=p/"qa-map-app-transaction";room=root/"mundos"/"qa-map-app-transaction";room.mkdir(parents=True)
        save=room/"mundo.dvxl";save.write_bytes(initial);temp=room/"mundo.mgt-tmp"
        roommark=room/"qa-map-app-transaction-room.txt";rbytes=b"TECHCRAFT MAP APP TRANSACTION ROOM 1\nseed=815427\nsingle scoped zoom\n";roommark.write_bytes(rbytes)
        rmark=root/"qa-map-app-transaction-root.txt";manifest=p/"map-app-transaction-manifest.txt";esha=sha(exe.read_bytes())
        def bind(hash=esha,init=initial_sha):
            manifest.write_bytes(f"TECHCRAFT MAP APP TRANSACTION MANIFEST 1\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815427\nupdater=off\n".encode())
            rmark.write_bytes(f"TECHCRAFT MAP APP TRANSACTION ROOT 1\nmode=MGT\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815427\nrelative=qa-map-app-transaction\n".encode())
        bind()
        base={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update({"TECHCRAFT_UPDATE_URL":"off","TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off","SONS_MINECRAFT":"off","JOGO_SEM_PAUSA":"1","MINECRAFT_HOME":str(tmp/"missing-java")})
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MGT",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_MAP_APP_TRANSACTION="1")
        arg="--techcraft-map-app-transaction";rejected=0
        def refused(bin,args,e,cwd):
            nonlocal rejected
            before=files(tmp);r=subprocess.run([str(bin),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
            assert r.returncode!=0 and b"MGT_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(tmp)==before,"refusal wrote files";rejected+=1
        refused(exe,[],base,p);refused(exe,[arg],base,p)
        for old in [ordinary,mgexe,mgrexe,mgaexe]:refused(old,[arg],env,root)
        for a in ["--techcraft-map-runtime","--techcraft-map-app-readonly","--techcraft-map-graphics"]:refused(exe,[a],env,root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_MODE="MGA"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_RUNTIME="1"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_APP_TRANSACTION="0"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT="qa-map-app-transaction"),root)
        refused(exe,[arg],env,p);refused(exe,[arg],dict(env,TEXTURAS_MINECRAFT="on"),root)
        bind("0"*64);refused(exe,[arg],env,root);bind()
        for foreign in [native,stripped,mgr_outer,old_outer,initial[:-1]+bytes([initial[-1]^1])]:
            save.write_bytes(foreign);refused(exe,[arg],env,root)
        save.write_bytes(initial);bind(esha,"0"*64);refused(exe,[arg],env,root);bind()
        roommark.write_bytes(b"wrong");refused(exe,[arg],env,root);roommark.write_bytes(rbytes)
        oldroot=p/"qa-map-app-readonly";oldroot.mkdir();refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT=str(oldroot)),oldroot);oldroot.rmdir()
        temp.write_bytes(b"do not delete");refused(exe,[arg],env,root);assert temp.read_bytes()==b"do not delete";temp.unlink()
        before=files(p);assert rejected>=20
        seq=0
        def session(fn):
            nonlocal seq
            seq+=1;out=tmp/f"mgt-{seq}.txt"
            with out.open("wb") as f:
                proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
                def logs():return out.read_text(errors="replace").splitlines()
                def frame(pattern=None,opened=None,done=None):
                    def pred():
                        lines=[l for l in logs() if l.startswith("MGT_FRAME_OK ")]
                        if not lines:return None
                        kv=dict(x.split("=",1) for x in lines[-1].split()[1:])
                        if pattern is not None and kv["slots"]!=pattern:return None
                        if opened is not None and kv["open"]!=str(opened):return None
                        if done is not None and kv["done"]!=str(done):return None
                        assert kv["actual_surface_copy"]=="1" and kv["pixels"]=="98304" and kv["chunks"]=="1" and int(kv["quads"])>0 and kv["workers"]=="0"
                        print(lines[-1],flush=True);return kv
                    return wait(proc,pred)
                try:
                    first=frame();ui=OSInput();fn(proc,ui,frame,logs,first)
                except Exception:
                    print(out.read_text(errors="replace")[-30000:],flush=True);raise
                finally:stop(proc)
        def hit(ui,k,idx,right=False):
            x,y=map(int,k["coords"].split(";")[idx].split(","));ui.click(x,y,right)
        def assert_init():
            assert save.read_bytes()==initial and files(p)==before and not temp.exists()
        def open_table(ui,frame,k):
            w,h=map(int,k["size"].split("x"));ui.click(w//2,h//2,True)
            return frame("M0x1,P8,E,E,E,E",1,0)
        def fill(ui,frame,k):
            k=open_table(ui,frame,k)
            hit(ui,k,0);k=frame("E,P8,E,E,E,M0x1",1,0)
            hit(ui,k,2);k=frame("E,P8,M0x1,E,E,E",1,0)
            hit(ui,k,1);k=frame("E,E,M0x1,E,E,P8",1,0)
            hit(ui,k,3);return frame("E,E,M0x1,P8,Z,E",1,0)
        def cancel_test(proc,ui,frame,logs,k):
            assert k["slots"]=="M0x1,P8,E,E,E,E";k=open_table(ui,frame,k)
            hit(ui,k,4);wait(proc,lambda:any("reason=stale_or_incomplete_output" in l for l in logs()));assert_init()
            hit(ui,k,0);k=frame("E,P8,E,E,E,M0x1",1,0)
            hit(ui,k,3);wait(proc,lambda:any("reason=wrong_input" in l for l in logs()));assert_init()
            hit(ui,k,4);assert_init()
            ui.esc();frame("M0x1,P8,E,E,E,E",0,0);assert_init()
            k=fill(ui,frame,k);assert k["maps"]=="1" and k["save_sha"]==initial_sha
            ui.close();assert proc.wait(20)==0;assert_init()
            assert sum("MGT_CANCEL_OK" in x for x in logs())>=2
        session(cancel_test)
        def temp_test(proc,ui,frame,logs,k):
            k=fill(ui,frame,k);assert_init()
            temp.write_bytes(b"foreign temp")
            try:hit(ui,k,4)
            except Exception:
                if proc.poll() is None:raise
            assert proc.wait(20)!=0 and save.read_bytes()==initial and temp.read_bytes()==b"foreign temp"
            assert not any("MGT_COMMIT_OK" in x for x in logs());temp.unlink();assert_init()
        session(temp_test)
        def stale_test(proc,ui,frame,logs,k):
            k=fill(ui,frame,k);assert_init()
            save.write_bytes(old_outer)
            try:hit(ui,k,4)
            except Exception:
                if proc.poll() is None:raise
            assert proc.wait(20)!=0 and save.read_bytes()==old_outer and not temp.exists()
            assert not any("MGT_COMMIT_OK" in x for x in logs())
            save.write_bytes(initial);assert_init()
        session(stale_test)
        final=None
        def commit_test(proc,ui,frame,logs,k):
            nonlocal final
            k=fill(ui,frame,k);assert_init()
            assert k["maps"]=="1" and k["save_sha"]==initial_sha and k["input_writes"]=="0"
            hit(ui,k,4);k=frame("M1x1,P7,E,E,E,E",0,1)
            final=save.read_bytes();assert final!=initial and final.startswith(b"MCQ2") and k["save_sha"]==sha(final)
            assert k["maps"]=="2" and k["input_writes"]=="1" and not temp.exists()
            assert sum("MGT_COMMIT_OK " in x for x in logs())==1
            w,h=map(int,k["size"].split("x"));ui.click(w//2,h//2,True);hit(ui,k,4)
            wait(proc,lambda:any("reason=right_not_openable" in x for x in logs()) and any("reason=table_closed" in x for x in logs()))
            assert save.read_bytes()==final and not temp.exists();ui.close();assert proc.wait(20)==0
        session(commit_test)
        final_files=files(p);assert final_files==dict(before,**{str(save.relative_to(p)):sha(final)})
        def cold(proc,ui,frame,logs,k):
            assert k["slots"]=="M1x1,P7,E,E,E,E" and k["done"]=="1" and k["maps"]=="2" and k["save_sha"]==sha(final) and k["input_writes"]=="0"
            ui.close();assert proc.wait(20)==0 and files(p)==final_files
        session(cold);session(cold)
        # Export exact actual final witness outside all launch roots for old readers.
        dest=pathlib.Path(published);dest.mkdir(parents=True,exist_ok=True)
        (dest/"outer.mcq2").write_bytes(final);(dest/"positive-native.dvxl").write_bytes(native)
        n=struct.unpack_from("<I",final,4)[0];head=288
        stripped_final=final[head:head+n];assert stripped_final[:8]==b"DVXLMQO2"
        (dest/"stripped.dvxl").write_bytes(stripped_final)
        print(f"MGT_PROCESS_OK rejected={rejected} actual_os_click=1 table_ray=1 shared_layout=1 surface_exact=1 no_prospective_id=1 cancel_esc_close=2 wrong_slot_cursor=2 stale_temp=2 commit=1 cold_final=2 repeated_refused=2 atomic_replace=1 pre_rename_unchanged=1 no_workers=1 no_ordinary_handlers=1 final_sha={sha(final)} full_game=0")
if __name__=="__main__":run()
