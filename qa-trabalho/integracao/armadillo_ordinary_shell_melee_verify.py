"""Exact G63 source witness and narrow ordinary melee parent/delta."""
import json,subprocess,tomllib
from pathlib import Path
here=Path(__file__).parent;root=here.parents[1]
def git(*args):return subprocess.check_output(["git","-C",str(root),*args],text=True).strip()
def identity(ref,path,expected):
    row=git("ls-tree",ref,"--",path)
    actual=row.split("\t",1)[0].split()[-1] if row else None
    if actual!=expected:raise SystemExit(f"{ref} {path}: {actual} != {expected}")
m=json.loads((here/"armadillo_ordinary_shell_melee_verify.json").read_text(encoding="utf-8"))
assert git("rev-parse","HEAD^")==m["parent"]
for p,h in m["parent_blobs"].items():identity(m["parent"],p,h)
for p,h in m["source_blobs"].items():identity(m["source_g64"],p,h)
for p,h in m["edits"].items():identity("HEAD",p,h)
assert set(git("diff","--name-only","HEAD^","HEAD").splitlines())==set(m["edits"])|{"qa-trabalho/integracao/armadillo_ordinary_shell_melee_verify.json","qa-trabalho/integracao/armadillo_ordinary_shell_melee_verify.py"}
f=tomllib.loads((root/"jogo/Cargo.toml").read_text(encoding="utf-8"))["features"]
def closure(k):
    result={k}
    for dep in f.get(k,[]):result|=closure(dep)
    return result
normal=closure("main-consolidada")
assert {"qa-armadillo-ordinary-interactions","qa-armadillo-ordinary-shell-melee"}<=normal
assert "qa-armadillo-ordinary-shell-melee" not in closure("main-consolidada-armadillo-interactions-reference")
assert not {"qa-armadillo-ordinary-shell-melee-proof","qa-armadillo-ordinary-interaction-proof","qa-armadillo-source-shell"}&normal
assert not any(x.startswith("qa-general") or x.startswith("qa-armadillo-scute") or x.startswith("qa-armadillo-threat") or x.startswith("qa-armadillo-natural") for x in normal)
print("ARMADILLO_ORDINARY_SHELL_MELEE_SCOPE_OK exact_parent=1 proof_default_off=1 ASC1_off=1 other_damage_unmodified=1")
