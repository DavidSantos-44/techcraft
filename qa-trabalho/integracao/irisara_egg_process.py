"""Actual shared-root title/menu/cold regressions; exports only disposable witnesses."""
import os, shutil, subprocess, sys
from disposable_stage_cleanup import owned_stage_dir
from pathlib import Path
exe=Path(sys.argv[1]).resolve();stage=Path(sys.argv[2]).resolve();out=Path(sys.argv[3]).resolve()
with owned_stage_dir(prefix="g80-equine-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-general80-combined-proof.txt").write_bytes(b"TECHCRAFT GENERAL80 COMBINED DISPOSABLE PROCESS 1\n")
    (root/"qa-equine-egg-proof.txt").write_bytes(b"TECHCRAFT EQUINE EGG DISPOSABLE PROCESS 1\n")
    (root/"qa-station-focus-proof.txt").write_bytes(b"TECHCRAFT STATION FOCUS DISPOSABLE PROCESS 1\n")
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-general80-combined-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=900)
    print(p.stdout);assert p.returncode==0
    for marker in ("GENERAL79_COMPOSITE_FOCUS_APP_OK","EQUINE_EGG_APP_OK","actual_title_menu=4 real_save_title=2 paused_clock=1 no_replay_tick=12","GENERAL80_COMBINED_MENU_SCOPE_OK","G80_BOVINE_COMPOSITE_APP_OK","MOOSHROOM_EGG_JUVENILE_WHEAT_OK","MOOSHROOM_EGG_STEW_APP_OK","G81_GOAT_EGG_WHEAT_OK","G81_COMMON_EGG_JUVENILES_OK","IRISARA_EGG_NATIVE_WITNESS_OK"):assert marker in p.stdout,marker
    out.mkdir(parents=False,exist_ok=False)
    for name in ("actual-equine-egg.ege1","stripped-equine-egg.eqe1","actual-composite-myc1.dvxl","stripped-composite-cge1.dvxl","g80-before-native-stew.dvxl","g80-pending-native-stew.dvxl","g81-juvenile-goat.dvxl","g81-common-juveniles.dvxl"):
        source=root/name;assert source.is_file() and not source.is_symlink() and source.stat().st_size>16
        shutil.copy2(source,out/name)
