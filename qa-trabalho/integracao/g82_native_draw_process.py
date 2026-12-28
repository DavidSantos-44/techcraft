"""Two actual graphical admission gates for G82 native fallbacks.
All stages and synthetic sheets authored in CI; no user saves or external assets.
"""
import os, re, shutil, struct, subprocess, sys, time, zipfile, zlib, hashlib, json
from pathlib import Path
from disposable_stage_cleanup import owned_stage_dir
from vesper_native_process import start_windows_input,start_linux_input
repo=Path(__file__).resolve().parents[2]
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(cmd,cwd=None,env=None,want=None):
    p=subprocess.run([str(x) for x in cmd],cwd=cwd,env=env,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout,p.stderr,flush=True);assert p.returncode==0
    if want:assert want in p.stdout+p.stderr,want
def clean(root):
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper()!="TEXTURAS_MINECRAFT"}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"),G82_NATIVE_DRAW_PROOF="1")
    (root/"empty-java").mkdir(exist_ok=True);(root/"empty-appdata").mkdir(exist_ok=True)
    return env
def png(w,h,index,alpha=False):
    def section(kind,b):
        return struct.pack(">I",len(b))+kind+b+struct.pack(">I",zlib.crc32(kind+b)&0xffffffff)
    rows=[]
    for y in range(h):
        row=bytearray([0])
        for x in range(w):
            # High frequency authored fixture: native64 drop pages differ
            # from the nearest/averaged 16x16 hand sprite.
            row.extend(((index*37+x*13+y*3)%256,(index*73+x*5+y*11)%256,
                        (index*17+x*7+y*19)%256,0 if alpha and (x+y)%4!=0 else 255))
        rows.append(bytes(row))
    return b"\x89PNG\r\n\x1a\n"+section(b"IHDR",struct.pack(">IIBBBBB",w,h,8,6,0,0,0))+section(b"IDAT",zlib.compress(b"".join(rows)))+section(b"IEND",b"")
def fixture(path):
    rust=(repo/"jogo/src/texpack.rs").read_text(encoding="utf-8").split("const DROP_ITEM_ASSETS:",1)[1].split("\n};",1)[0]
    paths=list(dict.fromkeys(re.findall(r'"([^"\n]+/[^"\n]+)"',rust)))
    assert len(paths)>=40
    pixels={name:(64,64,False) for name in paths}
    for name in ["block/stone","block/dirt","block/grass_block_top","block/mycelium_top","block/mycelium_side","block/grass_block_snow","item/potion_overlay","item/tipped_arrow_head","item/spawn_egg_overlay"]:
        pixels[name]=(64,64,False)
    for name in ["item/tipped_arrow_base","item/lingering_potion","item/spawn_egg"]:
        pixels[name]=(64,64,True)
    for name in ["parrot_red_blue","parrot_blue","parrot_green","parrot_yellow_blue","parrot_grey"]:
        pixels["entity/parrot/"+name]=(64,64,False)
    pixels["entity/cat/ocelot"]=(64,32,False)
    for name in ["brown","white","black","white_splotched","gold","salt"]:
        pixels["entity/rabbit/"+name]=(64,32,False)
    pixels["models/armor/iron_layer_1"]=(64,32,False)
    with zipfile.ZipFile(path,"x",zipfile.ZIP_DEFLATED) as z:
        for i,(name,(w,h,a)) in enumerate(pixels.items()):
            z.writestr("assets/minecraft/textures/"+name+".png",png(w,h,i+1,a))
    print(f"FEEDBACK_STRESS_AUTHORED_PACK_OK optional_paths={len(paths)} sheets={len(pixels)} no_external_art=1")

def first_row(root,slug):
    rows=list((root/"mundos").glob("*/mundo.dvxl"));assert rows
    target=[p for p in rows if p.parent.name==slug];assert len(target)==1,(slug,rows)
    now=int(time.time())
    for i,p in enumerate(rows):os.utime(p,(now-40-i,now-40-i))
    os.utime(target[0],(now,now));return target[0]
def gui(exe,root,env,marker,move=False):
    log=root/"jogo.log"
    if log.exists():log.unlink()
    with (root/"g82-gfx.stdout").open("wb") as out:
        p=subprocess.Popen([str(exe)],cwd=root,env=env,stdout=out,stderr=subprocess.STDOUT)
        def text():return log.read_text(encoding="utf-8",errors="replace") if log.exists() else ""
        def wait(m,sec):
            for _ in range(sec*2):
                if m in text():return
                if p.poll() is not None:raise RuntimeError(f"normal game exited {p.returncode}: {text()[-7000:]}")
                time.sleep(.5)
            raise RuntimeError(f"missing {m}: {text()[-7000:]}")
        try:
            wait("primeiro frame apresentado",180)
            if os.name=="nt":start_windows_input(p)
            else:start_linux_input(p)
            if move:
                wait("G82_TRAP_NATIVE_ARMED_REAL_ROW_OK",120)
                time.sleep(1)
                if os.name=="nt":
                    import ctypes
                    from ctypes import wintypes
                    u=ctypes.windll.user32;u.GetForegroundWindow.restype=wintypes.HWND
                    active=u.GetForegroundWindow();pid=wintypes.DWORD();u.GetWindowThreadProcessId(active,ctypes.byref(pid))
                    assert pid.value==p.pid
                    # Native physical W scan; slower software rendering advances a clamped simulation step.
                    # Hold until the real mounted+gear surface witness or bounded wall deadline, never force a tick.
                    scan=u.MapVirtualKeyW(87,0);assert scan!=0
                    u.keybd_event(87,scan,0,0)
                    try:
                        time.sleep(.2);assert u.GetAsyncKeyState(87)&0x8000
                        deadline=time.monotonic()+60
                        while marker not in text() and time.monotonic()<deadline:
                            assert u.GetForegroundWindow()==active
                            if p.poll() is not None:raise RuntimeError("game exited during actual W approach")
                            time.sleep(.25)
                    finally:u.keybd_event(87,scan,2,0)
                    print("G82_TRAP_REAL_W_RELEASED",flush=True)
                else:
                    windows=subprocess.check_output(["xdotool","search","--onlyvisible","--pid",str(p.pid)],encoding="utf-8").split();assert windows
                    subprocess.check_call(["xdotool","windowfocus","--sync",windows[-1]])
                    subprocess.check_call(["xdotool","keydown","w"]);time.sleep(3.0);subprocess.check_call(["xdotool","keyup","w"])
            wait(marker,120);s=text();print(s,flush=True)
            assert "gpu: erro nao capturado" not in s and "gpu: device perdido" not in s
            return s
        finally:
            if p.poll() is None:
                p.terminate()
                try:p.wait(timeout=15)
                except subprocess.TimeoutExpired:p.kill();p.wait()
def fenda(binary,stage_bat,stage_mite,recovery):
    with owned_stage_dir(prefix="g82-fenda-") as tmp:
        p=Path(tmp).resolve();exe=p/binary.name;shutil.copy2(binary,exe);rec=p/("recovery-"+recovery.name);shutil.copy2(recovery,rec)
        assert digest(exe)!=digest(rec)
        root=p/"qa-end-nativo";mite=p/"mite-stage";expiry=p/"mite-expiry"
        run([stage_bat,root]);run([stage_mite,mite],want="life_ticks=0");run([stage_mite,expiry,"--proof-expiry"],want="life_ticks=2398")
        shutil.copytree(mite/"mundos"/"qa-endermite-nativo",root/"mundos"/"qa-endermite-nativo")
        shutil.copy2(mite/"qa-endermite-root.txt",root/"qa-endermite-root.txt")
        source=os.environ["GITHUB_SHA"];assert len(source)==40
        manifest={"tipo":"previa-geral-46","fonte":source,"sha256":digest(exe),"sha256_recovery":digest(rec),"qa_focus_only":True,"qa_bat_native":True,"qa_endermite_native":True,"qa_focus_llama":False,"atualizador":"off","mundos":3}
        (p/"previa-manifesto.json").write_text(json.dumps(manifest),encoding="utf-8")
        (root/"techcraft-geral-root.txt").write_bytes(f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-46\nsource={source}\nexe_sha256={digest(exe)}\nrelative=qa-end-nativo".encode())
        (root/"atualizador.txt").write_bytes(b"off")
        jar=p/"authored-qa.jar";bad=p/"missing-endermite.jar"
        for path,full in [(jar,True),(bad,False)]:
            with zipfile.ZipFile(path,"x",zipfile.ZIP_DEFLATED) as z:
                z.writestr("assets/minecraft/textures/entity/bat.png",png(64,64,1))
                if full:z.writestr("assets/minecraft/textures/entity/endermite.png",png(64,32,2))
        target=first_row(root,"qa-endermite-nativo");bat=root/"mundos"/"qa-morcego-nativo"/"mundo.dvxl";before=(digest(target),digest(bat))
        env=clean(p);env.update(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
            TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1",
            TECHCRAFT_JAVA_REF=str(jar),TEXTURAS_MINECRAFT="off")
        run([exe,"--techcraft-launch-root-check"],cwd=root,env=env)
        gui(exe,root,env,"G82_FENDA_EMQ1_ACTUAL_PRESENT_OK")
        assert (digest(target),digest(bat))==before
        missing=env|{"TECHCRAFT_JAVA_REF":str(bad)}
        gui(exe,root,missing,"G82_FENDA_EMQ1_LOCAL_SHEET_REFUSED_OK")
        assert (digest(target),digest(bat))==before
        shutil.copy2(expiry/"mundos"/"qa-endermite-nativo"/"mundo.dvxl",target)
        (root/"qa-endermite-process-copy.txt").write_bytes(b"TECHCRAFT ENDERMITE QA PROCESS COPY 1\n")
        run([exe,"--techcraft-qa-endermite-native-probe"],cwd=root,env=env,want="ENDERMITE_NATIVE_ACTUAL_PROCESS_OK")
        assert digest(bat)==before[1]
        print("G82_FENDA_SIGNED_NATIVE_GFX_OK positive_local_atlas=1 missing_sheet_refused=1 noargs_actual_row=1 native_lifecycle=1 unrelated_bat_unchanged=1")
def trap(binary,stage):
    with owned_stage_dir(prefix="g82-trap-") as tmp:
        root=Path(tmp).resolve()/"normal";run([stage,root])
        exe=root/("TechCraft.exe" if os.name=="nt" else "TechCraft");shutil.copy2(binary,exe)
        fixture(root/"textures.zip")
        (root/"atualizador.txt").write_text("off",encoding="ascii")
        # Full G81 profile also authors a distinct storm room and embedded arrow room.
        # Select only the canonical armed trap room, with exact native signer bytes.
        assert (root/"skeleton-trap-bancada.cfg").read_bytes()==b"TECHCRAFT SKELETON TRAP DISPOSABLE ROOT 1\n"
        marks={p.parent.name:p.read_bytes() for p in (root/"mundos").glob("*/skeleton-trap-cena.cfg")}
        assert marks=={
            "cavalo-esqueleto-armadilha-e-cavaleiros":b"TECHCRAFT SKELETON TRAP ROOM 1\n",
            "cavalo-esqueleto-tempestade-natural":b"TECHCRAFT SKELETON TRAP STORM ROOM 1\n",
            "flechas-parede-e-recuperacao":b"TECHCRAFT EMBEDDED ARROW ROOM 1\n",
        },marks
        target=first_row(root,"cavalo-esqueleto-armadilha-e-cavaleiros")
        before={p:digest(p) for p in (root/"mundos").glob("*/mundo.dvxl")}
        env=clean(root)
        s=gui(exe,root,env,"G82_TRAP_NATIVE_MOUNT_GEAR_PRESENT_OK",move=True)
        assert "FEEDBACK_ATLAS_SKELETON_LOCAL true" in s
        assert all(digest(p)==h for p,h in before.items())
        print("G82_TRAP_NATIVE_GUI_FALLBACK_OK ordinary_noargs=1 actual_row=1 native_trigger=1 mounted_pose=1 helmet_bow_tiles=1 no_user_save=1")
if __name__=="__main__":
    args=sys.argv[1:];mode=args.pop(0);paths=[Path(p).resolve() for p in args]
    if mode=="fenda" and len(paths)==4:fenda(*paths)
    elif mode=="trap" and len(paths)==2:trap(*paths)
    else:raise RuntimeError("invalid proof arguments")
