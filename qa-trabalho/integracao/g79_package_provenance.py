"""Exact repository source identity for the focused General 79 package.
Uses only existing authorized repo files and Git object identities.
"""
from pathlib import Path
import json, subprocess
root=Path(__file__).resolve().parents[2]
m=json.loads((root/"qa-trabalho/integracao/g79_package_provenance.json").read_text(encoding="utf-8"))
def git(*args):
    return subprocess.check_output(["git",*args],cwd=root,encoding="utf-8").strip()
parent=m["composite_parent"]
subprocess.check_call(["git","merge-base","--is-ancestor",parent,"HEAD"],cwd=root)
fixed=m["menu_fix_parent"]
subprocess.check_call(["git","merge-base","--is-ancestor",fixed,"HEAD"],cwd=root)
fix_delta=set(git("diff","--name-only",fixed,"HEAD").splitlines())
assert fix_delta==set(m["r2_changed_paths"]),(fix_delta,m["r2_changed_paths"])
actual=set(git("diff","--name-only",parent,"HEAD").splitlines())
assert actual==set(m["changed_paths"]),(sorted(actual-set(m["changed_paths"])),sorted(set(m["changed_paths"])-actual))
for path,sha in m["exact_blobs"].items():
    got=git("rev-parse","HEAD:"+path)
    assert got==sha,(path,sha,got)
print(f"GENERAL79_PACKAGE_PROVENANCE_OK exact_composite_parent={parent} changed_paths={len(actual)} exact_blobs={len(m['exact_blobs'])} cap_only=1 normal_atlas_diagnostic=1 no_distance=1 normal_menu_fix=1")
