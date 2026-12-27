"""G56 exact source reconciliation without replacing the accepted legacy Alazao rig."""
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
m=read("approved_g56_170_185_verify.json")
prior=read("approved_g55_170_185_verify.json")
assert git("rev-parse","HEAD^")==m["parent"]
new={**m["exact"],**m["merged"],**{p:e["sha"] for p,e in m["alazao_native"].items()}}
count=0
for name in ("astra_visual_175_185_verify.blobs.json","astra_visual_170_185_verify.blobs.json"):
    for p,sha in read(name).items():
        if p=="jogo/src/save.rs":identity(prior["visual"],p,sha)
        else:
            identity(prior["parent"],p,sha);count+=1
        if p not in new and p not in prior["merged"]:identity("HEAD",p,sha)
assert count==147
print("ALL16_ACCEPTED_RIG_BLOBS_PRESERVED parent=147 original_alazao=6")
for p,sha in {**prior["non_overlap"],**prior["merged"]}.items():
    identity(m["parent"],p,sha)
    if p not in new:identity("HEAD",p,sha)
print("G55_EXACT_PARENT_IDENTITIES_OK")
for p,sha in m["exact"].items():
    identity(m["g56"],p,sha)
    identity("HEAD",p,sha)
assert len(m["exact"])==53
for p,sha in m["correction_source"].items():identity(m["g56"],p,sha)
for p,row in m["alazao_native"].items():
    identity(m["g56"],row["source"],row["sha"])
    identity("HEAD",p,row["sha"])
assert len(m["alazao_native"])==6
for p,sha in m["merged"].items():identity("HEAD",p,sha)
assert len(m["merged"])==5
f=tomllib.loads((root/"jogo/Cargo.toml").read_text(encoding="utf-8"))["features"]
def closure(k):
    found={k}
    for dep in f.get(k,[]):found|=closure(dep)
    return found
assert {"qa-horse-approach-native","qa-hay-interactions","qa-recovery-native-items"}<=closure("main-consolidada")
assert "qa-general56-horse-stage" not in closure("main-consolidada")
assert not {"qa-horse-life-native","qa-hay-native"}&closure("main-consolidada-g55-reference")
print("G56_53_EXACT_6_NATIVE_RIG_5_MERGES_OK ordinary_stage_excluded=1")
