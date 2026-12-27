"""Hydrate the exact already-approved repository revisions in disposable CI.
No outside assets, no packaging, no push. Reports blob identities only."""
import json, pathlib, subprocess, sys
from pathlib import Path
root=Path(__file__).resolve().parents[2]
def git(*args):
    return subprocess.check_output(["git","-C",str(root),*args],text=True).strip()
manifest=json.loads((Path(__file__).with_suffix(".json")).read_text(encoding="utf-8"))
hydrate="--hydrate" in sys.argv
for pr in manifest:
    sha=pr["head"]
    subprocess.run(["git","-C",str(root),"fetch","--no-tags","--depth=1","--filter=blob:none","origin",sha],check=True)
    if git("rev-parse",sha)!=sha: raise SystemExit("PR revision mismatch")
    for path in pr["paths"]:
        row=git("ls-tree",sha,"--",path)
        mode,kind,tail=row.split(" ",2)
        blob,name=tail.split("\t",1)
        if kind!="blob" or name!=path or mode not in ("100644","100755"):
            raise SystemExit("Unexpected path "+row)
        print("ASTRA_BLOB "+mode+" "+blob+" "+path,flush=True)
    if hydrate:
        subprocess.run(["git","-C",str(root),"checkout",sha,"--",*pr["paths"]],check=True)
print("ASTRA_EXACT_PR_HEADS_OK count="+str(len(manifest)),flush=True)
if hydrate:
    print("ASTRA_HYDRATED_TREE "+git("write-tree"),flush=True)
