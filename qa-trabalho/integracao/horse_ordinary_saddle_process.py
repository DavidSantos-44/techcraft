"""Actual ordinary native horse saddle input in a disposable normal root."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="horse-ordinary-saddle-") as t:
    root=Path(t); (root/"mundos").mkdir();shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-horse-ordinary-saddle-proof.txt").write_bytes(b"TECHCRAFT HORSE ORDINARY SADDLE DISPOSABLE 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") or k in ("TECHCRAFT_HORSE_SADDLE_WITNESS",)}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-horse-ordinary-saddle-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout)
    assert p.returncode==0 and "HORSE_ORDINARY_SADDLE_OK" in p.stdout
    saves=list((root/"mundos").glob("*/mundo.dvxl"));assert len(saves)==1
    assert not any("cena.cfg" in x.name for save in saves for x in save.parent.iterdir())
