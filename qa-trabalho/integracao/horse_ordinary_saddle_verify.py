"""Exact G62 source and narrow ordinary leash activation."""
import json,subprocess,tomllib
from pathlib import Path
here=Path(__file__).parent;root=here.parents[1]
def git(*args):return subprocess.check_output(["git","-C",str(root),*args],text=True).strip()
def identity(ref,path,expected):
    row=git("ls-tree",ref,"--",path)
    actual=row.split("\t",1)[0].split()[-1] if row else None
    if actual!=expected:raise SystemExit(f"{ref} {path}: {actual} != {expected}")
m=json.loads((here/"horse_ordinary_saddle_verify.json").read_text(encoding="utf-8"))
assert git("rev-parse","HEAD^")==m["parent"]
for p,h in m["parent_blobs"].items():identity(m["parent"],p,h)
for p,h in m["source_blobs"].items():identity(m["source_g72"],p,h)
for p,h in m["edits"].items():identity("HEAD",p,h)
assert set(git("diff","--name-only","HEAD^","HEAD").splitlines())==set(m["edits"])|{"qa-trabalho/integracao/horse_ordinary_saddle_verify.json","qa-trabalho/integracao/horse_ordinary_saddle_verify.py"}
f=tomllib.loads((root/"jogo/Cargo.toml").read_text(encoding="utf-8"))["features"]
def closure(k):
    result={k}
    for dep in f.get(k,[]):result|=closure(dep)
    return result
normal=closure("main-consolidada")
assert {"qa-armadillo-ordinary-interactions","qa-armadillo-ordinary-shell-melee","qa-armadillo-ordinary-leash"}<=normal
assert "qa-armadillo-ordinary-leash" not in closure("main-consolidada-armadillo-shell-reference")
assert "qa-armadillo-ordinary-undead" in normal
assert "qa-armadillo-ordinary-undead" not in closure("main-consolidada-armadillo-leash-reference")
assert not any(x.startswith("qa-general") or x.startswith("qa-armadillo-scute") or x.startswith("qa-armadillo-threat") or x.startswith("qa-armadillo-natural") or x.endswith("-proof") and x.startswith("qa-armadillo-ordinary") for x in normal)
assert "qa-goat-ordinary-horn" in normal
assert "qa-goat-ordinary-horn" not in closure("main-consolidada-armadillo-undead-reference")
assert not any(x.startswith("qa-goat-") and x!="qa-goat-ordinary-horn" for x in normal)
assert "qa-horse-ordinary-shift-atomic" in normal
assert "qa-horse-ordinary-shift-proof" not in normal
assert "qa-horse-ordinary-shift-atomic" not in closure("main-consolidada-goat-ordinary-reference")
assert not any(x.startswith("qa-equine") or x.startswith("qa-donkey") for x in normal)
assert "qa-horse-ordinary-saddle-atomic" in normal
assert "qa-horse-ordinary-saddle-proof" not in normal
assert "qa-horse-ordinary-saddle-atomic" not in closure("main-consolidada-horse-shift-reference")
print("HORSE_ORDINARY_SADDLE_SCOPE_OK exact_parent=1 no_EQC=1 no_stage=1 old_profile_off=1")
