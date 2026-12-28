"""CI-only quarantine: exact compiled stage and read-only proof inputs, NOT user release."""
import hashlib,json,os,shutil,subprocess,sys
from pathlib import Path
from g82_zip_verify import verify
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main(archive,extracted,runner,expiry,out):
    m=verify(extracted)
    assert m["fonte"]==os.environ["GITHUB_SHA"]
    assert archive.is_file() and runner.is_file()
    expected={"qa-endermite-root.txt","mundos/qa-endermite-nativo/meta.cfg","mundos/qa-endermite-nativo/mundo.dvxl","mundos/qa-endermite-nativo/qa-endermite-world.txt"}
    assert {p.relative_to(expiry).as_posix() for p in expiry.rglob("*") if p.is_file()}==expected
    out.mkdir()
    shutil.copy2(archive,out/"TechCraft-Geral-82.zip")
    shutil.copy2(runner,out/"MenuAuditRunner.exe")
    shutil.copytree(expiry,out/"endermite-expiry")
    files={p.relative_to(out).as_posix():sha(p) for p in out.rglob("*") if p.is_file()}
    assert files["TechCraft-Geral-82.zip"]==sha(archive) and files["MenuAuditRunner.exe"]==sha(runner)
    tree=subprocess.check_output(["git","rev-parse","HEAD:jogo"],encoding="utf-8").strip()
    manifest={"purpose":"CI_ONLY_QUARANTINE_NOT_USER_RELEASE","source":m["fonte"],"production_source":m["production_source"],"jogo_tree":tree,"run":int(os.environ["GITHUB_RUN_ID"]),"zip_sha256":sha(archive),"outer_manifest_sha256":sha(extracted/"versao-geral82.json"),"files":files}
    (out/"ci-prerequisite-manifest.json").write_text(json.dumps(manifest,indent=2),encoding="utf-8")
    print(f"G82_CI_QUARANTINE_OK source={manifest['source']} jogo_tree={tree} zip_sha={manifest['zip_sha256']} proof_files={len(files)} no_release=1")
if __name__=="__main__":main(*[Path(v).resolve() for v in sys.argv[1:6]])
