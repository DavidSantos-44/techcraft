"""Metadata-only gate for the two approved cohorts and merged source."""
import json, subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[2]
here=Path(__file__).parent
def identity(ref,path,expected):
    row=subprocess.check_output(["git","-C",str(root),"ls-tree",ref,"--",path],text=True).strip()
    actual=row.split("\t",1)[0].split()[-1]
    if actual!=expected: raise SystemExit(f"Blob mismatch {path}: {actual} vs {expected}")
visual_parent="d96aefbfc83e194b29e48ec113d1c382d2e13d59"
original_save="eea5a10d4271d8f87722149366f116c9ec0bdf1c"
count=0
for n in ("astra_visual_175_185_verify.blobs.json","astra_visual_170_185_verify.blobs.json"):
    for p,sha in json.loads((here/n).read_text(encoding="utf-8")).items():
        if p=="jogo/src/save.rs":
            assert sha==original_save
            identity(visual_parent,p,sha)
        else:
            identity("HEAD",p,sha);count+=1
assert count==147
print("ALL16_147_INHERITED_VISUAL_BLOBS_OK visual_parent_save="+original_save)
for p,sha in json.loads((here/"astra_visual_170_185_g51_verify.blobs.json").read_text(encoding="utf-8")).items():
    identity("HEAD",p,sha)
print("G51_56_INHERITED_NATIVE_BLOBS_OK")
for p,sha in json.loads((here/"astra_visual_170_185_g51_verify.merged.json").read_text(encoding="utf-8")).items():
    identity("HEAD",p,sha)
print("ALL16_G51_MERGED_CARGO_RENDER_SAVE_OK")
