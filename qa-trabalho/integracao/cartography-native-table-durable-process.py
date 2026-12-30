#!/usr/bin/env python3
"""Actual exclusive MCD native placement, native Pause/SaveAndTitle and cold B. Disposable only."""
import os,sys,pathlib,tempfile,shutil,subprocess,time,zlib,importlib.util
import map_app_live_process as mgl
spec=importlib.util.spec_from_file_location("mct_prior_harness",pathlib.Path(__file__).with_name("cartography-native-table-process.py"))
mct=importlib.util.module_from_spec(spec);spec.loader.exec_module(mct)
mgl.TITLE="TechCraft MCD QA - bancada duravel"
sha=mgl.sha;files=mgl.files;wait=mgl.wait;stop=mgl.stop
LEAF="qa-cartography-table-native-durable";ARG="--techcraft-cartography-table-native-durable"
def marked(data):
    assert data[:4]==b"MCT2" and data[-8:-4]==b"MCDF" and zlib.crc32(data[:-4])==int.from_bytes(data[-4:],"little")
    length=int.from_bytes(data[20:24],"little");assert 238+length+8==len(data)
    body=data[238:238+length];assert body[:8]==b"DVXLMCO2" and zlib.crc32(body[:-4])==int.from_bytes(body[-4:],"little")
    return body
def run():
    app,ordinary,transient,pristine,initial_file,plain,marked_old,source,published=sys.argv[1:]
    pristine=pathlib.Path(pristine).read_bytes();a=pathlib.Path(initial_file).read_bytes();plain=pathlib.Path(plain).read_bytes();old=pathlib.Path(marked_old).read_bytes()
    assert pristine[:4]==b"MCT1" and a[6]==0 and old[:8]==b"DVXLMCO1"
    ma=marked(a);assert a[24:88]==sha(pristine).encode() and a[88:152]==b"0"*64
    with tempfile.TemporaryDirectory(prefix="tc-mcd-") as d:
        tmp=pathlib.Path(d).resolve();p=tmp/"package";p.mkdir();exe=p/("TechCraft.exe" if os.name=="nt" else "TechCraft")
        shutil.copy2(app,exe);(p/"atualizador.txt").write_bytes(b"off\n")
        root=p/LEAF;root.mkdir();prior=root/"pristine.mct";prior.write_bytes(pristine);save=root/"mundo.mctd";save.write_bytes(a);temp=root/"mundo.mctd-tmp"
        mark=root/(LEAF+"-root.txt");manifest=p/"cartography-table-native-durable-manifest.txt";esha=sha(exe.read_bytes());psha=sha(pristine);asha=sha(a)
        def bind(hash=esha,pristine_sha=psha,initial_sha=asha):
            manifest.write_bytes(f"TECHCRAFT MCD DURABLE MANIFEST 2\nsource={source}\nexe_sha256={hash}\npristine_sha256={pristine_sha}\ninitial_sha256={initial_sha}\nseed=815432\nupdater=off\n".encode())
            mark.write_bytes(f"TECHCRAFT MCD DURABLE ROOT 2\nmode=MCD\nsource={source}\nexe_sha256={hash}\npristine_sha256={pristine_sha}\ninitial_sha256={initial_sha}\nseed=815432\nrelative={LEAF}\n".encode())
        bind()
        base={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper() not in ("TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME")}
        base.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MCD",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_DURABLE="1")
        # Positive and negative controls never share writable package roots.
        # Both start from an independently copied exact authored A; B controls
        # later use an exact copy of the actual committed positive B.
        positive=p;positive_before=files(p);positive_save=save
        negative_a=tmp/"negative-a";shutil.copytree(positive,negative_a);assert files(negative_a)==positive_before
        before=files(p);rel=str(save.relative_to(p))
        def select_package(package):
            nonlocal p,exe,root,prior,save,temp,mark,manifest,env,before,rel
            p=package;exe=p/("TechCraft.exe" if os.name=="nt" else "TechCraft")
            root=p/LEAF;prior=root/"pristine.mct";save=root/"mundo.mctd";temp=root/"mundo.mctd-tmp"
            mark=root/(LEAF+"-root.txt");manifest=p/"cartography-table-native-durable-manifest.txt"
            env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MCD",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_DURABLE="1")
            before=files(p);rel=str(save.relative_to(p))
        rejected=0
        def refuse(args,e,cwd,binary=None):
            nonlocal rejected
            if binary is None:binary=exe
            snapshot=files(p);r=subprocess.run([str(binary),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=35)
            assert r.returncode!=0 and b"MCD_REFUSED" in r.stdout,(r.returncode,r.stdout[-3000:]);assert files(p)==snapshot;rejected+=1
        def changed_crc(data,i):
            x=bytearray(data);x[i]^=1;x[-4:]=zlib.crc32(x[:-4]).to_bytes(4,"little");return bytes(x)
        def prelaunch_refusals():
            refuse([],base,p);refuse([ARG],base,root);refuse([ARG],env,p)
            refuse([ARG],env,root,pathlib.Path(ordinary).resolve());refuse([ARG],env,root,pathlib.Path(transient).resolve())
            for bad in ("--techcraft-cartography-table-native","--techcraft-map-app-live-craft","--techcraft-map-app-transaction"):refuse([bad],env,root)
            for k,v in {"TECHCRAFT_GERAL_LAUNCH_MODE":"MCT","TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE":"1","TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_DURABLE":"0","TECHCRAFT_GERAL_LAUNCH_ROOT":LEAF,"TEXTURAS_MINECRAFT":"on","TECHCRAFT_ECOSSISTEMA":"1","MINECRAFT_HOME":str(tmp/"fake-java")}.items():refuse([ARG],dict(env,**{k:v}),root)
            bind("0"*64);refuse([ARG],env,root);bind()
            bind(esha,"0"*64);refuse([ARG],env,root);bind()
            bind(esha,psha,"0"*64);refuse([ARG],env,root);bind()
            marker=mark.read_bytes();mark.write_bytes(b"foreign");refuse([ARG],env,root);mark.write_bytes(marker)
            prior.write_bytes(plain);refuse([ARG],env,root);prior.write_bytes(pristine)
            for bad in [pristine,plain,old,ma,a[:-1]+bytes([a[-1]^1])]+[changed_crc(a,i) for i in (6,7,24,88,152,216,220,221,222,234,236,238)]:
                save.write_bytes(bad);refuse([ARG],env,root)
            save.write_bytes(a);temp.write_bytes(b"foreign temp");refuse([ARG],env,root);assert temp.read_bytes()==b"foreign temp";temp.unlink();exact(a)
        def exact(data):assert files(p)==dict(before,**{rel:sha(data)}) and save.read_bytes()==data and prior.read_bytes()==pristine and not temp.exists()
        seq=0;b=None
        def session(fn,data,stage):
            nonlocal seq
            seq+=1;out=tmp/f"mcd-{seq}.log"
            with out.open("wb") as log:
                proc=subprocess.Popen([str(exe),ARG],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT)
                def logs():return out.read_text(errors="replace").splitlines()
                def frame(screen="Playing",pred=lambda k:True):
                    def get():
                        rows=[x for x in logs() if x.startswith("MCD_FRAME_OK ")]
                        if not rows:return None
                        k=dict(x.split("=",1) for x in rows[-1].split()[1:])
                        assert k["resident"]=="1" and int(k["drawn"])>0 and int(k["quads"])>0 and k["input_sha"]==psha and k["source"]==source
                        if k["screen"]!=screen or not pred(k):return None
                        print(rows[-1],flush=True);return k
                    return wait(proc,get)
                try:
                    first=frame(pred=lambda k:k["placed"]==k["durable"]==str(stage) and k["stock"]==str(1-stage) and k["menu"]=="0" and k["saves"]==k["receipt"]=="0")
                    assert first["ray"]==("3" if stage==0 else "4206") and first["save_sha"]==sha(data)
                    ui=mct.CapturedInput(proc.pid);exact(data);fn(proc,ui,frame,logs,first)
                except Exception:
                    print(out.read_text(errors="replace")[-60000:],flush=True);raise
                finally:stop(proc)
        def input_refused(proc,ui,logs,action,data):
            n=sum(x.startswith("MCT_INPUT_REFUSED ") for x in logs());action()
            wait(proc,lambda:sum(x.startswith("MCT_INPUT_REFUSED ") for x in logs())>n);exact(data)
        def close(proc,ui,logs,data):
            ui.close();assert proc.wait(35)==0 and any(x.startswith("MCD_NATIVE_CLOSE_OK") for x in logs());exact(data)
        def navigate_save(ui,frame):
            ui.key("Escape");frame("Paused",lambda k:k["nav"]=="0" and k["menu"]=="0")
            ui.key("s");frame("Paused",lambda k:k["nav"]=="1")
            ui.key("s");frame("Paused",lambda k:k["nav"]=="2")
            ui.key("Return")
        def no_save_miss(proc,ui,frame,logs,first):
            ui.look(-240);frame(pred=lambda k:k["ray"]=="0")
            input_refused(proc,ui,logs,ui.mouse_right,a);miss=frame(pred=lambda k:k["ray"]=="0");assert miss["stock"]=="1"
            ui.look(240)
            if os.name!="nt":
                # X11 may deliver one or two native relative events. One
                # real bounded corrective movement from measured residual
                # is permitted only in this no-save negative control.
                observed=frame(pred=lambda k:float(k["pitch"])<float(miss["pitch"])-.005)
                residual=float(observed["pitch"])-float(first["pitch"])
                gain=(float(miss["pitch"])-float(observed["pitch"]))/240
                assert min(abs(gain-.0025),abs(gain-.005))<=.00005,(gain,miss,observed)
                assert abs(float(observed["yaw"])-float(first["yaw"]))<.005
                if abs(residual)>=.005:
                    dy=round(residual/gain)
                    assert 0<abs(dy)<=240,(residual,gain,dy)
                    print(f"MCD_OS_ONE_CORRECTIVE_LOOK residual={residual:.5f} delivered_gain={gain:.5f} actual_dy={dy} no_state_injection=1",flush=True)
                    ui.look(dy)
                frame(pred=lambda k:k["ray"]=="3" and abs(float(k["pitch"])-float(first["pitch"]))<.005 and abs(float(k["yaw"])-float(first["yaw"]))<.005)
            else:
                frame(pred=lambda k:k["ray"]=="3" and abs(float(k["pitch"])-float(first["pitch"]))<.005)
            for key in ("w","q"):input_refused(proc,ui,logs,lambda key=key:ui.key(key),a)
            n=sum(x.startswith("MCD_SAVE_REFUSED ") for x in logs());navigate_save(ui,frame)
            wait(proc,lambda:sum(x.startswith("MCD_SAVE_REFUSED ") for x in logs())>n)
            frame("Paused",lambda k:k["durable"]=="0" and k["saves"]=="0" and k["receipt"]=="0");exact(a)
            ui.key("Escape");frame();close(proc,ui,logs,a)
        def stale_before_commit(proc,ui,frame,logs,first):
            ui.mouse_right();frame(pred=lambda k:k["placed"]=="1" and k["stock"]=="0" and k["receipt"]=="1" and k["durable"]=="0")
            ui.key("Escape");frame("Paused",lambda k:k["nav"]=="0")
            ui.key("s");frame("Paused",lambda k:k["nav"]=="1")
            ui.key("s");frame("Paused",lambda k:k["nav"]=="2")
            exact(a);temp.write_bytes(b"foreign before native commit");altered=files(p)
            assert proc.wait(35)!=0 and any("MCD_REFUSED" in x for x in logs());assert files(p)==altered and temp.read_bytes()==b"foreign before native commit"
            assert not any(x.startswith("MCD_SAVE_OK") for x in logs());temp.unlink();exact(a)
            print("MCD_PRECOMMIT_STALE_OK actual_native_receipt=1 selected_save=2 old_stage_a_exact=1 foreign_temp_preserved=1",flush=True)
        def commit(proc,ui,frame,logs,first):
            nonlocal b
            # Untouched authored camera: actual native right ray, no forced
            # motion or normalized pose in the durable write.
            ui.mouse_right();placed=frame(pred=lambda k:k["placed"]=="1" and k["stock"]=="0" and k["receipt"]=="1" and k["durable"]=="0" and k["ray"]=="4206")
            assert placed["mesh"]!=first["mesh"] and any(x.startswith("MCD_NATIVE_RECEIPT_OK actual_native_place=1 debit=1 prior_stage=0 mesh=1") for x in logs());exact(a)
            ui.mouse_right();frame(pred=lambda k:k["menu"]==k["menu_proven"]=="1" and k["serial"]=="1")
            ui.key("Escape");frame(pred=lambda k:k["menu"]=="0")
            navigate_save(ui,frame)
            title=frame("Title",lambda k:k["durable"]=="1" and k["saves"]=="1" and k["receipt"]=="0")
            assert any(x.startswith("MCD_SAVE_OK actual_pause_selected=2 actual_native_receipt=1 plain_exact=1 raw_private=0 stage=1 saves=1") for x in logs())
            b=save.read_bytes();assert b!=a and b[6]==1 and marked(b)==ma and b[24:88]==psha.encode() and b[88:152]==asha.encode()
            assert b[220:222]==bytes([1,0]) and int.from_bytes(b[236:238],"little")==4206 and title["save_sha"]==sha(b)
            exact(b);close(proc,ui,logs,b)
        session(commit,a,0);assert b is not None
        def cold(proc,ui,frame,logs,first):
            assert first["placed"]=="1" and first["stock"]=="0" and first["receipt"]=="0" and first["durable"]=="1"
            assert any(x.startswith("MCD_COLD_MESH_OK native_table=1 stock=0 no_placement_queue=1 no_regrant=1") for x in logs())
            ui.mouse_right();menu=frame(pred=lambda k:k["menu"]==k["menu_proven"]=="1" and k["serial"]=="1")
            w,h=map(int,menu["size"].split("x"));px=round((1-.42)*.5*w);py=round((1-.17)*.5*h)
            input_refused(proc,ui,logs,lambda:ui.click(px,py,right=False),b)
            input_refused(proc,ui,logs,lambda:ui.click(px,py,right=True),b)
            ui.key("Escape");frame(pred=lambda k:k["menu"]=="0")
            ui.mouse_right();frame(pred=lambda k:k["menu"]==k["menu_proven"]=="1" and k["serial"]=="2")
            ui.key("Escape");frame(pred=lambda k:k["menu"]=="0")
            assert sum(x.startswith("MCT_MENU_GPU_OK ") for x in logs())==2
            before_refusal=sum(x.startswith("MCD_SAVE_REFUSED ") for x in logs())
            navigate_save(ui,frame)
            wait(proc,lambda:sum(x.startswith("MCD_SAVE_REFUSED ") for x in logs())>before_refusal)
            frame("Paused",lambda k:k["durable"]=="1" and k["saves"]=="0" and k["receipt"]=="0");exact(b)
            ui.key("Escape");frame();close(proc,ui,logs,b)
        session(cold,b,1);session(cold,b,1)
        exact(b)
        positive_after=files(positive);positive_rel=str(positive_save.relative_to(positive))
        assert positive_after==dict(positive_before,**{positive_rel:sha(b)})
        negative_b=tmp/"negative-b";shutil.copytree(positive,negative_b);assert files(negative_b)==positive_after
        pub=pathlib.Path(published);pub.mkdir(exist_ok=True)
        for name,data in [("actual-a.mctd",a),("actual-b.mctd",b),("actual-a-marked.dvxl",ma),("actual-b-marked.dvxl",marked(b))]:(pub/name).write_bytes(data)
        print(f"MCD_POSITIVE_NATIVE_DURABLE_OK independent_root=1 actual_save_title=1 cold_b=2 a_sha={asha} b_sha={sha(b)}",flush=True)
        def stale(proc,ui,frame,logs,first):
            exact(b);temp.write_bytes(b"foreign live temp");altered=files(p)
            assert proc.wait(35)!=0 and any("MCD_REFUSED" in x for x in logs());assert files(p)==altered and temp.read_bytes()==b"foreign live temp";temp.unlink();exact(b)
        try:
            select_package(negative_a);exact(a);prelaunch_refusals()
            session(no_save_miss,a,0);session(stale_before_commit,a,0);exact(a)
            select_package(negative_b);exact(b);session(stale,b,1)
            for bad in [marked(b),changed_crc(b,6),changed_crc(b,88),changed_crc(b,221),changed_crc(b,236)]:
                save.write_bytes(bad);refuse([ARG],env,root)
            save.write_bytes(b);exact(b)
        finally:
            assert files(positive)==positive_after and positive_save.read_bytes()==b
        print(f"MCD_PROCESS_OK rejected={rejected} actual_native_place=1 debit=1 actual_save_title=1 cold_b=2 actual_gpu_menus=4 replay_refused=2 stale_precommit=1 stale_unchanged=1 plain_exact=1 no_raw_private=1 no_ordinary=1 a_sha={asha} b_sha={sha(b)}",flush=True)
if __name__=="__main__":
    mct.run=run
    if os.name=="nt":mct.windows_ci_display_run()
    else:run()
