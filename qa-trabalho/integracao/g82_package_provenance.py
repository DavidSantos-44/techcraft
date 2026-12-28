"""Package-only direct child of exact R3, manual pending selection reviewed before publication."""
from pathlib import Path
import json,subprocess,tomllib
root=Path(__file__).resolve().parents[2]
def git(*args):return subprocess.check_output(["git","-C",str(root),*args],text=True,encoding="utf-8").strip()
manifest=root/"qa-trabalho/integracao/g82_package_provenance.json";m=json.loads(manifest.read_text(encoding="utf-8"))
parent="5221573605ecaed7bea28852e49616f0ee2867bf"
assert m["parent"]==git("rev-parse","HEAD^")==parent
assert set(git("diff","--name-only",parent,"HEAD").splitlines())==set(m["changed"])|{manifest.relative_to(root).as_posix()}
for p,h in m["changed"].items():assert git("rev-parse","HEAD:"+p)==h,p
r3=json.loads(git("show",parent+":qa-trabalho/integracao/g82_unified_source_manifest.json"))
for p in set(r3["exact"])|(set(r3["unchanged"])-{"jogo/src/main.rs"}):assert git("rev-parse","HEAD:"+p)==git("rev-parse",parent+":"+p),p
# main.rs alone has the parent-approved exact private-argument early denial.
def features(ref):return tomllib.loads(git("show",ref+":jogo/Cargo.toml"))["features"]
old=features(parent);new=features("HEAD")
assert all(new[k]==v for k,v in old.items()) and new["default"]==old["default"]==[]
assert set(new)-set(old)=={"qa-general82-package"} and new["qa-general82-package"]==[]
for p in ["jogo/src/save.rs","jogo/src/mobs.rs","jogo/src/launch_root.rs","jogo/src/texpack.rs","jogo/src/shulker.rs"]:
    assert git("rev-parse","HEAD:"+p)==git("rev-parse",parent+":"+p),p
selection=json.loads((root/"jogo/qa/g82-focus/selection.json").read_text(encoding="utf-8"))
assert selection["feedback_confirmed"] is True and selection["source"]==parent
print("G82_PACKAGE_PROVENANCE_OK exact_R3_parent=1 all_approved_runtime_rigs_unchanged=1 no_Cow_runtime_merge=1 no_default_change=1 selected_feedback_reviewed=1")
