"""Actual spawn egg signed-world App process."""
import os, shutil, subprocess, sys
from disposable_stage_cleanup import owned_stage_dir
from pathlib import Path
exe=Path(sys.argv[1]).resolve();stage=Path(sys.argv[2]).resolve()
with owned_stage_dir(prefix="equine-egg-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-equine-egg-proof.txt").write_bytes(b"TECHCRAFT EQUINE EGG DISPOSABLE PROCESS 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-equine-egg-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=600)
    print(p.stdout);assert p.returncode==0 and "EQUINE_EGG_APP_OK" in p.stdout

    if len(sys.argv)>3:
        out=Path(sys.argv[3]).resolve();out.mkdir(parents=False,exist_ok=False)
        for name in ("actual-equine-egg.ege1","stripped-equine-egg.eqe1"):
            source=root/name;assert source.is_file() and not source.is_symlink() and source.stat().st_size>16
            shutil.copy2(source,out/name)
