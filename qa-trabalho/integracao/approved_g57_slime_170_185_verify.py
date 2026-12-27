"""Approved G57 normal mechanisms and isolated G66 natural slime fix."""
import json,subprocess,tomllib
from pathlib import Path
here=Path(__file__).parent
root=here.parents[1]
def git(*args):return subprocess.check_output(["git","-C",str(root),*args],text=True).strip()
def read(name):return json.loads((here/name).read_text(encoding="utf-8"))
def identity(ref,path,expected):
    row=git("ls-tree",ref,"--",path)
    actual=row.split("\t",1)[0].split()[-1] if row else None
    if actual!=expected:raise SystemExit(f"Blob mismatch {ref} {path}: {actual} vs {expected}")
m=read("approved_g57_slime_170_185_verify.json")
prev=read("approved_g56_170_185_verify.json")
prior=read("approved_g55_170_185_verify.json")
assert git("rev-parse","HEAD^")==m["parent"]
changes={**m["exact"],**m["g66exact"],**m["merged"]}
prevchanges={**prev["exact"],**prev["merged"],**{p:e["sha"] for p,e in prev["alazao_native"].items()}}
priorchanges={**prior["non_overlap"],**prior["merged"]}
count=0
for name in ("astra_visual_175_185_verify.blobs.json","astra_visual_170_185_verify.blobs.json"):
    for p,sha in read(name).items():
        if p=="jogo/src/save.rs":identity(prior["visual"],p,sha)
        else:
            identity(prior["parent"],p,sha);count+=1
        if p not in changes and p not in prevchanges and p not in priorchanges:identity("HEAD",p,sha)
assert count==147
for p,sha in priorchanges.items():
    identity(prev["parent"],p,sha)
    if p not in changes and p not in prevchanges:identity("HEAD",p,sha)
for p,sha in prevchanges.items():
    identity(m["parent"],p,sha)
    if p not in changes:identity("HEAD",p,sha)
print("G51_G55_G56_ALL16_PARENT_IDENTITIES_OK")
for p,sha in m["exact"].items():
    identity(m["g57"],p,sha);identity("HEAD",p,sha)
for p,sha in m["g66exact"].items():
    identity(m["g66"],p,sha);identity("HEAD",p,sha)
for p,sha in m["merged"].items():identity("HEAD",p,sha)
assert len(m["exact"])==75 and len(m["g66exact"])==2 and len(m["merged"])==7
f=tomllib.loads((root/"jogo/Cargo.toml").read_text(encoding="utf-8"))["features"]
def closure(k):
    found={k}
    for dep in f.get(k,[]):found|=closure(dep)
    return found
normal=closure("main-consolidada")
assert {"qa-pearl-end-ticket-hot","qa-slime-height-summary","qa-slime-factual-fallback"}<=normal
assert not {"qa-pearl-end-ticket-hot","qa-slime-height-summary","qa-slime-factual-fallback"}&closure("main-consolidada-g56-reference")
assert not any(x.startswith("qa-general") or x.startswith("qa-creeper-scheduler-native") or x.startswith("qa-armadillo-natural-app") for x in normal)
scheduler=(root/"jogo/src/render/slime_schedule_app.rs").read_text(encoding="utf-8")
assert "qa-creeper-" not in scheduler and "prepare_slime_scheduler_loaded" in scheduler
assert "SLIME_FACTUAL_WEIGHTS_OK" in scheduler and "SLIME_FACTUAL_APP_ROOM_OK" in scheduler
print("G57_75_EXACT_G66_2_EXACT_7_MERGES_OK stage_flags_off=1 native_creeper_off=1")
