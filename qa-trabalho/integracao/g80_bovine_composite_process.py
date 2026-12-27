"""Disposable signed G80 composite witness; no user saves, never packages."""
import os, shutil, subprocess, sys
from disposable_stage_cleanup import owned_stage_dir
from pathlib import Path
exe=Path(sys.argv[1]).resolve();stage=Path(sys.argv[2]).resolve();out=Path(sys.argv[3]).resolve()
with owned_stage_dir(prefix="g80-bovine-composite-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-station-focus-proof.txt").write_bytes(b"TECHCRAFT STATION FOCUS DISPOSABLE PROCESS 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-station-focus-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=600)
    print(p.stdout)
    assert p.returncode==0
    for marker in ("GENERAL78_STATION_FOCUS_APP_OK","GENERAL79_COMPOSITE_FOCUS_APP_OK","MOOSHROOM_EGG_STEW_APP_OK","MOOSHROOM_EGG_JUVENILE_WHEAT_OK","G80_BOVINE_COMPOSITE_APP_OK"):
        assert marker in p.stdout, marker
    out.mkdir(exist_ok=False)
    for name in ("g80-before-native-stew.dvxl","g80-pending-native-stew.dvxl"):
        data=(root/name).read_bytes(); assert len(data)>32
        with (out/name).open("xb") as f: f.write(data)
    print("G80_BOVINE_COMPOSITE_WITNESS_OK bytes_preserved=2")
