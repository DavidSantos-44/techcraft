"""Ordinary recovery item proof, no local assets."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="recovery-items-native-") as t:
    root=Path(t);(root/"mundos").mkdir();shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-recovery-native-items-process.txt").write_bytes(b"TECHCRAFT NATIVE RECOVERY ITEMS DISPOSABLE PROCESS 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") or k=="TECHCRAFT_NATIVE_RECOVERY_ITEM_WITNESS"}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-native-recovery-items-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout);assert p.returncode==0 and "RECOVERY_NATIVE_ITEMS_ACTUAL_OK" in p.stdout
