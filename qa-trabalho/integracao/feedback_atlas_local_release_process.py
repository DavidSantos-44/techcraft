"""Actual normal release launcher with an authored synthetic texture-only pack.
No debug adapter limit, third-party media, downloads, or user save access."""
import os, re, shutil, signal, struct, subprocess, sys, time, zipfile, zlib
from pathlib import Path
from disposable_stage_cleanup import owned_stage_dir
repo=Path(__file__).resolve().parents[2]
exe=Path(sys.argv[1]).resolve(); stage=Path(sys.argv[2]).resolve()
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
with owned_stage_dir(prefix="atlas-stress-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    if not (root/"Jogar-Geral.cmd").exists(): shutil.copy2(repo/"jogo/qa/g65-focus/Jogar-Geral.cmd",root/"Jogar-Geral.cmd")
    assert not (root/"qa-atlas-stress.cfg").exists()
    fixture(root/"textures.zip")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper()!="TEXTURAS_MINECRAFT"}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    cmd=["cmd.exe","/d","/c","Jogar-Geral.cmd"] if os.name=="nt" else ["xvfb-run","-a",str(root/"TechCraft.exe")]
    with (root/"stdout.log").open("wb") as stdout:
        proc=subprocess.Popen(cmd,cwd=root,env=env,stdout=stdout,stderr=subprocess.STDOUT,start_new_session=os.name!="nt")
        try:
            log=root/"jogo.log";s=""
            for _ in range(180):
                if log.is_file():
                    s=log.read_text(encoding="utf-8",errors="replace")
                    if "primeiro frame apresentado" in s and "FEEDBACK_ATLAS_LIVE" in s and proc.poll() is None:break
                if proc.poll() is not None:break
                time.sleep(1)
            print(s)
            assert proc.poll() is None and "primeiro frame apresentado" in s
            assert "gpu: erro nao capturado" not in s and "gpu: device perdido" not in s
            assert "FEEDBACK_ATLAS_LIVE parrot=true ocelot=true eggs=true skeleton=true" in s
            for key in ["PARROT","OCELOT","SKELETON","EGGS"]:
                assert f"FEEDBACK_ATLAS_{key}_LOCAL true" in s, key
            assert "FEEDBACK_ATLAS_STRESS_LIMIT" not in s
            l=re.search(r"FEEDBACK_ATLAS_LIVE parrot=true ocelot=true eggs=true skeleton=true held_min=(\d+) drop_end=(\d+) max=(\d+)",s);assert l
            mandatory,live_drop,actual=map(int,l.groups())
            b=re.search(r"FEEDBACK_ATLAS_BUDGET wanted=(\d+) reserved=(\d+) desired=(\d+) drop_end=(\d+) max=(\d+)",s);assert b
            wanted,reserved,desired,drop_end,cap=map(int,b.groups())
            assert cap==actual and reserved==wanted==28 and drop_end==live_drop
            assert drop_end==min(desired,cap-reserved) and drop_end>=mandatory
            if cap==2048: assert desired>drop_end
            print(f"FEEDBACK_ATLAS_LOCAL_RELEASE_OK actual_normal_device=1 authored_local_sheets=4 saturated={int(desired>drop_end)} trimmed={desired-drop_end} mandatory_intact=1 first_frame=1 no_acer_claim=1")
        finally:
            if proc.poll() is None:
                if os.name=="nt": subprocess.run(["taskkill","/PID",str(proc.pid),"/T","/F"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
                else: os.killpg(proc.pid,signal.SIGTERM)
            try:proc.wait(timeout=20)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
