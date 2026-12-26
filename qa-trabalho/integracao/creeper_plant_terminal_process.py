"""Actual signed ordinary-App plant support scope; authored synthetic loot only."""
import os, shutil, subprocess, sys, tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="creeper-plant-terminal-") as tmp:
    root=Path(tmp); (root/"mundos").mkdir(); shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-creeper-plant-terminal-proof.txt").write_bytes(b"TECHCRAFT CREEPER PLANT TERMINAL DISPOSABLE 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    if "TECHCRAFT_PLANT_REFERENCE_JAR" in os.environ:
        env["TECHCRAFT_PLANT_REFERENCE_JAR"]=os.environ["TECHCRAFT_PLANT_REFERENCE_JAR"]
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-creeper-plant-terminal-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout)
    assert p.returncode==0 and "CREEPER_PLANT_TERMINAL_APP_OK" in p.stdout
