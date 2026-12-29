#!/usr/bin/env python3
"""MLC actual private native App: physical input, native craft/air, three cold saves."""
import os,sys,pathlib,tempfile,shutil,subprocess,time,ctypes as C
import map_app_live_process as mgl
sha=mgl.sha;files=mgl.files;wait=mgl.wait;stop=mgl.stop
mgl.TITLE="TechCraft MLC QA - mapa vivo fabricacao"
class Input(mgl.OSInput):
    def move_clear(self):
        if os.name=="nt":
            self.focus();p=self.W.POINT(20,20);assert self.u.ClientToScreen(self.h,C.byref(p))
            assert self.u.SetCursorPos(p.x,p.y)
            actual=self.W.POINT();assert self.u.GetCursorPos(C.byref(actual));assert (actual.x,actual.y)==(p.x,p.y)
        else:self.x("mousemove","--window",self.h,20,20)
        time.sleep(.20)
    def mouse_right(self):
        if os.name=="nt":
            self.focus();assert not self.u.GetAsyncKeyState(2)&0x8000
            self.send_mouse(8);time.sleep(.20)
            try:assert self.u.GetAsyncKeyState(2)&0x8000
            finally:self.send_mouse(16)
            time.sleep(.45);assert not self.u.GetAsyncKeyState(2)&0x8000
        else:self.x("click",3)
        time.sleep(.2)
    def look(self,dy):
        if os.name=="nt":
            self.focus();v=self.I();v.kind=0;v.data.mi=self.MI(0,dy,0,1,0,0)
            assert self.u.SendInput(1,C.byref(v),C.sizeof(v))==1
        else:self.x("mousemove_relative","--",0,dy)
        print(f"MLC_OS_RELATIVE_LOOK_QUEUED dy={dy}",flush=True);time.sleep(.3)
    def shift_click(self,x,y):
        if os.name=="nt":
            self.focus();vk=0xa0;raw=self.u.MapVirtualKeyW(vk,4);reverse=self.u.MapVirtualKeyW(0x2a,3)
            assert raw==0x2a and reverse==vk and not self.u.GetAsyncKeyState(vk)&0x8000
            v=self.I();v.kind=1;v.data.ki=self.KI(0,0x2a,8,0,0)
            assert self.u.SendInput(1,C.byref(v),C.sizeof(v))==1;time.sleep(.2)
            try:
                assert self.u.GetAsyncKeyState(vk)&0x8000;self.click(x,y)
            finally:v.data.ki.flags=10;assert self.u.SendInput(1,C.byref(v),C.sizeof(v))==1
            time.sleep(.2);assert not self.u.GetAsyncKeyState(vk)&0x8000
        else:
            self.x("keydown","Shift_L")
            try:self.click(x,y)
            finally:self.x("keyup","Shift_L")

def run():
    exe_path,author,outer,native,plain,stripped,published,source,*old_files=sys.argv[1:]
    initial,native,plain,stripped=[pathlib.Path(x).read_bytes() for x in [outer,native,plain,stripped]]
    initial_sha=sha(initial);assert initial.startswith(b"MCQ2") and native[:8]==b"DVXLNWC1" and stripped[:8]==b"DVXLMQO2"
    release=os.environ.get("TC_MLC_RELEASE_MODE")
    if release is not None:
        import map_app_live_craft_release as rel
        assert os.name=="nt" and release in ("cap1","cap0")
        assert source==rel.SOURCE and initial_sha==rel.INITIAL_SHA
        reference=pathlib.Path(os.environ["TC_MLC_RELEASE_REFERENCE"])
    captured=[];capture_size=None
    with tempfile.TemporaryDirectory(prefix="tc-mlc-") as d:
        tmp=pathlib.Path(d).resolve();p=tmp/"package"
        if release=="cap0":
            p=rel.extract_exact(pathlib.Path(os.environ["TC_MLC_RELEASE_ARCHIVE"]),tmp/"fresh extraction with spaces",pathlib.Path(exe_path),initial)
        else:p.mkdir()
        exe=p/("TechCraft.exe" if os.name=="nt" else "TechCraft")
        if release!="cap0":shutil.copy2(exe_path,exe);(p/"atualizador.txt").write_bytes(b"off\n")
        leaf="qa-map-app-live-craft";root=p/leaf;room=root/"mundos"/leaf
        save=room/"mundo.dvxl";temp=room/"mundo.mlc-tmp"
        roommark=room/(leaf+"-room.txt");rbytes=b"TECHCRAFT MAP APP LIVE CRAFT ROOM 1\nseed=815431\nscoped native live craft corridor\n"
        if release!="cap0":room.mkdir(parents=True);save.write_bytes(initial);roommark.write_bytes(rbytes)
        else:assert save.read_bytes()==initial and roommark.read_bytes()==rbytes
        rmark=root/(leaf+"-root.txt");manifest=p/"map-app-live-craft-manifest.txt";esha=sha(exe.read_bytes())
        def bind(hash=esha,init=initial_sha):
            manifest.write_bytes(f"TECHCRAFT MAP APP LIVE CRAFT MANIFEST 1\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815431\nupdater=off\n".encode())
            rmark.write_bytes(f"TECHCRAFT MAP APP LIVE CRAFT ROOT 1\nmode=MLC\nsource={source}\nexe_sha256={hash}\ninitial_sha256={init}\nseed=815431\nrelative={leaf}\n".encode())
        if release!="cap0":bind()
        else:assert files(p)==rel.expected_tree(pathlib.Path(exe_path),initial)
        base={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update({"TECHCRAFT_UPDATE_URL":"off","TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off","SONS_MINECRAFT":"off","JOGO_SEM_PAUSA":"1","MINECRAFT_HOME":str(tmp/"missing-java")})
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MLC",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_MAP_APP_LIVE_CRAFT="1",TECHCRAFT_MAP_LIVE_CRAFT_CAPTURE="1")
        arg="--techcraft-map-app-live-craft";rejected=0
        def refused(args,e,cwd):
            nonlocal rejected
            before=files(p);r=subprocess.run([str(exe),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=35)
            assert r.returncode!=0 and b"MLC_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(p)==before,"refusal wrote files";rejected+=1
        refused([],base,p);refused([arg],base,p);refused([arg],env,p)
        if release is not None:refused(["--techcraft-map-app-live-craft-proof"],env,root)
        for a in ["--techcraft-map-app-live","--techcraft-map-app-craft","--techcraft-map-runtime","--techcraft-map-app-readonly","--techcraft-map-app-exploration"]:refused([a],env,root)
        for k,v in {"TECHCRAFT_GERAL_LAUNCH_MODE":"MGL","TECHCRAFT_QA_MAP_APP_LIVE":"1","TECHCRAFT_QA_MAP_APP_LIVE_CRAFT":"0","TECHCRAFT_GERAL_LAUNCH_ROOT":leaf,"TEXTURAS_MINECRAFT":"on","TECHCRAFT_MAP_LIVE_CRAFT_CAPTURE":"unknown","TECHCRAFT_ECOSSISTEMA":"1"}.items():
            refused([arg],dict(env,**{k:v}),root)
        bind("0"*64);refused([arg],env,root);bind()
        bind(esha,"0"*64);refused([arg],env,root);bind()
        foreign=[plain,native,stripped,initial[:-1]+bytes([initial[-1]^1])]+[pathlib.Path(x).read_bytes() for x in old_files]
        for data in foreign:
            save.write_bytes(data);refused([arg],env,root)
        save.write_bytes(initial);roommark.write_bytes(b"bad");refused([arg],env,root);roommark.write_bytes(rbytes)
        temp.write_bytes(b"foreign temp");refused([arg],env,root);assert temp.read_bytes()==b"foreign temp";temp.unlink()
        before=files(p)
        def exact(data):assert save.read_bytes()==data and files(p)==dict(before,**{str(save.relative_to(p)):sha(data)}) and not temp.exists()
        seq=0
        def session(fn):
            nonlocal seq
            seq+=1;out=tmp/f"mlc-{seq}.txt"
            with out.open("wb") as log:
                if release=="cap0":proc=rel.LauncherProcess(p,base,log)
                else:proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT)
                def logs():return out.read_text(errors="replace").splitlines()
                def frame(screen=None,pred=lambda k:True,printing=True):
                    def get():
                        rows=[l for l in logs() if l.startswith("MLC_FRAME_OK ")]
                        if not rows:return None
                        k=dict(v.split("=",1) for v in rows[-1].split()[1:])
                        if (screen is not None and k["screen"]!=screen) or not pred(k):return None
                        if k["screen"]=="Playing":
                            assert k["resident"]==k["active"]=="9" and k["pending"]=="0" and int(k["drawn"])>0 and int(k["quads"])>0
                            if k["maps"]=="1" and k["selected"]=="0" and k["ui"]=="0":assert k["panel"]=="1" and k["pixels"]==("0" if release=="cap0" else "65536")
                            else:assert k["panel"]=="0" and k["pixels"]=="0"
                        if printing:print(rows[-1],flush=True)
                        return k
                    return wait(proc,get)
                def ui_frame(after=0):
                    def get():
                        rows=[l for l in logs() if l.startswith("MLC_UI_FRAME_OK ")]
                        if not rows:return None
                        k=dict(v.split("=",1) for v in rows[-1].split()[1:])
                        if int(k["serial"])<=after:return None
                        print(rows[-1],flush=True);return k
                    return wait(proc,get)
                try:
                    first=frame("Title")
                    if release=="cap0":
                        owner=wait(proc,lambda:proc.child_pid(logs()));ui=Input(owner);proc.bind_verified_window(ui,owner)
                    else:ui=Input(proc.pid)
                    ui.key("Return");frame("Worlds");ui.key("Return")
                    opened=frame("Playing")
                    assert any(x.startswith("MLC_NATIVE_RESIDENTS_OK ") for x in logs())
                    fn(proc,ui,frame,ui_frame,logs,first,opened)
                except Exception:
                    print(out.read_text(errors="replace")[-60000:],flush=True);raise
                finally:
                    stop(proc)
                    if release=="cap0":proc.close()
        for kind in ["temp","stale"]:
            def corrupt(proc,ui,frame,uf,logs,first,k):
                exact(initial)
                if kind=="temp":temp.write_bytes(b"foreign live temp")
                else:save.write_bytes(stripped)
                altered=files(p);assert proc.wait(35)!=0
                assert any("MLC_REFUSED" in l and "stale" in l for l in logs())
                assert files(p)==altered
                if kind=="temp":temp.unlink()
                else:save.write_bytes(initial)
                exact(initial)
            session(corrupt)
        snapshots={};frames={}
        def commit(proc,ui,frame,logs,prior,stage):
            exact(prior);ui.key("Escape");saved=frame("Paused",lambda k:int(k["stage"])==stage)
            ui.key("s");ui.key("Return");title=frame("Title",lambda k:int(k["durable"])==stage and int(k["saves"])==1)
            data=save.read_bytes();assert data!=prior and title["save_sha"]==sha(data)
            assert sum(l.startswith("MLC_SAVE_OK ") for l in logs())==1;exact(data)
            snapshots[stage]=data;frames[stage]=saved
            ui.close();assert proc.wait(35)==0;exact(data)
        def a_save(proc,ui,frame,uf,logs,first,k):
            assert k["stage"]==k["durable"]=="0" and k["maps"]=="0" and k["ray_hit"]=="1"
            frame("Playing",lambda v:int(v["clock"])>=4);commit(proc,ui,frame,logs,initial,0)
        session(a_save)
        def b_craft(proc,ui,frame,uf,logs,first,k):
            nonlocal capture_size
            assert k["stage"]==k["durable"]=="0" and k["maps"]=="0" and k["ray_hit"]=="1"
            assert first["save_sha"]==sha(snapshots[0]);exact(snapshots[0])
            ui.mouse_right();frame("Playing",lambda v:v["ui"]=="1")
            wait(proc,lambda:any(l.startswith("MLC_NATIVE_TABLE_RAY_OK") for l in logs()))
            ui.move_clear();u=uf();assert u["preview"]=="0" and u["changed"]=="0"
            if release is not None:capture_size=tuple(map(int,u["size"].split("x")))
            def pos(name):return tuple(map(int,u[name].split(",")))
            def rejected_click(call):
                n=sum("MLC_INPUT_REFUSED" in l or "MLC_UNSUPPORTED_INPUT_REFUSED" in l for l in logs());serial=u["serial"];call();ui.move_clear()
                wait(proc,lambda:sum("MLC_INPUT_REFUSED" in l or "MLC_UNSUPPORTED_INPUT_REFUSED" in l for l in logs())>n)
                assert not any(l.startswith("MLC_UI_FRAME_OK ") and int(dict(x.split("=",1) for x in l.split()[1:])["serial"])>int(serial) for l in logs())
                exact(snapshots[0])
            rejected_click(lambda:ui.click(*pos("out")))
            rejected_click(lambda:ui.click(*pos("i1")))
            rejected_click(ui.close)
            def click(name,right=False):
                nonlocal u
                previous=int(u["serial"]);ui.click(*pos(name),right=right);ui.move_clear();u=uf(previous)
                exact(snapshots[0])
            click("i0")
            for i in range(9):
                if i!=4:click("c"+str(i),True)
            click("i2");click("c4")
            assert u["preview"]=="1" and int(u["changed"])>0
            rejected_click(lambda:ui.click(*pos("out"),right=True))
            rejected_click(lambda:ui.shift_click(*pos("out")))
            click("out");assert u["preview"]=="0" and u["changed"]=="0"
            click("i0");assert u["preview"]=="0"
            ui.key("Escape");b=frame("Playing",lambda v:v["ui"]=="0" and v["stage"]=="1")
            assert b["maps"]=="0" and b["durable"]=="0";exact(snapshots[0])
            # The just-crafted blank cannot skip the durable B boundary.
            n=sum("MLC_INPUT_REFUSED" in l for l in logs());ui.look(-240)
            frame("Playing",lambda v:v["ray_hit"]=="0")
            ui.mouse_right();wait(proc,lambda:sum("MLC_INPUT_REFUSED" in l for l in logs())>n);exact(snapshots[0])
            commit(proc,ui,frame,logs,snapshots[0],1)
        session(b_craft)
        def c_activate(proc,ui,frame,uf,logs,first,k):
            assert k["stage"]==k["durable"]=="1" and k["maps"]=="0" and first["save_sha"]==sha(snapshots[1]);exact(snapshots[1])
            old_pitch=float(k["pitch"])
            if k["ray_hit"]=="1":
                ui.look(-240);k=frame("Playing",lambda v:v["ray_hit"]=="0" and float(v["pitch"])>old_pitch)
            assert k["ray_hit"]=="0"
            ui.mouse_right()
            wait(proc,lambda:any(l.startswith("MLC_NATIVE_ACTIVATE_OK actual_ray_miss=1 native_hand=1 map_id=0") for l in logs()))
            c=frame("Playing",lambda v:v["stage"]=="2" and int(v["step"])>=16 and v["nonzero"]=="2024")
            assert c["far"]=="0" and c["unknown_pixel"]=="0";exact(snapshots[1])
            # Natural physical inverse look after air activation; movement uses
            # the same ordinary horizontal corridor view as MGL, not a forced camera.
            ui.look(240)
            level=frame("Playing",lambda v:abs(float(v["pitch"]))<.35)
            assert float(level["pitch"])<float(c["pitch"]) and abs(float(level["yaw"])-float(c["yaw"]))<.005
            assert all(abs(float(level[k])-float(c[k]))<.005 for k in ("x","y","z"))
            assert (level["stage"],level["durable"],level["maps"],level["nonzero"],level["store_sha"])==("2","1","1","2024",c["store_sha"])
            exact(snapshots[1])
            print("MLC_OS_LEVEL_LOOK_OK pitch="+level["pitch"]+" yaw="+level["yaw"]+" real_position_unchanged=1 native_map_unchanged=1",flush=True)
            def later_selection_present(prior,label):
                before=int(prior["clock"])
                later=frame("Playing",lambda v:int(v["clock"])>=before+2)
                same=("stage","durable","ui","selected","x","y","z","yaw","pitch","maps","nonzero","far","unknown_pixel","panel","surface_sha","store_sha","save_sha","saves","source","resident","active","pending")
                assert all(later[x]==prior[x] for x in same),("selection state changed before later present",prior,later)
                assert later["stage"]=="2" and later["durable"]=="1" and later["maps"]=="1" and later["ui"]=="0"
                if label=="active":assert later["selected"]=="0" and later["panel"]=="1" and later["surface_sha"]!="none"
                else:
                    assert label=="inactive" and later["selected"]=="1" and later["panel"]==later["pixels"]=="0" and later["surface_sha"]=="none"
                    assert later["step"]==prior["step"] and later["active_ticks"]==prior["active_ticks"] and later["store_sha"]==prior["store_sha"]
                print(f"MLC_RELEASE_SELECTION_AFTER_PRESENT_OK capture={release} label={label} first_clock={before} later_clock={later['clock']} same_native_state=1 single_roi=1",flush=True)
            if release is not None:
                later_selection_present(level,"active")
                active_roi=rel.screen_map_roi(ui,capture_size,release+"-active")
            ui.key("2");off=frame("Playing",lambda v:v["selected"]=="1")
            if release is not None:
                later_selection_present(off,"inactive")
                inactive_roi=rel.screen_map_roi(ui,capture_size,release+"-inactive")
                assert active_roi!=inactive_roi and len(active_roi)==len(inactive_roi)==256*256*3
                print("MLC_RELEASE_PANEL_SELECTION_OK foreground=1 actual_active_inactive_different=1",flush=True)
            off2=frame("Playing",lambda v:v["selected"]=="1" and int(v["inactive_ticks"])>=int(off["inactive_ticks"])+4)
            assert off2["step"]==off["step"] and off2["store_sha"]==off["store_sha"]
            n=sum("MLC_INPUT_REFUSED" in l for l in logs());ui.mouse_right();wait(proc,lambda:sum("MLC_INPUT_REFUSED" in l for l in logs())>n)
            assert frame("Playing",lambda v:v["selected"]=="1")["store_sha"]==off2["store_sha"];exact(snapshots[1])
            ui.key("1");on=frame("Playing",lambda v:v["selected"]=="0")
            ui.key("Escape");pause=frame("Paused");time.sleep(.5);again=frame("Paused")
            assert (pause["clock"],pause["step"],pause["store_sha"])==(again["clock"],again["step"],again["store_sha"])
            ui.key("Escape");frame("Playing")
            x0=float(on["x"]);ui.hold_w(lambda:frame("Playing",lambda v:float(v["x"])>=x0+2.05,False))
            moved=frame("Playing",lambda v:float(v["x"])>=x0+2 and v["far"]=="46" and v["nonzero"]=="2032")
            assert moved["unknown_pixel"]=="0";commit(proc,ui,frame,logs,snapshots[1],2)
        session(c_activate)
        def cold(proc,ui,frame,uf,logs,first,k):
            assert first["save_sha"]==sha(snapshots[2]) and k["stage"]==k["durable"]=="2"
            k=frame("Playing",lambda v:v["selected"]=="0" and v["far"]=="46" and v["nonzero"]=="2032")
            assert k["store_sha"]==frames[2]["store_sha"] and int(k["clock"])>=int(frames[2]["clock"])
            if release is not None:
                # This marker is emitted after a real Gfx present. Wait for one
                # later distinct native clock frame before a single compositor
                # sample; never poll pixels or retry a failed ROI.
                prior=k;before=int(prior["clock"])
                k=frame("Playing",lambda v:int(v["clock"])>=before+2)
                same=("stage","durable","ui","selected","x","y","z","yaw","pitch","maps","nonzero","far","unknown_pixel","panel","surface_sha","store_sha","save_sha","saves","source","resident","active","pending")
                assert all(k[x]==prior[x] for x in same),("cold state changed before later present",prior,k)
                assert k["stage"]==k["durable"]=="2" and k["maps"]==k["panel"]=="1" and k["selected"]==k["ui"]=="0" and k["surface_sha"]!="none"
                print(f"MLC_RELEASE_COLD_AFTER_PRESENT_OK capture={release} first_clock={before} later_clock={k['clock']} same_native_state=1 single_roi=1",flush=True)
                rgb=rel.screen_map_roi(ui,capture_size,release+"-cold")
                assert len(rgb)==256*256*3 and len(set(zip(rgb[0::3],rgb[1::3],rgb[2::3])))>2
                captured.append(rgb)
                if release=="cap0":assert rgb==reference.read_bytes(),"actual release launcher map ROI differs from proved cap1 release"
                print(f"MLC_RELEASE_COLD_ROI_OK capture={release} actual_pixels=65536 sha={sha(rgb)} same_reference={int(release=='cap0')}",flush=True)
            exact(snapshots[2]);ui.key("Escape");frame("Paused");stop(proc);exact(snapshots[2])
        def held_stale(proc,ui,frame,uf,logs,first,k):
            prior=snapshots[2]
            assert k["stage"]==k["durable"]=="2" and first["save_sha"]==sha(prior)
            k=frame("Playing",lambda v:v["selected"]=="0" and v["far"]=="46" and v["nonzero"]=="2032")
            x0=float(k["x"])
            def invalidate_while_held():
                frame("Playing",lambda v:float(v["x"])>=x0+.10,False)
                if os.name!="nt":
                    wait(proc,lambda:any(l.startswith("MLC_HELD_REPEAT_NOOP physical_w=1 already_held=1 forwarded=0") for l in logs()))
                exact(prior)
                temp.write_bytes(b"foreign held-W temp")
                altered=files(p);assert proc.wait(35)!=0
                assert any("MLC_REFUSED" in l and "stale" in l for l in logs())
                assert files(p)==altered and save.read_bytes()==prior and temp.read_bytes()==b"foreign held-W temp"
                temp.unlink();exact(prior)
            ui.hold_w(invalidate_while_held);exact(prior)
            print("MLC_HELD_REPEAT_STALE_OK actual_w=1 foreign_temp_preserved=1 next_lease_refused=1 save_unchanged=1",flush=True)
        session(held_stale)
        session(cold);session(cold)
        if release is not None:
            assert len(captured)==2 and captured[0]==captured[1]
            if release=="cap1":
                with reference.open("xb") as f:f.write(captured[0])
            else:assert reference.read_bytes()==captured[0]
            print(f"MLC_RELEASE_GUI_OK mode={release} actual_native_output=1 actual_screen_map=1 two_cold_exact=1",flush=True)
        def inspect(data,kind):
            r=subprocess.run([author,"inspect",kind],input=data,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=45)
            assert r.returncode==0,(r.returncode,r.stderr[-2000:]);return r.stdout
        assert inspect(initial,"native")==native and inspect(initial,"stripped")==stripped
        for stage,data in snapshots.items():
            dest=pathlib.Path(published)/str(stage);dest.mkdir(parents=True,exist_ok=False)
            nat=inspect(data,"native");strip=inspect(data,"stripped")
            assert nat[:8]==b"DVXLNWC1" and strip[:8]==b"DVXLMQO2"
            (dest/"outer.mcq2").write_bytes(data);(dest/"positive-native.dvxl").write_bytes(nat);(dest/"stripped.dvxl").write_bytes(strip);(dest/"plain-native.dvxl").write_bytes(plain)
        print(f"MLC_PROCESS_OK rejected={rejected} actual_native_craft=1 actual_output_roi=1 actual_air_use=1 stages_saved_cold=3 actual_atomic_save=3 final_cold=2 stale_temp=2 map_id=0 far46=1 full2032=1 actual_clock=1 native_movement=1 no_ordinary=1",flush=True)
if __name__=="__main__":
    # Reuse the exact MGL CI-only window/display validation, restoring any mode.
    mgl.run=run
    if os.name=="nt":mgl.windows_ci_display_run()
    else:run()
