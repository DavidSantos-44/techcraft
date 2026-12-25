"""Actual R process gate. Distinct PNGs are generated synthetic fixtures,
not vanilla assets. No user paths or external downloads."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib


def png(color):
    def chunk(kind, payload):
        return struct.pack(">I",len(payload))+kind+payload+struct.pack(">I",zlib.crc32(kind+payload))
    raw=(b"\x00"+bytes(color)*16)*16
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",16,16,8,6,0,0,0))+chunk(b"IDAT",zlib.compress(raw))+chunk(b"IEND",b"")


def fixture(path, missing=False):
    with zipfile.ZipFile(path,"w",zipfile.ZIP_DEFLATED) as z:
        art="assets/minecraft/textures/"
        for i in range(31 if missing else 32):
            z.writestr(art+f"item/recovery_compass_{i:02}.png",png([i*7,40,200,255]))
        z.writestr(art+"item/echo_shard.png",png([19,200,120,255]))
        for name in ("stone","dirt","grass_block_top","grass_block_side","sand","gravel","oak_log","oak_leaves","water_still","jungle_log_top","acacia_log_top"):
            z.writestr(art+"block/"+name+".png",png([70,110,120,255]))


def main():
    exe,scene=(Path(a).resolve(strict=True) for a in sys.argv[1:3])
    source=subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()
    sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory(prefix="tc-recovery-g40-") as tmp:
        pkg=Path(tmp).resolve();ext=".exe" if os.name=="nt" else ""
        copy=pkg/("TechCraft-Recovery"+ext);shutil.copy2(exe,copy);digest=sha(copy)
        n=pkg/("TechCraft"+ext);n.write_bytes(b"normal identity fixture")
        p=pkg/("TechCraft-Perf"+ext);p.write_bytes(b"perf identity fixture")
        c=pkg/("TechCraft-Stonecutter"+ext);c.write_bytes(b"C identity fixture")
        l=pkg/("TechCraft-Shelf"+ext);l.write_bytes(b"L identity fixture")
        root=pkg/"qa-bussola-recuperacao";subprocess.check_call([str(scene),str(root)])
        world=root/"mundos/qa-bussola-recuperacao/mundo.dvxl";initial=world.read_bytes()
        jar=pkg/"synthetic.jar";fixture(jar);jar_sha=sha(jar)
        bad=pkg/"missing-frame.jar";fixture(bad,True)
        manifest=pkg/"previa-manifesto.json"
        m={"tipo":"previa-geral-40","fonte":source,"sha256":sha(n),"sha256_perf":sha(p),"sha256_stonecutter":sha(c),"sha256_recovery":digest,"sha256_shelf":sha(l),
            "qa_grindstone_room":True,"qa_golem_creation":True,"golem_creation_manifest_sha256":"c"*64,
            "qa_connectivity_map_ab":True,"malha_map_helper_sha256":"a"*64,"malha_preparador_sha256":"b"*64}
        def write(m):
            manifest.write_text(json.dumps(m),encoding="utf-8")
            (root/"techcraft-geral-root.txt").write_bytes(f"TECHCRAFT GERAL ROOT 1\nmode=R\ntipo={m['tipo']}\nsource={source}\nexe_sha256={digest}\nrelative=qa-bussola-recuperacao".encode())
        write(m)
        clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        env={**clean,"TECHCRAFT_GERAL_LAUNCH_MODE":"R","TECHCRAFT_GERAL_LAUNCH_ROOT":str(root),
             "TECHCRAFT_QA_RECOVERY_COMPASS":"1","TECHCRAFT_QA_RECOVERY_ROOT":str(root),"TECHCRAFT_UPDATE_URL":"off",
             "TECHCRAFT_JAVA_REF":str(jar)}
        def run(ok,env=env,cwd=root,proof=False,expected=""):
            r=subprocess.run([str(copy),"--techcraft-recovery-process-proof" if proof else "--techcraft-launch-root-check"],env=env,cwd=cwd,capture_output=True,text=True,timeout=180)
            msg=r.stdout+r.stderr;print(msg,flush=True)
            assert (r.returncode==0)==ok,r.returncode
            assert expected in msg,expected
        run(True,expected="RECOVERY_RUNTIME_ROOT_OK active=1 item=1 echo=1")
        if os.name=="nt":
            scripts=Path(__file__).resolve().parents[2]/"jogo"/"qa"/"visual-b"
            for name in ("Liga-Raiz-Geral.ps1","Resolve-Java-Geral39.ps1","Jogar-Bussola-Geral41.ps1"):shutil.copy2(scripts/name,pkg/name)
            rr=subprocess.run(["powershell.exe","-NoProfile","-ExecutionPolicy","Bypass","-File",str(pkg/"Jogar-Bussola-Geral41.ps1"),"-CheckOnly"],env={**clean,"TECHCRAFT_JAVA_REF":str(jar)},cwd=pkg,capture_output=True,text=True,timeout=180)
            msg=rr.stdout+rr.stderr;print(msg,flush=True)
            assert rr.returncode==0 and "RECOVERY_RUNTIME_ROOT_OK active=1 item=1 echo=1" in msg and "mode=R" in msg
            print("RECOVERY_R_WINDOWS_LAUNCHER_OK mode=R")
        run(False,proof=True,expected="Dedicated disposable R process proof marker required")
        run(False,env={**env,"TECHCRAFT_JAVA_REF":str(bad)},expected="RECOVERY_RUNTIME_REFUSED")
        for other in (sha(n),sha(p),sha(c),sha(l)):
            write({**m,"sha256_recovery":other});run(False,expected="TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest")
        write({**m,"qa_recovery_compass":True});run(False,expected="TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest")
        write(m)
        for key,value in [("TECHCRAFT_QA_RECOVERY_COMPASS","0"),("TECHCRAFT_QA_RECOVERY_ROOT",str(pkg)),("TECHCRAFT_QA_STONECUTTER","1"),("TECHCRAFT_QA_MESH_BITSET","1"),("TECHCRAFT_GERAL_LAUNCH_MODE","T"),("TECHCRAFT_QA_SHELF","1"),("TECHCRAFT_GERAL_LAUNCH_MODE","L")]:
            run(False,env={**env,key:value},expected="TECHCRAFT_LAUNCH_ROOT_REFUSED")
        room_marker=root/"mundos/qa-bussola-recuperacao/qa-recovery-world.txt";old=room_marker.read_bytes()
        room_marker.write_bytes(b"bad");run(False,expected="TECHCRAFT_LAUNCH_ROOT_REFUSED Marker");room_marker.write_bytes(old)
        assert world.read_bytes()==initial
        write({**m,"tipo":"previa-geral-41"});run(True,expected="TECHCRAFT_LAUNCH_ROOT_OK mode=R")
        write(m);run(True,env=clean,cwd=pkg,expected="RECOVERY_RUNTIME_ROOT_OK active=0 item=0 echo=0")
        (root/"qa-recovery-process-proof.txt").write_bytes(b"TECHCRAFT RECOVERY DISPOSABLE PROCESS PROOF 1\n")
        run(True,proof=True,expected="RECOVERY_R_PROCESS_OK")
        assert world.read_bytes()!=initial and b"RCP1" in world.read_bytes()
        run(False,proof=True,expected="Fresh initial R fixture required")
        assert sha(jar)==jar_sha
        print("RECOVERY_R_PROCESS_GATE_OK G40=1 G41=1 missing_frame_refused=1 normal_off=1 duplicate_refused=4 cross_scope_refused=7 marker_refused=1 old_t_cap_refused=1 source_unchanged=1 synthetic=1")
if __name__=="__main__":
    main()
