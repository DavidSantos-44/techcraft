"""Actual disposable package open; no external assets or personal saves."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve();stage=Path(sys.argv[2]).resolve()
with tempfile.TemporaryDirectory(prefix="general60-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-general60-open-proof.txt").write_bytes(b"TECHCRAFT GENERAL60 DISPOSABLE PROCESS 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-general60-open-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout);assert p.returncode==0 and "GENERAL60_OPEN_OK" in p.stdout
