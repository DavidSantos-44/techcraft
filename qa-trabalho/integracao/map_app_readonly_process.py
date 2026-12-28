#!/usr/bin/env python3
"""Actual App/Gfx read-only MGA process, exact native MGR import only."""
import hashlib,os,pathlib,shutil,subprocess,sys,tempfile,time
EXPECTED="89e4f81f81943b9bda35d3b305241445b73e7a98385f752cd1f8721daed9ac27"
RGBA="9cf5fc750fd2589872f99f9ca82a343e355033f8735b0834f6ef7641dd798acb"
STORE="bd162fd9f029bb23244382601e4b284dd5a7b62036d1bbd2cd939e4d1e4d5e78"
sha=lambda b:hashlib.sha256(b).hexdigest()
def files(root):return {str(p.relative_to(root)):sha(p.read_bytes()) for p in root.rglob("*") if p.is_file()}
def wait(p,pred,seconds=180):
    until=time.monotonic()+seconds
    while time.monotonic()<until:
        if pred():return
        if p.poll() is not None:break
        time.sleep(.15)
    raise AssertionError(f"missing actual App presentation, rc={p.poll()}")
def stop(p):
    if p.poll() is None:
        p.terminate()
        try:p.wait(10)
        except subprocess.TimeoutExpired:p.kill();p.wait()
def run():
    normal,mg,mgr,mga,outer,native,stripped,old_outer,source=sys.argv[1:]
    outer,native,stripped,old_outer=[pathlib.Path(x).read_bytes() for x in [outer,native,stripped,old_outer]]
    assert sha(outer)==EXPECTED and outer.startswith(b"MCQ2") and old_outer!=outer
    with tempfile.TemporaryDirectory(prefix="tc-mga-") as d:
        tmp=pathlib.Path(d).resolve();name="TechCraft.exe" if os.name=="nt" else "TechCraft"
        dirs=[tmp/x for x in ["ordinary","mg","mgr","mga"]]
        bins=[]
        for path,exe in zip(dirs,[normal,mg,mgr,mga]):
            path.mkdir();dest=path/name;shutil.copy2(exe,dest);(path/"atualizador.txt").write_bytes(b"off\n");bins.append(dest)
        ordinary,mgexe,mgrexe,exe=bins;p=dirs[3]
        root=p/"qa-map-app-readonly";room=root/"mundos"/"qa-map-app-readonly";room.mkdir(parents=True)
        save=room/"mundo.dvxl";save.write_bytes(outer)
        room_mark=room/"qa-map-app-readonly-room.txt";rbytes=b"TECHCRAFT MAP APP READONLY ROOM 1\nseed=815426\nexact MGR import\n";room_mark.write_bytes(rbytes)
        rmark=root/"qa-map-app-readonly-root.txt";manifest=p/"map-app-readonly-manifest.txt";esha=sha(exe.read_bytes())
        def bind(hash=esha,imp=EXPECTED):
            manifest.write_bytes(f"TECHCRAFT MAP APP READONLY MANIFEST 1\nsource={source}\nexe_sha256={hash}\nimport_sha256={imp}\nseed=815426\nupdater=off\n".encode())
            rmark.write_bytes(f"TECHCRAFT MAP APP READONLY ROOT 1\nmode=MGA\nsource={source}\nexe_sha256={hash}\nimport_sha256={imp}\nseed=815426\nrelative=qa-map-app-readonly\n".encode())
        bind()
        base={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update({"TECHCRAFT_UPDATE_URL":"off","TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off","SONS_MINECRAFT":"off","JOGO_SEM_PAUSA":"1","MINECRAFT_HOME":str(tmp/"missing-java")})
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MGA",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_MAP_APP_READONLY="1")
        arg="--techcraft-map-app-readonly"
        def refused(bin,args,e,cwd):
            before=files(tmp)
            r=subprocess.run([str(bin),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
            assert r.returncode!=0 and b"MGA_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(tmp)==before,"MGA refusal wrote files"
        refused(exe,[],base,p)
        refused(exe,[arg],base,p)
        for old in [ordinary,mgexe,mgrexe]:refused(old,[arg],env,root)
        refused(exe,["--techcraft-map-runtime"],env,root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_MODE="MGR"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_RUNTIME="1"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_APP_READONLY="0"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT="qa-map-app-readonly"),root)
        refused(exe,[arg],env,p)
        refused(exe,[arg],dict(env,TEXTURAS_MINECRAFT="on"),root)
        bind("0"*64);refused(exe,[arg],env,root);bind()
        for foreign in [native,stripped,old_outer,outer[:-1]+bytes([outer[-1]^1])]:
            save.write_bytes(foreign);refused(exe,[arg],env,root)
        save.write_bytes(outer)
        bind(esha,"0"*64);refused(exe,[arg],env,root);bind()
        room_mark.write_bytes(b"wrong");refused(exe,[arg],env,root);room_mark.write_bytes(rbytes)
        oldroot=p/"qa-map-runtime";oldroot.mkdir()
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT=str(oldroot)),oldroot);oldroot.rmdir()
        # Same actual imported native source, two real App/Gfx cold processes.
        before=files(p);evidence=[]
        for i in range(2):
            out=tmp/f"mga-cold-{i}.txt"
            with out.open("wb") as f:
                proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
                try:
                    wait(proc,lambda:b"MGA_ACTUAL_APP_VISIBLE_OK " in out.read_bytes())
                    assert proc.poll() is None
                except Exception:
                    print(out.read_text(errors="replace")[-25000:],flush=True);raise
                finally:stop(proc)
            text=out.read_text(errors="replace")
            lines=[line for line in text.splitlines() if line.startswith("MGA_ACTUAL_APP_VISIBLE_OK ")]
            assert len(lines)==1;line=lines[0];print(line)
            assert "native_id=0 item=65000 slot=0 chunks=1" in line and "panel_pixels=16384" in line
            assert f"rgba_sha={RGBA} store_sha={STORE} save_sha={EXPECTED} source={source}" in line
            assert "actual_surface_copy=1 state_exact=1 empty_companions=2 workers=0 inflight=0 submissions=0 input_commit=0 save_write=0 ordinary_handlers=0 full_game=0" in line
            kv=dict(v.split("=",1) for v in line.split()[1:]);assert int(kv["quads"])>0 and int(kv["slot_pixels"])>0
            evidence.append(line);assert files(p)==before
        assert evidence[0]==evidence[1]
        out=tmp/"mga-stale.txt"
        with out.open("wb") as f:
            proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
            try:
                wait(proc,lambda:b"MGA_ACTUAL_APP_VISIBLE_OK " in out.read_bytes())
                save.write_bytes(old_outer)
                rc=proc.wait(20)
                assert rc!=0 and b"MGA_STALE_OR_NATIVE_STATE" in out.read_bytes(),out.read_bytes()[-2000:]
                assert save.read_bytes()==old_outer
                assert sum(l.startswith(b"MGA_ACTUAL_APP_VISIBLE_OK ") for l in out.read_bytes().splitlines())==1
            except Exception:
                print(out.read_text(errors="replace")[-25000:],flush=True);raise
            finally:stop(proc);save.write_bytes(outer)
        assert files(p)==before
        print("MGA_PROCESS_OK rejected=20 cold_actual_app=2 surface_copy=2 stale_before_draw=1 exact_import=1 no_workers=1 no_writes=1 full_game=0")
if __name__=="__main__":run()
