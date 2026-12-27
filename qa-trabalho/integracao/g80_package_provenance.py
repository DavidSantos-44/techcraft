"""Exact G80 tested staged parent and package-only delta/blob allowlist."""
from pathlib import Path
import json, subprocess
root=Path(__file__).resolve().parents[2]
m=json.loads((root/"qa-trabalho/integracao/g80_package_provenance.json").read_text(encoding="utf-8"))
def git(*args):return subprocess.check_output(["git",*args],cwd=root,encoding="utf-8").strip()
parent=m["parent"]
subprocess.check_call(["git","merge-base","--is-ancestor",parent,"HEAD"],cwd=root)
actual=set(git("diff","--name-only",parent,"HEAD").splitlines())
assert actual==set(m["changed_paths"]),(actual-set(m["changed_paths"]),set(m["changed_paths"])-actual)
for p,sha in m["exact_blobs"].items():
    assert git("rev-parse","HEAD:"+p)==sha,p
print(f"GENERAL80_PACKAGE_PROVENANCE_OK parent={parent} package_only_paths={len(actual)} exact_blobs={len(m['exact_blobs'])} proof_only_shell=1")
