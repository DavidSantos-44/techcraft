"""Prove the shipped executable in disposable, independently marked copies."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from java_end_g47_fixture import make

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def state(root):
    return {str(p.relative_to(root)):digest(p) for p in root.rglob("*") if p.is_file()}
def run(exe, cwd, env, flag, marker=None, reject=False):
    p=subprocess.run([str(exe),flag],cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,encoding="utf8",errors="replace",timeout=240)
    print(p.stdout,flush=True)
    if reject:
        assert p.returncode != 0, (flag,p.returncode)
    else:
        assert p.returncode==0 and (marker is None or (all(m in p.stdout for m in marker) if isinstance(marker,list) else marker in p.stdout)),(flag,p.returncode,marker)
def main(package):
    package=package.resolve(); before=state(package)
    with tempfile.TemporaryDirectory(prefix="g50-process-") as temp:
        temp=Path(temp); jar=temp/"authored.jar";make(jar)
        copy=temp/"copy";shutil.copytree(package,copy)
        exe=copy/"TechCraft.exe"; root=copy/"qa-end-procedural"
        room=root/"mundos"/"qa-end-java"; save=room/"mundo.dvxl"
        env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper() not in ("TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT")}
        env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1")
        run(exe,copy,dict(env,TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off"),"--techcraft-launch-root-check")
        env.update(TECHCRAFT_GERAL_LAUNCH_MODE="E",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_END_JAVA="1",TECHCRAFT_QA_END_JAVA_ROOT=str(root),TECHCRAFT_JAVA_REF=str(jar))
        run(exe,root,env,"--techcraft-launch-root-check")
        run(exe,root,dict(env,TECHCRAFT_QA_BAT_NATIVE="1"),"--techcraft-launch-root-check",reject=True)
        run(exe,root,env,"--techcraft-end-java-prepare","END_JAVA_ROOM_READY existing=0")
        sha=digest(save)
        old=save.read_bytes()
        assert old[:4]==b"EJW4"
        save.write_bytes(b"EJW3"+old[4:])
        run(exe,root,env,"--techcraft-launch-root-check",reject=True)
        save.write_bytes(old)
        assert digest(save)==sha
        run(exe,root,env,"--techcraft-end-java-prepare","END_JAVA_ROOM_READY existing=1")
        assert digest(save)==sha
        run(exe,root,env,"--techcraft-end-java-process-proof",reject=True)
        (root/"qa-end-java-process-proof.txt").write_bytes(b"TECHCRAFT END JAVA DISPOSABLE PROCESS PROOF 1\n")
        run(exe,root,env,"--techcraft-end-java-process-proof",["G47_END_SIGNED_APP_PROCESS_OK bootstrap=1 gateway=1 native_city=1 ship_locator=1 no_ship_locator=1 frame=1 chest=1 native_save=1 reopen=1 source_bound=1","G48_SMALL_ISLAND_ACTUAL_PROCESS_OK natural_locator=1 floor=1 adjacent=1 edit_preserved=1","G49_CHORUS_ACTUAL_PROCESS_OK native_field=1","G50_DIRECT_SCENIC_OPEN_OK outer=1 creative=1 flying=1","G50_SCENIC_ACTUAL_PROCESS_OK native_structure_cells="])
        assert digest(save)!=sha
        assert state(package)==before
    print("G50_FOCUS_ACTUAL_PROCESS_OK normal=1 gateway=1 city_types=2 small_island=1 chorus=1 direct_panorama=1 safe_camera=1 edit_preserved=1 old_archive_refused=1 original_unchanged=1")
if __name__=="__main__":main(Path(sys.argv[1]))
