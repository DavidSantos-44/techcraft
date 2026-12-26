"""Disposable ordinary launch; no personal worlds or source Java assets."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="occupation-ordinary-") as tmp:
    root=Path(tmp);(root/"mundos").mkdir();shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-occupation-proof.txt").write_bytes(b"TECHCRAFT OCCUPATION DISPOSABLE 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") or k=="TECHCRAFT_OCCUPATION_WITNESS"}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-occupation-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout);assert p.returncode==0 and "OCC1_APP_OK" in p.stdout
