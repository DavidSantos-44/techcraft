"""Verify identities of the 51 inherited files from the proven prior integration and two approved heads.
Only Git tree metadata; not texture content."""
import json, subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[2]
expected=json.loads(Path(__file__).with_suffix(".blobs.json").read_text(encoding="utf-8"))
for path,sha in expected.items():
    row=subprocess.check_output(["git","-C",str(root),"ls-tree","HEAD","--",path],text=True).strip()
    actual=row.split("\t",1)[0].split()[-1]
    if actual!=sha: raise SystemExit(f"Blob mismatch: {path}: {actual} vs {sha}")
print(f"ASTRA_EXACT_INTEGRATED_BLOBS_OK count={len(expected)}")
