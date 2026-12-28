"""Exact user-approved visual-only cohort #187–195/#197 on accepted G57 main.
The source PR binary objects are referenced by SHA, never fetched from an external service.
"""
import json,subprocess,tomllib
from pathlib import Path
here=Path(__file__).parent
root=here.parents[1]
m=json.loads((here/"astra_visual_186_198_verify.json").read_text(encoding="utf-8"))
def git(*args):
    return subprocess.check_output(["git","-C",str(root),*args],text=True,encoding="utf-8").strip()
def raw(ref,p):
    return subprocess.check_output(["git","-C",str(root),"show",f"{ref}:{p}"])
def identity(ref,p,sha):
    actual=git("rev-parse",f"{ref}:{p}")
    assert actual==sha,(ref,p,actual,sha)
def apply(lines,rows):
    for pos,new in sorted(rows,key=lambda x:x[0],reverse=True):
        lines[pos:pos]=new
    return "\n".join(lines).encode()
assert git("rev-parse","HEAD^")==m["boundary_parent"]
assert git("rev-parse",m["boundary_parent"]+"^")==m["repair_parent"]
assert git("rev-parse",m["repair_parent"]+"^")==m["base"]
assert set(git("diff","--name-only",m["repair_parent"],m["boundary_parent"]).splitlines())==set(m["repair_paths"])
assert set(git("diff","--name-only",m["boundary_parent"],"HEAD").splitlines())==set(m["boundary_paths"])
assert [x["n"] for x in m["approved"]]==[187,188,189,190,191,192,193,194,195,197]
assert [x["n"] for x in m["excluded"]]==[186,196,198]
expected=set(m["exact"])|set(m["merged"])|set(m["proof_files"])|set(m["harness_modified"])|set(m["boundary_modified"])
changed=set(git("diff","--name-only",m["base"],"HEAD").splitlines())
assert changed==expected,(changed-expected,expected-changed)
assert set(git("diff","--name-only","--diff-filter=M",m["base"],"HEAD").splitlines())==set(m["merged"])|set(m["harness_modified"])|{"jogo/src/render/shell_ui.rs"}
for p,e in m["boundary_modified"].items():
    identity(m["boundary_parent"],p,e["before"]);identity("HEAD",p,e["after"])
for p,e in m["harness_modified"].items():
    identity(m["repair_parent"],p,e["before"]);identity(m["boundary_parent"],p,e["after"]);identity("HEAD",p,e["after"])
assert len(m["exact"])==84
assert len([p for p in m["exact"] if p.endswith(".png")])==7
assert len([p for p in m["exact"] if p.endswith(".jpg")])==13
for entry in m["approved"]:
    assert entry["base"]==m["source_base"]
    for p,f in entry["files"].items():identity(entry["head"],p,f["sha"])
for p,e in m["exact"].items():
    identity(e["source"],p,e["sha"]);identity(m["repair_parent"],p,e["sha"]);identity(m["boundary_parent"],p,e["sha"]);identity("HEAD",p,e["sha"])
    assert git("ls-tree",m["base"],"--",p)==""
# Verify shared PR hunks reconstruct every original source blob exactly,
# then replay the same lines at the reviewed additive boundaries on G57.
for p,entries in m["insertions"].items():
    source_lines=raw(m["source_base"],p).decode("utf-8").split("\n")
    for entry in m["approved"]:
        if p not in entry["files"]:continue
        added=[(e["base_pos"],x["lines"]) for e in entries for x in e["parts"] if x["n"]==entry["n"]]
        assert apply(source_lines.copy(),added)==raw(entry["head"],p)
    before=raw(m["base"],p).decode("utf-8").split("\n")
    inserted=[(e["parent_pos"],[line for x in e["parts"] for line in x["lines"]]) for e in entries]
    merged=apply(before,inserted)
    if p==m["proof_suffix"]["path"]:merged+=m["proof_suffix"]["text"].encode()
    assert merged==raw(m["boundary_parent"],p)
for p,sha in m["merged"].items():
    identity(m["repair_parent"],p,sha);identity(m["boundary_parent"],p,sha)
    if p not in m["boundary_modified"]:identity("HEAD",p,sha)
old=tomllib.loads(raw(m["base"],"jogo/Cargo.toml").decode("utf-8"))["features"]
new=tomllib.loads(raw("HEAD","jogo/Cargo.toml").decode("utf-8"))["features"]
assert all(new.get(k)==v for k,v in old.items() if k!="main-consolidada")
assert new["main-consolidada-g57-reference"]==old["main-consolidada"]
names=[e["definition"].split(" = ")[0] for e in m["featureRows"]]
assert new["main-consolidada"]==["main-consolidada-g57-reference",*names]
for row,entry in zip(m["featureRows"],m["approved"]):
    f=tomllib.loads(raw(entry["head"],"jogo/Cargo.toml").decode("utf-8"))["features"]
    name=row["definition"].split(" = ")[0]
    assert name in f["main-consolidada"] and f[name]==new[name]==["render"]
assert set(new)-set(old)==set(names)|{"main-consolidada-g57-reference"}
assert not {"visual-shulker-astra","visual-papagaio-astra","visual-morcego-astra"}&set(names)
def closure(f,k,seen=None):
    if seen is None:seen=set()
    if k in seen:return seen
    seen.add(k)
    for dep in f.get(k,[]):closure(f,dep,seen)
    return seen
assert closure(new,"main-consolidada")-closure(old,"main-consolidada")==set(names)|{"main-consolidada-g57-reference"}
print("ASTRA_10_EXACT_PR_IDENTITIES_OK source_prs=10 exact_added_blobs=84 repo_local_png=7 generated_jpg=13 shared_additive=2 prior_features_exact=1 excluded_186_196_198=1 boundary_84_exact_source=1")
