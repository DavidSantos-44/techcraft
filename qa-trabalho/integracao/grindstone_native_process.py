"""Ordinary executable proof in a new disposable root, with no Java assets."""
import os, shutil, subprocess, sys, tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="grindstone-native-") as t:
    root=Path(t)
    (root/"mundos").mkdir()
    shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-grindstone-native-process.txt").write_bytes(b"TECHCRAFT NATIVE GRINDSTONE DISPOSABLE PROCESS 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-grindstone-native-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout)
    assert p.returncode==0 and "GRINDSTONE_NATIVE_ACTUAL_PROCESS_OK" in p.stdout
    assert len(list((root/"mundos").glob("*/mundo.dvxl")))==1
