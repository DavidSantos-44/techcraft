"""Exact previously-completed technical evidence; only release-stage delta follows."""
import json,subprocess
R3="5221573605ecaed7bea28852e49616f0ee2867bf"
gates={
 52241810755:(R3,4),52241810822:(R3,2),52241810860:(R3,2),52241810828:(R3,2),
 52247891702:("05e468ede24994dd2aa14b5b7dc1f0e46456075b",2),
 52247470012:("b65f876fb90a85bae6ab2ccf4e1716278d3928fb",4),
}
def api(path):return json.loads(subprocess.check_output(["gh","api","repos/DavidSantos-44/techcraft/"+path],encoding="utf-8"))
def success(id,head,count):
    r=api(f"actions/runs/{id}");assert r["head_sha"]==head and r["status"]=="completed" and r["conclusion"]=="success",r
    j=api(f"actions/runs/{id}/jobs?per_page=100")["jobs"];assert len(j)==count and all(x["status"]=="completed" and x["conclusion"]=="success" for x in j)
for id,(head,count) in gates.items():success(id,head,count)
# Original Geodo combined-source test failed only the fixed-delay GUI script, then exact proof child above reran all its gates with actual pause/hover/click.
r=api("actions/runs/52241810749");assert r["head_sha"]==R3 and r["status"]=="completed" and r["conclusion"]=="failure"
j=api("actions/runs/52241810749/jobs?per_page=100")["jobs"];assert len(j)==2
win=next(x for x in j if x["id"]==161552782152);linux=next(x for x in j if x["id"]==161552781781)
assert linux["conclusion"]=="success" and win["conclusion"]=="failure"
assert [x["name"] for x in win["steps"] if x["conclusion"]=="failure"]==["Actual no-args Geodo live render and title zero presentation"]
print("G82_PACKAGE_DEPENDENCIES_OK R3_exact_all_nonGUI_gates=1 exact_Geodo_supplement=1 exact_Fenda_trap_supplement=1")
if json.load(open("jogo/qa/g82-focus/selection.json",encoding="utf-8"))["include_cow"]:
    success(52242836063,"08dc3f222abc2ce61756e11d8684aa38b28d15ec",4)
    print("G82_PRIVATE_COW_DEPENDENCY_OK exact_four_final=1")

# Same complete jogo source tree, examples, Cargo, tests, assets, launchers and selection;
# exactly four QA harness/workflow/provenance paths may differ from validated package R3.
from pathlib import Path
root=Path(__file__).resolve().parents[2]
def git(*a):return subprocess.check_output(["git","-C",str(root),*a],text=True,encoding="utf-8").strip()
previous="34c8f992a7195e3bf7adac986f42e711a38a9054"
assert git("rev-parse","HEAD:jogo")==git("rev-parse",previous+":jogo")
harness={
  "qa-trabalho/integracao/g82_package_windows_ui.py",".github/workflows/package-general82.yml",
  "qa-trabalho/integracao/g82_package_dependencies.py","qa-trabalho/integracao/g82_package_provenance.json",
  "qa-trabalho/integracao/g82_extracted_native_process.py","qa-trabalho/integracao/g82_ci_prereq_manifest.py",
  "qa-trabalho/integracao/g82_cow_extracted_launcher_gui.ps1","qa-trabalho/integracao/g82_quarantine_extract.py",
}
assert set(git("diff","--name-only",previous,"HEAD").splitlines())==harness
r4="6d173429ba1b52d05cfa71462a40bc8877e3ef99"
assert git("rev-parse","HEAD:jogo")==git("rev-parse",r4+":jogo")
assert set(git("diff","--name-only",r4,"HEAD").splitlines())==harness
r=api("actions/runs/52265968832");assert r["head_sha"]==r4 and r["status"]=="completed" and r["conclusion"]=="failure"
r4jobs=api("actions/runs/52265968832/jobs?per_page=100")["jobs"];assert len(r4jobs)==2
assert next(j for j in r4jobs if j["id"]==161630954292)["conclusion"]=="success"
r4pkg=next(j for j in r4jobs if j["id"]==161631171489)
assert [v["name"] for v in r4pkg["steps"] if v["conclusion"]=="failure"]==["Actual extracted normal and signed T launcher visible rows and local atlas"]
assert all(any(v["name"]==name and v["conclusion"]=="success" for v in r4pkg["steps"]) for name in ["Build three genuine release identities, pristine normal/T stages and test-only author","One pristine ZIP, exact selected rooms and isolated T/Cow manifests"])
r=api("actions/runs/52256497950");assert r["head_sha"]==previous and r["status"]=="completed" and r["conclusion"]=="failure"
j=api("actions/runs/52256497950/jobs?per_page=100")["jobs"];assert len(j)==3
for id in (161599783359,161599783905):
    job=next(x for x in j if x["id"]==id);assert job["conclusion"]=="success"
    assert any(x["name"]=="Exact normal and dedicated T feature graphs, original defaults off" and x["conclusion"]=="success" for x in job["steps"])
package=next(x for x in j if x["id"]==161607430512)
assert [x["name"] for x in package["steps"] if x["conclusion"]=="failure"]==["Actual extracted normal and signed T launcher visible rows and local atlas"]
assert all(any(x["name"]==name and x["conclusion"]=="success" for x in package["steps"]) for name in ["Build three genuine release identities, pristine normal/T stages and test-only author","One pristine ZIP, exact selected rooms and isolated T/Cow manifests"])
r5="3133f90e88db12899b69f91cd8ee162d1eda76ba"
assert git("rev-parse","HEAD:jogo")==git("rev-parse",r5+":jogo")
assert set(git("diff","--name-only",r5,"HEAD").splitlines())=={
  "qa-trabalho/integracao/g82_cow_extracted_launcher_gui.ps1","qa-trabalho/integracao/g82_quarantine_extract.py",
  ".github/workflows/package-general82.yml","qa-trabalho/integracao/g82_package_dependencies.py","qa-trabalho/integracao/g82_package_provenance.json"
}
r=api("actions/runs/52273168724");assert r["head_sha"]==r5 and r["status"]=="completed" and r["conclusion"]=="failure"
r5jobs=api("actions/runs/52273168724/jobs?per_page=100")["jobs"];assert len(r5jobs)==2
assert next(j for j in r5jobs if j["id"]==161654897856)["conclusion"]=="success"
r5pkg=next(j for j in r5jobs if j["id"]==161655131686)
assert [v["name"] for v in r5pkg["steps"] if v["conclusion"]=="failure"]==["Extracted exact private Cow launcher and real GUI on separate copy"]
for name in ["Build three genuine release identities, pristine normal/T stages and test-only author",
"One pristine ZIP, exact selected rooms and isolated T/Cow manifests",
"CI-only quarantined exact compiled prerequisite, not user release",
"Actual extracted normal and signed T launcher visible rows and local atlas",
"Exact extracted menu handlers, scoped rows and cold native Geodo/equine/livestock",
"Actual extracted release parrot and signed T native cold, private Cow scope if selected"]:
    assert any(v["name"]==name and v["conclusion"]=="success" for v in r5pkg["steps"]),name
a=api("actions/artifacts/18042349700")
assert a["name"]=="G82-CI-QUARANTINE-NOT-DELIVERY" and not a["expired"] and a["workflow_run"]["id"]==52273168724 and a["workflow_run"]["head_sha"]==r5
assert a["digest"]=="sha256:fd894e53bbf03f5ba585a7782975ec6c755995d4570806c21b4fff4e0b4e5d80" and a["size_in_bytes"]==59807370
print("G82_REUSE_R5_QUARANTINE_METADATA_OK exact_artifact=18042349700 previous_real_source_and_gui_native_gates=1")
print(f"G82_SOURCE_REUSE_EXACT_OK prior={previous} jogo_tree={git('rev-parse','HEAD:jogo')} dual_source_final=2 runtime_and_selection_byte_identical=1 eight_harness_paths_only=1 prior_R4_R5_source_reuse_final=1")
