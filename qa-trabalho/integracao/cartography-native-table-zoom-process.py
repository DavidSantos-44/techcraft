#!/usr/bin/env python3
"""MCZ physical OS table ray, native ownership/preview/zoom, atomic cold. Disposable only."""
import os,sys,pathlib,tempfile,shutil,subprocess,zlib,importlib.util
import map_app_live_process as mgl
spec=importlib.util.spec_from_file_location("mct_prior_harness",pathlib.Path(__file__).with_name("cartography-native-table-process.py"))
mct=importlib.util.module_from_spec(spec);spec.loader.exec_module(mct)
mgl.TITLE="TechCraft MCZ QA - ampliar mapa"
sha=mgl.sha;files=mgl.files;wait=mgl.wait;stop=mgl.stop
LEAF="qa-cartography-table-native-zoom";ARG="--techcraft-cartography-table-native-zoom"
def run():
    app,ordinary,old_mcd,witness_file,initial_file,native_file,marked_file,source,published=sys.argv[1:]
    witness,a,native,marked=[pathlib.Path(p).read_bytes() for p in (witness_file,initial_file,native_file,marked_file)]
    assert sha(witness)=="dd1fcf3d1862682b9df8195c2b69e6698d220d81884ea693cdaade3818427c67"
    assert sha(a)=="2404e1cbc6f9a4ec25302f9eb472c5720f08e7e6c4e6ad34f23a057b78629b42"
    assert a[:4]==b"MCQ2" and marked[:8]==b"DVXLMQO2" and native[:4]==b"DVXL"
    with tempfile.TemporaryDirectory(prefix="tc-mcz-") as d:
        tmp=pathlib.Path(d).resolve();positive=tmp/"package";positive.mkdir()
        name="TechCraft.exe" if os.name=="nt" else "TechCraft"
        exe=positive/name;shutil.copy2(app,exe);(positive/"atualizador.txt").write_bytes(b"off\n")
        root=positive/LEAF;root.mkdir();(root/"table-witness.mctd").write_bytes(witness);(root/"mundo.mcz").write_bytes(a)
        esha=sha(exe.read_bytes());asha=sha(a);wsha=sha(witness)
        def bind(p,ex=esha,w=wsha,initial=asha):
            (p/"cartography-table-native-zoom-manifest.txt").write_bytes(f"TECHCRAFT MCZ ZOOM MANIFEST 1\nsource={source}\nexe_sha256={ex}\ntable_witness_sha256={w}\ninitial_sha256={initial}\nseed=815432\nupdater=off\n".encode())
            (p/LEAF/(LEAF+"-root.txt")).write_bytes(f"TECHCRAFT MCZ ZOOM ROOT 1\nmode=MCZ\nsource={source}\nexe_sha256={ex}\ntable_witness_sha256={w}\ninitial_sha256={initial}\nseed=815432\nrelative={LEAF}\n".encode())
        bind(positive);initial_tree=files(positive);rel=str((root/"mundo.mcz").relative_to(positive))
        neg=tmp/"negative-a";stale=tmp/"stale-a"
        for p in (neg,stale):shutil.copytree(positive,p);assert files(p)==initial_tree
        base={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        def env(p):return dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MCZ",TECHCRAFT_GERAL_LAUNCH_ROOT=str(p/LEAF),TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_ZOOM="1")
        def exact(p,data):assert files(p)==dict(initial_tree,**{rel:sha(data)}) and (p/LEAF/"mundo.mcz").read_bytes()==data and (p/LEAF/"table-witness.mctd").read_bytes()==witness
        rejected=0
        def refuse(p,args,e,cwd,binary=None,marker=b"MCZ_REFUSED"):
            nonlocal rejected
            before=files(p);r=subprocess.run([str(binary or p/name),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=35)
            assert r.returncode!=0 and marker in r.stdout,(r.returncode,r.stdout[-3000:]);assert files(p)==before;rejected+=1
        p=neg;r=p/LEAF;save=r/"mundo.mcz";temp=r/"mundo.mcz-tmp"
        refuse(p,[],base,p);refuse(p,[ARG],base,r);refuse(p,[ARG],env(p),p)
        refuse(p,[ARG],env(p),r,pathlib.Path(ordinary).resolve());refuse(p,[ARG],env(p),r,pathlib.Path(old_mcd).resolve(),b"MCD_REFUSED")
        for arg in ("--techcraft-cartography-table-native","--techcraft-cartography-table-native-durable","--techcraft-map-app-live-craft","--techcraft-map-app-transaction"):refuse(p,[arg],env(p),r)
        for k,v in {"TECHCRAFT_GERAL_LAUNCH_MODE":"MCD","TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_ZOOM":"0","TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_DURABLE":"1","TECHCRAFT_GERAL_LAUNCH_ROOT":LEAF,"TEXTURAS_MINECRAFT":"on","TECHCRAFT_ECOSSISTEMA":"1","MINECRAFT_HOME":str(tmp/"fake-java")}.items():refuse(p,[ARG],dict(env(p),**{k:v}),r)
        for values in [("0"*64,wsha,asha),(esha,"0"*64,asha),(esha,wsha,"0"*64)]:
            bind(p,*values);refuse(p,[ARG],env(p),r)
        bind(p);mark=r/(LEAF+"-root.txt");old=mark.read_bytes();mark.write_bytes(b"foreign");refuse(p,[ARG],env(p),r);mark.write_bytes(old)
        (r/"table-witness.mctd").write_bytes(a);refuse(p,[ARG],env(p),r);(r/"table-witness.mctd").write_bytes(witness)
        def mutate(i):
            x=bytearray(a);x[i]^=1;x[-4:]=zlib.crc32(x[:-4]).to_bytes(4,"little");return bytes(x)
        for bad in [witness,native,marked,a[:-1]+bytes([a[-1]^1])]+[mutate(i) for i in (4,8,12,16,20,24,26,28,32,96,160,224,288,len(a)-5)]:
            save.write_bytes(bad);refuse(p,[ARG],env(p),r)
        save.write_bytes(a);temp.write_bytes(b"foreign temp");refuse(p,[ARG],env(p),r);assert temp.read_bytes()==b"foreign temp";temp.unlink();exact(p,a)
        seq=0
        def session(p,data,stage,fn):
            nonlocal seq
            seq+=1;out=tmp/f"mcz-{seq}.log";root=p/LEAF
            with out.open("wb") as log:
                proc=subprocess.Popen([str(p/name),ARG],cwd=root,env=env(p),stdout=log,stderr=subprocess.STDOUT)
                def logs():return out.read_text(errors="replace").splitlines()
                def frame(screen="Playing",pred=lambda k:True):
                    def get():
                        rows=[x for x in logs() if x.startswith("MCZ_FRAME_OK ")]
                        if not rows:return None
                        k=dict(x.split("=",1) for x in rows[-1].split()[1:])
                        assert k["ray"]=="4206" and int(k["drawn"])>0 and k["quads"]=="11"
                        if k["screen"]!=screen or not pred(k):return None
                        print(rows[-1],flush=True);return k
                    return wait(proc,get)
                try:
                    first=frame(pred=lambda k:k["menu"]=="0" and k["durable"]==str(stage) and k["map"]==str(stage) and k["paper"]==str(1-stage) and k["stone"]=="1" and k["maps"]==str(stage+1) and k["txn"]==k["saves"]=="0")
                    assert first["save_sha"]==sha(data);exact(p,data);ui=mct.CapturedInput(proc.pid)
                    return fn(p,proc,ui,frame,logs,first,data)
                except Exception:print(out.read_text(errors="replace")[-60000:],flush=True);raise
                finally:stop(proc)
        def pixel(k,name):
            w,h=map(int,k["size"].split("x"))
            if name.startswith("i"):
                i=int(name[1:]);x=-.65+(i%9)*.16;y=-.61 if i<9 else -.42+((i-9)//9)*.16
            else:x,y={"map":(-.45,.29),"paper":(-.12,.29),"out":(.35,.29),"foreign":(.75,.55)}[name]
            return (round((x+1)*.5*w),round((1-y)*.5*h))
        def open_menu(ui,frame):
            ui.mouse_right();return frame(pred=lambda k:k["menu"]=="1" and k["shown"]=="1")
        def refusal(p,proc,ui,frame,logs,k,data,action):
            n=sum(l.startswith("MCZ_INPUT_REFUSED") for l in logs());revision=k["revision"];action()
            wait(proc,lambda:sum(l.startswith("MCZ_INPUT_REFUSED") for l in logs())>n)
            v=frame(pred=lambda z:z["revision"]==revision and z["menu"]==k["menu"])
            for field in ("map","paper","stone","row0","row1","cursor","cursor_item","maps","txn","durable","saves"):assert k[field]==v[field],(field,k,v)
            exact(p,data);return v
        def click(p,proc,ui,frame,k,data,slot,check):
            previous=int(k["revision"]);ui.click(*pixel(k,slot));ui.move_clear()
            k=frame(pred=lambda z:int(z["revision"])>previous and z["shown"]=="1" and check(z))
            exact(p,data);return k
        def navigate(ui,frame):
            ui.key("Escape");frame("Paused",lambda k:k["nav"]=="0" and k["menu"]=="0")
            ui.key("s");frame("Paused",lambda k:k["nav"]=="1")
            ui.key("s");frame("Paused",lambda k:k["nav"]=="2")
        def zoom(p,proc,ui,frame,logs,first,data,controls):
            k=open_menu(ui,frame)
            if controls:
                for action in (lambda:ui.click(*pixel(k,"out")),lambda:ui.click(*pixel(k,"out"),right=True),lambda:ui.shift_click(*pixel(k,"out")),lambda:ui.click(*pixel(k,"foreign")),lambda:ui.key("q")):
                    k=refusal(p,proc,ui,frame,logs,k,data,action)
                k=click(p,proc,ui,frame,k,data,"i2",lambda z:z["stone"]=="0" and int(z["cursor_item"])>0)
                k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.click(*pixel(k,"map")))
                k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.key("Escape"))
                k=click(p,proc,ui,frame,k,data,"i2",lambda z:z["stone"]=="1" and z["cursor_item"]=="0")
            k=click(p,proc,ui,frame,k,data,"i0",lambda z:z["map"]=="-1" and z["cursor"]=="0")
            k=click(p,proc,ui,frame,k,data,"map",lambda z:z["row0"]=="0" and z["cursor_item"]=="0")
            k=click(p,proc,ui,frame,k,data,"i1",lambda z:z["paper"]=="0" and int(z["cursor_item"])>0)
            k=click(p,proc,ui,frame,k,data,"paper",lambda z:z["row1"]=="1" and z["preview"]=="1" and z["maps"]=="1" and z["cursor_item"]=="0")
            assert any(l.startswith("MCZ_GPU_PREVIEW_OK ") and f"revision={k['revision']} " in l for l in logs())
            if controls:
                k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.click(*pixel(k,"out"),right=True))
                k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.shift_click(*pixel(k,"out")))
                k=click(p,proc,ui,frame,k,data,"i2",lambda z:z["stone"]=="0" and int(z["cursor_item"])>0)
                k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.click(*pixel(k,"out")))
                k=click(p,proc,ui,frame,k,data,"i2",lambda z:z["stone"]=="1" and z["preview"]=="1" and z["cursor_item"]=="0")
            k=click(p,proc,ui,frame,k,data,"out",lambda z:z["txn"]=="1" and z["maps"]=="2" and z["cursor"]=="1" and z["row0"]=="-1" and z["row1"]=="0")
            assert sum(l.startswith("MCZ_NATIVE_ZOOM_OK") for l in logs())==1
            if controls:
                k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.click(*pixel(k,"out")))
                k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.key("Escape"))
            k=click(p,proc,ui,frame,k,data,"i0",lambda z:z["map"]=="1" and z["cursor_item"]=="0" and z["maps"]=="2" and z["txn"]=="1")
            ui.key("Escape");frame(pred=lambda z:z["menu"]=="0" and z["map"]=="1" and z["txn"]=="1");exact(p,data);navigate(ui,frame)
        def positive_run(p,proc,ui,frame,logs,first,data):
            zoom(p,proc,ui,frame,logs,first,data,True)
            ui.key("Return");title=frame("Title",lambda k:k["durable"]=="1" and k["saves"]=="1")
            b=(p/LEAF/"mundo.mcz").read_bytes();assert b!=a and b[:4]==b"MCQ2" and title["save_sha"]==sha(b);exact(p,b)
            assert sum(l.startswith("MCZ_SAVE_OK ") for l in logs())==1
            ui.close();assert proc.wait(35)==0;exact(p,b);return b
        b=session(positive,a,0,positive_run)
        def cold_run(p,proc,ui,frame,logs,first,data):
            k=open_menu(ui,frame);assert k["preview"]=="0" and k["maps"]=="2"
            k=click(p,proc,ui,frame,k,data,"i0",lambda z:z["cursor"]=="1")
            k=refusal(p,proc,ui,frame,logs,k,data,lambda:ui.click(*pixel(k,"map")))
            k=click(p,proc,ui,frame,k,data,"i0",lambda z:z["map"]=="1" and z["cursor_item"]=="0")
            ui.key("Escape");frame(pred=lambda z:z["menu"]=="0");navigate(ui,frame)
            n=sum(l.startswith("MCZ_SAVE_REFUSED") for l in logs());ui.key("Return");wait(proc,lambda:sum(l.startswith("MCZ_SAVE_REFUSED") for l in logs())>n)
            frame("Paused",lambda z:z["durable"]=="1" and z["saves"]=="0");ui.key("Escape");frame()
            ui.close();assert proc.wait(35)==0 and any(l.startswith("MCZ_NATIVE_CLOSE_OK") for l in logs());exact(p,data)
        for _ in range(2):session(positive,b,1,cold_run)
        def stale_run(p,proc,ui,frame,logs,first,data):
            zoom(p,proc,ui,frame,logs,first,data,False)
            temp=p/LEAF/"mundo.mcz-tmp";temp.write_bytes(b"foreign precommit");tree=files(p)
            if proc.poll() is None:
                try:ui.key("Return")
                except Exception:
                    if proc.poll() is None:raise
            assert proc.wait(35)!=0 and any("MCZ_REFUSED" in l for l in logs());assert files(p)==tree and temp.read_bytes()==b"foreign precommit" and (p/LEAF/"mundo.mcz").read_bytes()==a
        session(stale,a,0,stale_run)
        exact(positive,b);exact(neg,a)
        out=pathlib.Path(published);(out/"actual-zoom-a.mcq2").write_bytes(a);(out/"actual-zoom-b.mcq2").write_bytes(b)
        print(f"MCZ_PROCESS_OK rejected_prelaunch={rejected} actual_native_ray=1 actual_native_ownership=1 actual_gpu_preview=1 actual_zoom=1 paper_debit=1 actual_save_title=1 cold_b=2 replay_refused=2 stale_precommit=1 immutable_table=1 a_sha={sha(a)} b_sha={sha(b)}",flush=True)
if __name__=="__main__":
    if os.name=="nt":mct.run=run;mct.windows_ci_display_run()
    else:run()
