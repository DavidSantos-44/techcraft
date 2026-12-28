"""Verify real ordinary horse row with exact release-feature libtest on a disposable copy."""
import json, os, shutil, subprocess, sys
from pathlib import Path
from disposable_stage_cleanup import owned_stage_dir
records=[json.loads(line) for line in Path(sys.argv[1]).read_text(encoding="utf-8").splitlines() if line.strip()]
runners=[Path(x["executable"]) for x in records if x.get("reason")=="compiler-artifact" and x.get("executable") and x.get("profile",{}).get("test") and "lib" in x.get("target",{}).get("kind",[])]
assert len(runners)==1 and runners[0].is_file(),runners
stage=Path(sys.argv[2]).resolve()
assert stage.is_dir() and not stage.is_symlink()
with owned_stage_dir(prefix="g81-horse-menu-") as tmp:
    root=Path(tmp)/"stage";shutil.copytree(stage,root)
    test=root/("MenuAuditRunner.exe" if os.name=="nt" else "MenuAuditRunner")
    shutil.copy2(runners[0],test)
    (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"),G81_HORSE_MENU_FIXTURE="1",G81_HORSE_MENU_EXPECTED_ROOT=str(root))
    p=subprocess.run([str(test),"--exact","render::horse_equipment_ui::g81_ordinary_horse_package_visible_row_cold","--nocapture","--test-threads=1"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=600)
    print(p.stdout);assert p.returncode==0 and "G81_ORDINARY_HORSE_MENU_COLD_OK" in p.stdout
