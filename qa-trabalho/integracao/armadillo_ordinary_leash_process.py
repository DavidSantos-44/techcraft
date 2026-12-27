"""Actual ordinary armadillo leash input in a disposable normal root."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="armadillo-ordinary-leash-") as t:
    root=Path(t); (root/"mundos").mkdir();shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-armadillo-ordinary-leash-proof.txt").write_bytes(b"TECHCRAFT ARMADILLO ORDINARY LEASH DISPOSABLE 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") or k in ("TECHCRAFT_ARMADILLO_LEASH_PLAYER_WITNESS","TECHCRAFT_ARMADILLO_LEASH_FENCE_WITNESS")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-armadillo-ordinary-leash-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout)
    assert p.returncode==0 and "ARMADILLO_ORDINARY_LEASH_OK" in p.stdout
    saves=list((root/"mundos").glob("*/mundo.dvxl"));assert len(saves)==1
    assert not any("cena.cfg" in x.name for x in saves[0].parent.iterdir())
