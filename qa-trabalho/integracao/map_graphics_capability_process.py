#!/usr/bin/env python3
"""Real process isolation proof; no packages or user paths. All files under temp."""
import hashlib, os, pathlib, shutil, subprocess, sys, tempfile, time
sha=lambda b:hashlib.sha256(b).hexdigest()
def files(root):
    return {str(p.relative_to(root)):sha(p.read_bytes()) for p in root.rglob("*") if p.is_file()}
def wait(proc, test, secs=150):
    deadline=time.monotonic()+secs
    while time.monotonic()<deadline:
        if test(): return
        if proc.poll() is not None: break
        time.sleep(.2)
    raise AssertionError(f"first-frame evidence missing, rc={proc.poll()}")
def stop(p):
    if p.poll() is None:
        p.terminate()
        try:p.wait(10)
        except subprocess.TimeoutExpired:p.kill();p.wait()
def run():
    normal,graphics,fixture,old,source=map(str,sys.argv[1:])
    assert len(source)==40
    with tempfile.TemporaryDirectory(prefix="tc-map-graphics-") as d:
        tmp=pathlib.Path(d).resolve()
        n=tmp/"normal";n.mkdir()
        p=tmp/"companion";p.mkdir()
        name="TechCraft.exe" if os.name=="nt" else "TechCraft"
        ordinary=n/name;exe=p/name
        shutil.copy2(normal,ordinary);shutil.copy2(graphics,exe)
        for x in [n,p]:(x/"atualizador.txt").write_bytes(b"off\n")
        root=p/"qa-map-graphics";room=root/"mundos"/"qa-map-graphics";room.mkdir(parents=True)
        save=room/"mundo.dvxl";original=pathlib.Path(fixture).read_bytes();old_bytes=pathlib.Path(old).read_bytes()
        assert original.startswith(b"DVXL") and old_bytes.startswith(b"DVXL") and original!=old_bytes
        mark=room/"qa-map-graphics-room.txt";mark.write_bytes(b"TECHCRAFT MAP GRAPHICS PREFLIGHT ROOM 1\nseed=815425\nno map runtime\n")
        rmark=root/"qa-map-graphics-root.txt";manifest=p/"map-graphics-manifest.txt"
        exesha=sha(exe.read_bytes())
        def bind(data, exe_hash=exesha):
            save.write_bytes(data);s=sha(data)
            manifest.write_bytes(f"TECHCRAFT MAP GRAPHICS MANIFEST 1\nsource={source}\nexe_sha256={exe_hash}\nnative_sha256={s}\nseed=815425\nupdater=off\n".encode())
            rmark.write_bytes(f"TECHCRAFT MAP GRAPHICS ROOT 1\nmode=MG\nsource={source}\nexe_sha256={exe_hash}\nnative_sha256={s}\nrelative=qa-map-graphics\n".encode())
        bind(original)
        base={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_") and k not in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","MINECRAFT_HOME"]}
        base.update({"TECHCRAFT_UPDATE_URL":"off","TEXTURAS_MINECRAFT":"off","DADOS_MINECRAFT":"off","SONS_MINECRAFT":"off","JOGO_SEM_PAUSA":"1","MINECRAFT_HOME":str(tmp/"missing-java")})
        if os.name!="nt":
            xdg=tmp/"xdg";xdg.mkdir(mode=0o700);base["XDG_RUNTIME_DIR"]=str(xdg)
        mg=dict(base,TECHCRAFT_GERAL_LAUNCH_MODE="MG",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_MAP_GRAPHICS="1")
        arg="--techcraft-map-graphics"
        def refused(bin,args,env,cwd):
            before=files(tmp)
            r=subprocess.run([str(bin),*args],cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=30)
            assert r.returncode!=0 and b"MAP_GRAPHICS_REFUSED" in r.stdout,(r.returncode,r.stdout[-2000:])
            assert files(tmp)==before,"refusal changed files"
        refused(exe,[],base,p)
        refused(exe,[arg],base,p)
        refused(ordinary,[arg],mg,root)
        refused(exe,[arg],dict(mg,TECHCRAFT_GERAL_LAUNCH_MODE="T"),root)
        refused(exe,[arg],dict(mg,TECHCRAFT_QA_MAP_GRAPHICS="0"),root)
        refused(exe,[arg],dict(mg,TECHCRAFT_QA_PHANTOM_ROOT=str(root)),root)
        refused(exe,[arg],dict(mg,TECHCRAFT_GERAL_LAUNCH_ROOT="qa-map-graphics"),root)
        refused(exe,[arg],mg,p)
        refused(exe,[arg],dict(mg,TECHCRAFT_UPDATE_URL="enabled"),root)
        refused(exe,[arg],dict(mg,TEXTURAS_MINECRAFT="on"),root)
        bind(original,"0"*64);refused(exe,[arg],mg,root);bind(original)
        bind(old_bytes);refused(exe,[arg],mg,root);bind(original)
        damaged=original[:-1]+bytes([original[-1]^1]);bind(damaged);refused(exe,[arg],mg,root);bind(original)
        mark.write_bytes(b"wrong");refused(exe,[arg],mg,root);mark.write_bytes(b"TECHCRAFT MAP GRAPHICS PREFLIGHT ROOM 1\nseed=815425\nno map runtime\n")
        extra=root/"qa-map2-persist-root.txt";extra.write_bytes(b"TECHCRAFT MCQ2 APP DISPOSABLE ROOT 1\n");refused(exe,[arg],mg,root);extra.unlink()
        oldroot=p/"qa-map2-persist";oldroot.mkdir()
        refused(exe,[arg],dict(mg,TECHCRAFT_GERAL_LAUNCH_ROOT=str(oldroot)),oldroot)
        oldroot.rmdir()
        # Real authorized window, only presentation; no gameplay or map UI.
        before=files(p);out=tmp/"graphics-output.txt"
        with out.open("wb") as f:
            proc=subprocess.Popen([str(exe),arg],cwd=root,env=mg,stdout=f,stderr=subprocess.STDOUT)
            try:
                wait(proc,lambda:b"MAP_GRAPHICS_FIRST_FRAME_OK " in out.read_bytes())
                assert proc.poll() is None
            except Exception:
                print("MG STARTUP STDOUT:",out.read_text(errors="replace")[-15000:],flush=True)
                raise
            finally:stop(proc)
        result=out.read_text(errors="replace")
        print(result)
        assert "MAP_GRAPHICS_HUD_PROJECTION_OK typed_slots=12 hit_edges=48 source_pixels=49152 clone_pixels=16384 lock_pixels=16384 zoom_blank=16384 invalid_blank=16384 unknown_refused=1 store_rows=2 no_preview_alloc=1 no_mutation=1 actual_input=0" in result
        assert "MAP_GRAPHICS_HUD_READBACK_OK pixels=614400 bytes=2457600 shared_canvas=1 synthetic=1 state_write=0 map_alloc_on_draw=0 input_commit=0 full_client_ui=0" in result
        assert "MAP_GRAPHICS_HUD_VISIBLE_OK synthetic=1 actual_surface=1 input_commit=0 live_native_saved_map=0" in result
        assert "runtime_map_registry=0 app_input=0 map_ui=0 save_write=0" in result
        assert f"native_sha={sha(original)} source={source}" in result
        assert files(p)==before
        # Actual no-args normal binary does still enter its real window.
        out=tmp/"ordinary-output.txt"
        with out.open("wb") as f:
            proc=subprocess.Popen([str(ordinary)],cwd=n,env=base,stdout=f,stderr=subprocess.STDOUT)
            try:
                log=n/"jogo.log"
                wait(proc,lambda:log.exists() and b"primeiro frame apresentado" in log.read_bytes())
                assert proc.poll() is None
            except Exception:
                print("ORDINARY STARTUP STDOUT:",out.read_text(errors="replace")[-15000:],flush=True)
                print("ORDINARY STARTUP LOG:",log.read_text(errors="replace")[-15000:] if log.exists() else "<absent>",flush=True)
                raise
            finally:stop(proc)
        assert not (n/"mundos"/"qa-map-graphics").exists()
        print("MAP_GRAPHICS_NORMAL_NOARGS_OK actual_first_frame=1 ordinary_scope=1")
        print("MAP_GRAPHICS_PROCESS_OK rejected=16 ordinary_noargs=1 actual_present=1 exact_fixture=1 previous_scope_refused=1 no_writes=1 map_ui=0")
if __name__=="__main__":run()
