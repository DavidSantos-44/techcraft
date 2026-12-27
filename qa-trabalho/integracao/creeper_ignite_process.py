"""Actual ordinary-app input in disposable local process; no client data."""
import os, shutil, subprocess, sys, tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
expected="CREEPER_ORDINARY_IGNITE_GUARD_OK" if len(sys.argv)>2 and sys.argv[2]=="guard" else "CREEPER_IGNITE_APP_OK"
with tempfile.TemporaryDirectory(prefix="creeper-ignite-") as tmp:
    root=Path(tmp); (root/"mundos").mkdir(); shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-creeper-ignite-proof.txt").write_bytes(b"TECHCRAFT CREEPER IGNITE DISPOSABLE 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-creeper-ignite-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout)
    assert p.returncode==0 and expected in p.stdout
