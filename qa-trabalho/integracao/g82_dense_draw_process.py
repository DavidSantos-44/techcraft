"""Private dense draw profile: actual normal menu, full live redraw, scope negatives.
CI uses only procedural fallback and disposable clones of one authored image.
"""
import hashlib, os, re, shutil, subprocess, sys, time
from pathlib import Path
from vesper_native_process import start_windows_input, start_linux_input

exe=Path(sys.argv[1]).resolve()
author=Path(sys.argv[2]).resolve()
base=Path(sys.argv[3]).resolve()
assert not base.exists()
base.mkdir()
leaf="qa-dense-draw-profile"
name="TechCraft-Perf-QA.exe" if os.name=="nt" else "TechCraft-Perf-QA"
env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
env.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",
           MINECRAFT_HOME=str(base/"empty-java"),APPDATA=str(base/"empty-appdata"),JOGO_SEM_PAUSA="1")
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
original=base/"pristine"/leaf
original.parent.mkdir()
subprocess.check_call([str(author),str(original),str(exe)],env=env)
store={p.relative_to(original):sha(p) for p in original.rglob("*") if p.is_file()}
assert len(list((original/"mundos").glob("*/mundo.dvxl")))==1
assert sha(original/name)==sha(exe)
def clone(label):
    root=base/label/leaf
    root.parent.mkdir()
    shutil.copytree(original,root)
    assert {p.relative_to(root):sha(p) for p in root.rglob("*") if p.is_file()}==store
    return root
def pristine(root):
    assert all((root/p).is_file() and sha(root/p)==h for p,h in store.items())
    files=[p.relative_to(root) for p in (root/"mundos").rglob("*") if p.is_file()]
    assert set(files)=={p for p in store if p.parts[0]=="mundos"}, files
def refused(root,args,cwd=None):
    r=subprocess.run([str(root/name),*args],cwd=cwd or root,env=env,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=90)
    assert r.returncode!=0 and "DENSE_DRAW_SCOPE_REFUSED" in r.stderr,r
    assert not (root/"jogo.log").exists() and not (root/"resultado-draw.txt").exists()
    print("DENSE_DRAW_REAL_SCOPE_NEGATIVE_OK",root.parent.name)
r=clone("noargs");refused(r,[]);pristine(r)
r=clone("extra");refused(r,["--techcraft-qa-dense-draw-a","extra"]);pristine(r)
r=clone("foreign-cwd");refused(r,["--techcraft-qa-dense-draw-a"],base);pristine(r)
r=clone("bad-manifest");f=r/"qa-dense-draw-manifest.txt";f.write_text(f.read_text()+"unexpected=1\n",encoding="utf-8");refused(r,["--techcraft-qa-dense-draw-a"])
r=clone("extra-world");(r/"mundos"/"other").mkdir();refused(r,["--techcraft-qa-dense-draw-a"])

def logtext(root):
    p=root/"jogo.log"
    return p.read_text(encoding="utf-8",errors="replace") if p.exists() else ""
def teardown(log,marker):
    assert "gpu: erro nao capturado" not in log
    lines=log.splitlines()
    complete=[i for i,l in enumerate(lines) if marker in l]
    shutdown=[i for i,l in enumerate(lines) if "[INFO] encerramento normal" in l]
    losses=[(i,l) for i,l in enumerate(lines) if "gpu: device perdido" in l]
    assert len(complete)==len(shutdown)==1 and complete[0]<shutdown[0],(complete,shutdown)
    assert len(losses)<=1,losses
    if losses:
        i,l=losses[0]
        assert complete[0]<i<shutdown[0] and l.endswith("[ERRO] gpu: device perdido (Dropped): Device dropped."),losses
    print("DENSE_DRAW_TEARDOWN_ONLY_OK",marker,"dropped=",len(losses))
def wait(p,root,marker,seconds):
    for _ in range(seconds*2):
        s=logtext(root)
        if marker in s:return s
        if p.poll() is not None:raise RuntimeError(f"exited {p.returncode}, missing {marker}: {s[-6000:]}")
        time.sleep(.5)
    raise RuntimeError(f"timeout {marker}: {logtext(root)[-6000:]}")
def keys(p,what):
    if os.name=="nt":
        import ctypes
        from ctypes import wintypes
        u=ctypes.windll.user32
        u.GetForegroundWindow.restype=wintypes.HWND
        u.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
        h=u.GetForegroundWindow();pid=wintypes.DWORD();u.GetWindowThreadProcessId(h,ctypes.byref(pid))
        assert pid.value==p.pid,"game focus lost"
        if what=="F5":
            u.keybd_event(0x74,0,0,0);time.sleep(.12);u.keybd_event(0x74,0,2,0)
        else:
            u.PostMessageW.argtypes=[wintypes.HWND,wintypes.UINT,wintypes.WPARAM,wintypes.LPARAM]
            assert u.PostMessageW(h,0x0010,0,0)
    else:
        ws=subprocess.check_output(["xdotool","search","--onlyvisible","--pid",str(p.pid)],encoding="utf-8").split()
        assert ws
        subprocess.check_call(["xdotool","windowfocus","--sync",ws[-1]])
        subprocess.check_call(["xdotool","key",what if what=="F5" else "alt+F4"])
def run(label,mode,abort=False):
    root=clone(label)
    logfile=root/"stdout.txt"
    with logfile.open("wb") as out:
        p=subprocess.Popen([str(root/name),f"--techcraft-qa-dense-draw-{mode.lower()}"],cwd=root,env=env,stdout=out,stderr=subprocess.STDOUT)
        try:
            if mode=="B":
                # Unsupported B exits after Gfx negotiation, before any menu.
                for _ in range(360):
                    if p.poll() is not None or (root/"resultado-draw.txt").exists() or "primeiro frame apresentado" in logtext(root):break
                    time.sleep(.5)
                time.sleep(.5)
                if p.poll() is not None or (root/"resultado-draw.txt").exists():
                    assert p.wait(timeout=30)==0
                    r=(root/"resultado-draw.txt").read_text(encoding="utf-8")
                    assert r.startswith("DENSE_DRAW_UNSUPPORTED mode=B reason=Immediate_not_supported"),r
                    log=logtext(root)
                    caps=re.findall(r"surface formatos=.*? present=\[([^\]]*)\]",log)
                    assert caps and "Immediate" not in caps[-1],caps
                    assert "DENSE_DRAW_COLD_GEOMETRY_OK" not in log and "DENSE_DRAW_COMPLETE" not in log
                    assert "configured=Immediate" not in r
                    pristine(root)
                    teardown(log,"DENSE_DRAW_UNSUPPORTED mode=B reason=Immediate_not_supported")
                    print(r);return None
            wait(p,root,"primeiro frame apresentado",240)
            (start_windows_input if os.name=="nt" else start_linux_input)(p)
            wait(p,root,"DENSE_DRAW_COLD_GEOMETRY_OK",180)
            if abort:
                keys(p,"F5")
                wait(p,root,"DENSE_DRAW_SAVE_REFUSED pristine=1",90)
                keys(p,"close")
                assert p.wait(timeout=90)==0
                assert "DENSE_DRAW_EARLY_CLOSE_NO_SAVE" in logtext(root)
                assert not (root/"resultado-draw.txt").exists()
                pristine(root)
                print("DENSE_DRAW_ACTUAL_SAVE_CLOSE_REFUSED_OK")
                return None
            assert p.wait(timeout=1500)==0,logtext(root)[-8000:]
            log=logtext(root)
            # Preserve actual existing log and completed report before any assertion.
            print("DENSE_DRAW_DEBUG_LOG_BEGIN",label,flush=True);print(log,flush=True)
            if (root/"resultado-draw.txt").exists():print((root/"resultado-draw.txt").read_text(encoding="utf-8"),flush=True)
            print("DENSE_DRAW_DEBUG_LOG_END",label,flush=True)
            checkpoint=next(x.split("DENSE_DRAW_COLD_GEOMETRY_OK ",1)[1] for x in log.splitlines() if "DENSE_DRAW_COLD_GEOMETRY_OK " in x)
            report=(root/"resultado-draw.txt").read_text(encoding="utf-8")
            first=report.splitlines()[0]
            assert first.startswith(f"DENSE_DRAW_COMPLETE mode={mode} samples=600 warmup=180 actual_redraw=1 native_wolves=40 "),first
            assert "fixed_quality=Bonito/r6/sombra1280" in first
            if mode=="B":assert "present_config=Immediate " in first,first
            if mode=="A":assert "present_config=Immediate " not in first,first
            a,b=map(int,re.search(r"first_tick=(\d+) last_tick=(\d+)",first).groups())
            assert b>a
            metrics={x.split()[0]:x for x in report.splitlines()[2:]}
            for key in ("frame","update","stream","hud","entities","scene","draw","upload","acquire","encode","submit","present","world_chunks","world_sections","world_quads","shadow_quads","entity_vertices","hud_vertices","weather_intensity"):
                assert key in metrics,key
            assert float(re.search(r"min=(\S+)",metrics["entity_vertices"]).group(1))>0
            assert float(re.search(r"min=(\S+)",metrics["hud_vertices"]).group(1))>0
            pristine(root)
            teardown(log,f"DENSE_DRAW_COMPLETE mode={mode} samples=600 warmup=180")
            print("DENSE_DRAW_ACTUAL_CHECKPOINT",mode,checkpoint)
            print(report)
            return checkpoint,first,metrics
        except BaseException:
            print("DENSE_DRAW_FAILED_LOG_BEGIN",label,flush=True)
            print(logtext(root),flush=True)
            if (root/"resultado-draw.txt").exists():print((root/"resultado-draw.txt").read_text(encoding="utf-8"),flush=True)
            print("DENSE_DRAW_FAILED_LOG_END",label,flush=True)
            raise
        finally:
            if p.poll() is None:
                p.terminate()
                try:p.wait(timeout=15)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            if p.returncode and logfile.exists():print(logfile.read_text(encoding="utf-8",errors="replace")[-6000:])
            if p.returncode and (root/"jogo.log").exists():print(logtext(root)[-6000:])

run("readonly-early","A",True)
a=run("A","A")
b=run("B","B")
assert a is not None
if b is not None:
    assert a[0]==b[0],(a[0],b[0])
    # Ordinary running animation/clock can differ. Exact initial geometry
    # and terrain/viewport/quality must match; never claim live pixels equal.
    # Immutable starting image, actual viewport, camera and quality must
    # match exactly. The live ordinary simulation is deliberately not frozen.
    ident=lambda x:re.search(r"size=.*? pitch=\S+",x).group(0)
    assert ident(a[1])==ident(b[1]),(a[1],b[1])
    value=lambda x,field:re.search(rf"{field}=(\S+)",x).group(1)
    for field in ("world_sha","settings_sha","asset_identity","fixed_quality"):
        assert value(a[1],field)==value(b[1],field),(field,a[1],b[1])
    assert value(a[1],"asset_identity")!="local_unverified"
    measures=("world_chunks","world_sections","world_quads","shadow_quads","entity_vertices","hud_vertices","weather_intensity")
    for k in measures:
        assert k+"_digest" in a[2] and k+"_digest" in b[2],k
        assert re.fullmatch(r".*_digest sha256=[0-9a-f]{64}",a[2][k+"_digest"])
        assert re.fullmatch(r".*_digest sha256=[0-9a-f]{64}",b[2][k+"_digest"])
    different=[k for k in measures if a[2][k]!=b[2][k] or a[2][k+"_digest"]!=b[2][k+"_digest"]]
    for field in ("weather","day","chunks","sections","quads","first_tick","last_tick"):
        if value(a[1],field)!=value(b[1],field):different.append(field)
    elapsed=lambda x:int(value(x,"last_tick"))-int(value(x,"first_tick"))
    if elapsed(a[1])!=elapsed(b[1]):different.append("elapsed_native_ticks")
    if different:
        print("DENSE_DRAW_ACTUAL_AB_NONCOMPARABLE initial_geometry_equal=1 immutable_identity_equal=1 different_live_fields="+",".join(different)+" no_live_pixel_claim=1 no_gain_claim=1")
    else:
        print("DENSE_DRAW_ACTUAL_AB_COMPARABLE initial_geometry_equal=1 immutable_identity_equal=1 live_distribution_equal=1 no_live_pixel_claim=1 no_gain_claim=1")
else:print("DENSE_DRAW_ACTUAL_A_ONLY_OK B_unsupported=1")
assert {p.relative_to(original):sha(p) for p in original.rglob("*") if p.is_file()}==store
print("DENSE_DRAW_REAL_APP_ALL_OK pristine=1 actual_normal_menu=1 no_acer_claim=1")
