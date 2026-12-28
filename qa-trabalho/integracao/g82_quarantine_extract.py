"""Read-only reuse of exact R5 CI quarantine; never relabel the release archive.
Only exact same-repository artifact with verified metadata/raw SHA and all internal hashes.
"""
import hashlib,json,os,stat,subprocess,sys,zipfile
from pathlib import Path,PurePosixPath
from g82_zip_verify import verify
R5="3133f90e88db12899b69f91cd8ee162d1eda76ba"
PRODUCTION="5221573605ecaed7bea28852e49616f0ee2867bf"
TREE="1c47c77e208b2b93dbcae6337a6d2c090f29be1c"
RUN=52273168724;ARTIFACT=18042349700
DIGEST="fd894e53bbf03f5ba585a7782975ec6c755995d4570806c21b4fff4e0b4e5d80"
ZIP_SHA="c4f523f0a0a71801e2ba28329955b59f4a5b666adbd4007285c365a024acf765"
FILES={"TechCraft-Geral-82.zip","MenuAuditRunner.exe",
"endermite-expiry/qa-endermite-root.txt","endermite-expiry/mundos/qa-endermite-nativo/meta.cfg",
"endermite-expiry/mundos/qa-endermite-nativo/mundo.dvxl","endermite-expiry/mundos/qa-endermite-nativo/qa-endermite-world.txt"}
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def safe(z,root,exact=None,prefix=None):
    infos=z.infolist()
    names=[i.filename for i in infos if not i.is_dir()]
    assert len(names)==len(set(names))
    if exact is not None:assert set(names)==exact,names
    for i in infos:
        p=PurePosixPath(i.filename)
        assert not p.is_absolute() and not any(k in {"..","."} or ":" in k or "\\" in k for k in p.parts),i.filename
        assert not stat.S_ISLNK(i.external_attr>>16)
        if prefix:assert p.parts[0]==prefix
        if exact is not None and i.is_dir():assert any(v.startswith(i.filename) for v in exact)
    root.mkdir()
    z.extractall(root)
def main(download,prereq,out):
    endpoint=f"repos/DavidSantos-44/techcraft/actions/artifacts/{ARTIFACT}"
    info=json.loads(subprocess.check_output(["gh","api",endpoint],encoding="utf-8"))
    assert info["id"]==ARTIFACT and info["name"]=="G82-CI-QUARANTINE-NOT-DELIVERY" and not info["expired"]
    assert info["workflow_run"]["id"]==RUN and info["workflow_run"]["head_sha"]==R5
    assert info["size_in_bytes"]==59807370 and info["digest"]=="sha256:"+DIGEST
    with download.open("xb") as f:subprocess.check_call(["gh","api",endpoint+"/zip"],stdout=f)
    assert sha(download)==DIGEST and download.stat().st_size==59807370
    with zipfile.ZipFile(download) as z:safe(z,prereq,exact=FILES|{"ci-prerequisite-manifest.json"})
    m=json.loads((prereq/"ci-prerequisite-manifest.json").read_text(encoding="utf-8"))
    assert m["purpose"]=="CI_ONLY_QUARANTINE_NOT_USER_RELEASE" and m["source"]==R5
    assert m["production_source"]==PRODUCTION and m["jogo_tree"]==TREE and m["run"]==RUN
    assert set(m["files"])==FILES
    for key,value in m["files"].items():assert sha(prereq/key)==value,key
    assert m["zip_sha256"]==ZIP_SHA
    archive=prereq/"TechCraft-Geral-82.zip"
    assert sha(archive)==ZIP_SHA and archive.stat().st_size==41357930
    with zipfile.ZipFile(archive) as z:safe(z,out,prefix="TechCraft-Geral-82")
    stage=out/"TechCraft-Geral-82"
    manifest=verify(stage)
    assert manifest["fonte"]==R5 and manifest["production_source"]==PRODUCTION
    assert sha(stage/"versao-geral82.json")==m["outer_manifest_sha256"]
    assert len(manifest["normal_worlds"])==14 and manifest["cow_scope"] is not None
    assert sha(archive)==ZIP_SHA
    print(f"G82_QUARANTINE_REUSE_EXACT_OK archive_source={R5} jogo_tree={TREE} artifact={ARTIFACT} zip_sha={ZIP_SHA} inner_bytes={archive.stat().st_size} all_pristine_hashes=1 no_rebuild_or_relabel=1")
if __name__=="__main__":main(*[Path(v).resolve() for v in sys.argv[1:4]])
