"""Narrow ordinary interaction delta; parent gate required separately."""
import json,subprocess,tomllib
from pathlib import Path
here=Path(__file__).parent;root=here.parents[1]
def git(*v):return subprocess.check_output(["git","-C",str(root),*v],text=True).strip()
def identity(ref,path,expected):
    row=git("ls-tree",ref,"--",path)
    actual=row.split("\t",1)[0].split()[-1] if row else None
    if actual!=expected:raise SystemExit(f"{ref} {path}: {actual} != {expected}")
m=json.loads((here/"armadillo_ordinary_interaction_verify.json").read_text(encoding="utf-8"))
assert git("rev-parse","HEAD^")==m["parent"]
for p,h in m["parent_blobs"].items():identity(m["parent"],p,h)
for p,h in m["source_g64"].items():identity(m["g64"],p,h)
for p,h in m["edits"].items():identity("HEAD",p,h)
changed=set(git("diff","--name-only","HEAD^","HEAD").splitlines())
assert changed==set(m["edits"])|{"qa-trabalho/integracao/armadillo_ordinary_interaction_verify.json","qa-trabalho/integracao/armadillo_ordinary_interaction_verify.py"}
f=tomllib.loads((root/"jogo/Cargo.toml").read_text(encoding="utf-8"))["features"]
def closure(k):
    result={k}
    for dep in f.get(k,[]):result|=closure(dep)
    return result
normal=closure("main-consolidada")
assert "qa-armadillo-ordinary-interactions" in normal
assert "qa-armadillo-ordinary-interactions" not in closure("main-consolidada-g57-reference")
assert "qa-armadillo-ordinary-interaction-proof" not in normal
assert not any(x.startswith("qa-general") or x.startswith("qa-creeper-scheduler-native") or x.startswith("qa-armadillo-scute") or x.startswith("qa-armadillo-threat") or x.startswith("qa-armadillo-natural") for x in normal)
print("ARMADILLO_ORDINARY_EXACT_PARENT_AND_SCOPE_OK touched=6 proof_default_off=1 no_ASC1=1 no_spawn_scheduler=1")
