"""Exact R7 parent and package-only delta. Never run outside the repo."""
from pathlib import Path
import subprocess, tomllib
root=Path(__file__).resolve().parents[2]
parent="c56b9bb05ea5a463320cbd6c12882c4c86c77d8d"
def git(*args):return subprocess.check_output(["git",*args],cwd=root,encoding="utf-8").strip()
subprocess.check_call(["git","merge-base","--is-ancestor",parent,"HEAD"],cwd=root)
wanted={".github/workflows/package-general81.yml","jogo/Cargo.toml","jogo/src/lib.rs","jogo/src/render/shell_ui.rs","jogo/src/render/mooshroom_tests.rs","jogo/src/render/horse_equipment_ui.rs","jogo/src/qa_general81_horse_stage.rs","jogo/examples/qa_general81_horse_stage.rs","jogo/examples/qa_general80_livestock_stage.rs","jogo/qa/g81-focus/LEIA-TESTE.txt","qa-trabalho/integracao/g81_menu_ui_release.ps1","qa-trabalho/integracao/g81_horse_ordinary_menu_process.py","qa-trabalho/integracao/g81_package_provenance.py"}
actual=set(git("diff","--name-only",parent,"HEAD").splitlines())
assert actual==wanted,(actual-wanted,wanted-actual)
old=tomllib.loads(git("show",parent+":jogo/Cargo.toml"))["features"]
new=tomllib.loads((root/"jogo/Cargo.toml").read_text(encoding="utf-8"))["features"]
assert set(new)-set(old)=={"qa-general81-package-fixture"}
assert all(new.get(k)==v for k,v in old.items())
assert new["qa-general81-package-fixture"]==["qa-general81-ordinary-composite"]
assert git("rev-parse","HEAD:jogo/examples/qa_general80_livestock_stage.rs")=="fcc0bfa203fc0712bf394283d5c393eb38d65643"
assert git("rev-parse","HEAD:jogo/tests/visual_hud.rs")=="05db2e88f93d5f5333b86f5d8f33345df7bb3d0a"
for path in ("jogo/src/bin/preview_hud.rs","jogo/src/bin/preview_icones.rs","jogo/src/bin/preview_ui.rs","jogo/tests/pacote_texturas.rs","qa-trabalho/integracao/g80_merge_stage.py"):
    assert git("rev-parse","HEAD:"+path)==git("rev-parse",parent+":"+path),path
print(f"GENERAL81_PACKAGE_PROVENANCE_OK parent={parent} allowed_paths={len(actual)} unchanged_defaults=1 unchanged_visual_hud_R6=1 unchanged_texture_tests=1")
