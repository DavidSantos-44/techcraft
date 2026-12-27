"""Verify exact source identities, preserving all approved historical witnesses."""
import json,subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[2]
here=Path(__file__).parent
def git(*args): return subprocess.check_output(["git","-C",str(root),*args],text=True).strip()
def read(name):return json.loads((here/name).read_text(encoding="utf-8"))
def identity(ref,path,expected):
    row=git("ls-tree",ref,"--",path)
    actual=row.split("\t",1)[0].split()[-1] if row else None
    if actual!=expected:raise SystemExit(f"Blob mismatch {ref} {path}: {actual} vs {expected}")
m=read("approved_g55_170_185_verify.json")
assert git("rev-parse","HEAD^")==m["parent"]
new={**m["non_overlap"],**m["merged"]}
count=0
for name in ("astra_visual_175_185_verify.blobs.json","astra_visual_170_185_verify.blobs.json"):
    for p,sha in read(name).items():
        if p=="jogo/src/save.rs":identity(m["visual"],p,sha)
        else:
            identity(m["parent"],p,sha);count+=1
            if p not in new:identity("HEAD",p,sha)
assert count==147
print("ALL16_147_PARENT_VISUAL_BLOBS_OK")
count=0
for name in ("astra_visual_170_185_g51_verify.blobs.json","astra_visual_170_185_g51_verify.merged.json"):
    for p,sha in read(name).items():
        identity(m["parent"],p,sha);count+=1
        if p not in new:identity("HEAD",p,sha)
assert count==59
print("G51_59_PARENT_EXACT_NATIVE_BLOBS_OK")
for p,sha in m["non_overlap"].items():
    identity(m["g55"],p,sha)
    identity("HEAD",p,sha)
# Pinned G55 tree is available from checkout fetch-depth: 0.
assert len(m["non_overlap"])==135 and len(m["merged"])==6
for p,sha in m["corrections"].items():identity(m["g55"],p,sha)
for p,sha in m["merged"].items():identity("HEAD",p,sha)
# No existing approved visual path may be replaced except the explicitly merged four.
for name in ("astra_visual_175_185_verify.blobs.json","astra_visual_170_185_verify.blobs.json"):
    assert not set(read(name)) & set(m["non_overlap"])
print("G55_135_EXACT_SOURCE_BLOBS_AND_6_EXPLICIT_MERGES_OK")
