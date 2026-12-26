"""Real ordinary stage copy, no installed data, explicit-off independent."""
import os, shutil, subprocess, sys
from disposable_stage_cleanup import owned_stage_dir
from pathlib import Path
exe=Path(sys.argv[1]).resolve();stage=Path(sys.argv[2]).resolve()
with owned_stage_dir(prefix="general66-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-general66-open-proof.txt").write_bytes(b"TECHCRAFT GENERAL66 DISPOSABLE 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper()!="DADOS_MINECRAFT"}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    saves=list((root/"mundos").glob("*/mundo.dvxl"));assert len(saves)==1
    before=saves[0].read_bytes()
    def run(e):
        p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-general66-open-proof"],cwd=root,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=600)
        print(p.stdout);assert p.returncode==0
        return p.stdout
    assert "GENERAL66_EXPLICIT_OFF_OK" in run(dict(env,DADOS_MINECRAFT="off"))
    assert saves[0].read_bytes()==before
    assert "GENERAL66_OPEN_OK" in run(env)
