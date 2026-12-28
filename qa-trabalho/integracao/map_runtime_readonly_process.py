#!/usr/bin/env python3
"""MGR native saved MapId genuine process and cold lease proof; disposable only."""
import hashlib, os, pathlib, shutil, subprocess, sys, tempfile, time
sha=lambda b:hashlib.sha256(b).hexdigest()
def files(root):
    return {str(p.relative_to(root)):sha(p.read_bytes()) for p in root.rglob("*") if p.is_file()}
def wait(p,pred,seconds=150):
    until=time.monotonic()+seconds
    while time.monotonic()<until:
        if pred():return
        if p.poll() is not None:break
        time.sleep(.15)
    raise AssertionError(f"missing MGR presentation, rc={p.poll()}")
def stop(p):
    if p.poll() is None:
        p.terminate()
        try:p.wait(10)
        except subprocess.TimeoutExpired:p.kill();p.wait()
def run():
    normal,mg,exe_path,native,outer,stripped,old_outer,old_mg,source=sys.argv[1:]
    assert len(source)==40
    native,outer,stripped,old_outer,old_mg=[pathlib.Path(x).read_bytes() for x in [native,outer,stripped,old_outer,old_mg]]
    assert native.startswith(b"DVXL") and outer.startswith(b"MCQ2") and stripped[:8]==b"DVXLMQO2"
    assert old_outer.startswith(b"MCQ2") and old_outer!=outer and old_mg.startswith(b"DVXL")
    with tempfile.TemporaryDirectory(prefix="tc-mgr-") as d:
        tmp=pathlib.Path(d).resolve();p=tmp/"runtime";p.mkdir()
        n=tmp/"normal";n.mkdir();g=tmp/"old-mg";g.mkdir()
        name="TechCraft.exe" if os.name=="nt" else "TechCraft"
        exe=p/name;ordinary=n/name;mgexe=g/name
        for a,b in [(exe_path,exe),(normal,ordinary),(mg,mgexe)]:shutil.copy2(a,b)
        for a in [p,n,g]:(a/"atualizador.txt").write_bytes(b"off\n")
        root=p/"qa-map-runtime";room=root/"mundos"/"qa-map-runtime";room.mkdir(parents=True)
        save=room/"mundo.dvxl";save.write_bytes(outer)
        room_mark=room/"qa-map-runtime-room.txt";room_mark.write_bytes(b"TECHCRAFT MAP RUNTIME ROOM 1\nseed=815426\nread-only native map carrier\n")
        root_mark=root/"qa-map-runtime-root.txt";manifest=p/"map-runtime-manifest.txt";esha=sha(exe.read_bytes())
        def bind(hash=esha):
            manifest.write_bytes(f"TECHCRAFT MAP RUNTIME MANIFEST 1\nsource={source}\nexe_sha256={hash}\nseed=815426\nupdater=off\n".encode())
            root_mark.write_bytes(f"TECHCRAFT MAP RUNTIME ROOT 1\nmode=MGR\nsource={source}\nexe_sha256={hash}\nseed=815426\nrelative=qa-map-runtime\n".encode())
        bind()
        base={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update({"TECHCRAFT_UPDATE_URL":"off","TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off","SONS_MINECRAFT":"off","JOGO_SEM_PAUSA":"1","MINECRAFT_HOME":str(tmp/"missing-java")})
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        env=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MGR",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_MAP_RUNTIME="1")
        arg="--techcraft-map-runtime"
        def refused(bin,args,e,cwd):
            before=files(tmp)
            r=subprocess.run([str(bin),*args],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
            assert r.returncode!=0 and b"MGR_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(tmp)==before,"MGR refusal wrote files"
        refused(exe,[],base,p)
        refused(exe,[arg],base,p)
        refused(ordinary,[arg],env,root)
        refused(mgexe,[arg],env,root)
        refused(exe,["--techcraft-map-graphics"],env,root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_MODE="MG"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_GRAPHICS="1"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_QA_MAP_RUNTIME="0"),root)
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT="qa-map-runtime"),root)
        refused(exe,[arg],env,p)
        refused(exe,[arg],dict(env,TEXTURAS_MINECRAFT="on"),root)
        bind("0"*64);refused(exe,[arg],env,root);bind()
        for foreign in [native,stripped,old_outer,old_mg,outer[:-1]+bytes([outer[-1]^1])]:
            save.write_bytes(foreign);refused(exe,[arg],env,root)
        save.write_bytes(outer)
        room_mark.write_bytes(b"wrong");refused(exe,[arg],env,root);room_mark.write_bytes(b"TECHCRAFT MAP RUNTIME ROOM 1\nseed=815426\nread-only native map carrier\n")
        extra=root/"qa-map-graphics-root.txt";extra.write_bytes(b"old");refused(exe,[arg],env,root);extra.unlink()
        oldroot=p/"qa-map-graphics";oldroot.mkdir()
        refused(exe,[arg],dict(env,TECHCRAFT_GERAL_LAUNCH_ROOT=str(oldroot)),oldroot);oldroot.rmdir()
        # Exactly same real saved source across cold process reopen.
        before=files(p);witness=[]
        for idx in range(2):
            out=tmp/f"mgr-cold-{idx}.txt"
            with out.open("wb") as f:
                proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
                try:
                    wait(proc,lambda:b"MGR_NATIVE_MAP_VISIBLE_OK " in out.read_bytes())
                    assert proc.poll() is None
                except Exception:
                    print(out.read_text(errors="replace")[-15000:],flush=True);raise
                finally:stop(proc)
            text=out.read_text(errors="replace")
            print(text)
            rows=[line for line in text.splitlines() if line.startswith("MGR_NATIVE_MAP_READBACK_OK ")]
            assert len(rows)==1 and "native_id=0 item=65000 count=1 pixels=16384 bytes=65536" in rows[0]
            assert "actual_saved_map=1 synthetic_draw=0 map_alloc_on_draw=0" in rows[0]
            assert f"save_sha={sha(outer)} source={source} input_commit=0 save_write=0 full_app=0" in text
            witness.append(rows[0]);assert files(p)==before
        assert witness[0]==witness[1]
        # Real live process lease recheck: the harness externally changes
        # this disposable file after first presentation. Next redraw refuses.
        out=tmp/"mgr-stale.txt"
        with out.open("wb") as f:
            proc=subprocess.Popen([str(exe),arg],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT)
            try:
                wait(proc,lambda:b"MGR_NATIVE_MAP_VISIBLE_OK " in out.read_bytes())
                save.write_bytes(old_outer)
                rc=proc.wait(20)
                assert rc!=0 and b"MGR_STALE_BEFORE_DRAW" in out.read_bytes(),out.read_bytes()[-2000:]
                assert save.read_bytes()==old_outer
                assert sum(l.startswith(b"MGR_NATIVE_MAP_VISIBLE_OK ") for l in out.read_bytes().splitlines())==1
            except Exception:
                print(out.read_text(errors="replace")[-15000:],flush=True);raise
            finally:stop(proc);save.write_bytes(outer)
        assert files(p)==before
        print("MGR_PROCESS_OK rejected=20 cold_native_map=2 actual_present=2 stale_before_draw=1 old_scope_refused=1 raw_bootstrap_refused=1 no_writes=1 full_app=0")
if __name__=="__main__":run()
