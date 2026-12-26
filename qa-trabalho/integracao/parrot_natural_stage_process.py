"""Actual user-stage executable proof; source save has no preplaced animal."""
import os, shutil, subprocess, sys
from pathlib import Path
from disposable_stage_cleanup import owned_stage_dir
exe=Path(sys.argv[1]).resolve();stage=Path(sys.argv[2]).resolve()
with owned_stage_dir(prefix="parrot-natural-stage-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-parrot-natural-stage-proof.txt").write_bytes(b"TECHCRAFT PARROT NATURAL STAGE DISPOSABLE PROCESS 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-parrot-natural-stage-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=600)
    print(p.stdout);assert p.returncode==0 and "PARROT_NATURAL_STAGE_OPEN_OK" in p.stdout
