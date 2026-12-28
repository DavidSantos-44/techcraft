"""Proof-only overlay of exact G82 unified source R3; no affected gameplay owners edited."""
from pathlib import Path
import json,subprocess,tomllib
root=Path(__file__).resolve().parents[2]
def git(*args):return subprocess.check_output(["git","-C",str(root),*args],text=True,encoding="utf-8").strip()
p=root/"qa-trabalho/integracao/g82_native_draw_proof_manifest.json";m=json.loads(p.read_text(encoding="utf-8"))
assert git("rev-parse","HEAD^")==m["parent"]
assert set(git("diff","--name-only",m["parent"],"HEAD").splitlines())==set(m["changed"])|{p.relative_to(root).as_posix()}
for k,v in m["changed"].items():assert git("rev-parse","HEAD:"+k)==v,k
for k in m["unchanged"]:assert git("rev-parse","HEAD:"+k)==git("rev-parse",m["parent"]+":"+k),k
def cargo(ref):return tomllib.loads(git("show",ref+":jogo/Cargo.toml"))["features"]
old=cargo(m["parent"]);new=cargo("HEAD")
assert all(new[k]==v for k,v in old.items()) and set(new)-set(old)=={"qa-g82-fenda-proof","qa-g82-trap-proof"}
assert new["default"]==old["default"]==[]
assert new["qa-g82-fenda-proof"]==["visual-endermite-astra"]
assert new["qa-g82-trap-proof"]==["visual-esqueleto-astra","qa-skeleton-trap-visual"]
print("G82_NATIVE_DRAW_PROOF_PARENT_OK exact_r3=1 native_owners_unchanged=1 two_opt_in_proof_flags=1")
