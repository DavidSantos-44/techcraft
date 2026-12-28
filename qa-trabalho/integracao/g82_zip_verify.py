"""One ZIP, exact internal root/file hashes and no source/third-party assets."""
import hashlib,json,stat,sys,zipfile
from pathlib import Path,PurePosixPath
from g82_package_stage import inventory
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def verify(root):
    m=json.loads((root/"versao-geral82.json").read_text(encoding="utf-8"))
    actual=inventory(root);del actual["versao-geral82.json"];assert actual==m["files"]
    assert m["tipo"]=="previa-geral-82" and m["atualizador"]=="off"
    assert sha(root/"TechCraft.exe")==m["normal_exe_sha256"]
    assert set(p.name for p in (root/"mundos").iterdir())==set(m["normal_worlds"])
    t=root/"Morcego-T";tm=json.loads((t/"previa-manifesto.json").read_text(encoding="utf-8"))
    assert tm["tipo"]=="previa-geral-46" and tm["fonte"]==m["fonte"] and tm["mundos"]==3
    assert sha(t/"techcraft-morcego-t.exe")==tm["sha256"]==m["t_scope"]["exe_sha256"]
    assert sha(t/"recovery-identity.exe")==tm["sha256_recovery"]==m["t_scope"]["recovery_sha256"]
    assert sha(t/"previa-manifesto.json")==m["t_scope"]["manifest_sha256"]
    assert set(p.name for p in (t/"qa-end-nativo"/"mundos").iterdir())=={"qa-morcego-nativo","qa-endermite-nativo"}
    roots=[root,t/"qa-end-nativo"]
    if m["cow_scope"]:
        c=root/"Vaca-QA";roots.append(c);assert sha(c/"techcraft-cow-qa.exe")==m["cow_scope"]["exe_sha256"]
        assert sha(c/"qa-normal-cow-manifest.txt")==m["cow_scope"]["manifest_sha256"]
        assert set(p.name for p in (c/"mundos").iterdir())=={"qa-vaca-normal"}
    else:assert not (root/"Vaca-QA").exists()
    for p in roots:assert (p/"atualizador.txt").read_text(encoding="ascii").strip()=="off"
    assert sum(k.lower().endswith(".exe") for k in actual)==3+bool(m["cow_scope"])
    return m
def main(stage,archive,out):
    m=verify(stage)
    assert not archive.exists() and not out.exists()
    with zipfile.ZipFile(archive,"x",zipfile.ZIP_DEFLATED,compresslevel=6) as z:
        for p in sorted(stage.rglob("*")):
            if p.is_file():z.write(p,stage.name+"/"+p.relative_to(stage).as_posix())
    out.mkdir()
    with zipfile.ZipFile(archive) as z:
        names=z.namelist();assert len(names)==len(set(names))
        for info in z.infolist():
            p=PurePosixPath(info.filename)
            assert not p.is_absolute() and p.parts[0]==stage.name and not any(x in {"..","."} for x in p.parts)
            assert not stat.S_ISLNK(info.external_attr>>16)
        z.extractall(out)
    assert verify(out/stage.name)==m
    print(f"G82_EXACT_ZIP_OK bytes={archive.stat().st_size} sha256={sha(archive)} normal_worlds={len(m['normal_worlds'])} T_worlds=2 Cow={int(bool(m['cow_scope']))} no_media=1")
if __name__=="__main__":main(*[Path(v).resolve() for v in sys.argv[1:4]])
