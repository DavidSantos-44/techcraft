"""Actual ordinary stonecutter process; generated world and no local assets."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="stonecutter-native-") as t:
    root=Path(t); (root/"mundos").mkdir()
    shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-stonecutter-native-process.txt").write_bytes(b"TECHCRAFT NATIVE STONECUTTER DISPOSABLE PROCESS 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") or k=="TECHCRAFT_STONECUTTER_NATIVE_WITNESS"}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-stonecutter-native-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf8",errors="replace",timeout=300)
    print(p.stdout);assert p.returncode==0 and "STONECUTTER_NATIVE_ACTUAL_PROCESS_OK" in p.stdout
