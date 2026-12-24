"""One new disposable T room + actual executable proof; no assets or user saves."""
from pathlib import Path
import argparse, hashlib, json, os, shutil, subprocess, tempfile

def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()
def write(path: Path, text: str):
    with path.open("x", encoding="utf-8", newline="\n") as f:
        f.write(text)
def run(exe: Path, root: Path, jar: Path, arg: str, t: bool=True, ok: bool=True):
    env={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
    if t:
        env.update(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
            TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),
            TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",
            TECHCRAFT_QA_ICONES="1",TECHCRAFT_JAVA_REF=str(jar))
    proc=subprocess.run([str(exe),arg],cwd=root,env=env,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=180)
    print(proc.stdout,end="");print(proc.stderr,end="")
    if (proc.returncode==0)!=ok:raise RuntimeError(f"unexpected exit {proc.returncode} for {arg} T={t}")
    return proc.stdout+proc.stderr

def check_manifest(root: Path):
    manifest=json.loads((root/"qa-feather-copy-manifest.json").read_text("utf-8"))
    assert manifest["schema"]==1 and manifest["room"]=="qa-feather-falling"
    expected={"qa-feather-root.txt","mundos/qa-feather-falling/mundo.dvxl","mundos/qa-feather-falling/meta.cfg",
        "mundos/qa-feather-falling/qa-feather-room.txt","mundos/qa-feather-falling/LEIA-TESTE.txt"}
    assert len(manifest["files"])==5 and {v["path"] for v in manifest["files"]}==expected
    for f in manifest["files"]:
        path=root/f["path"]
        assert path.is_file() and not path.is_symlink() and path.stat().st_size==f["bytes"] and sha(path)==f["sha256"]
    return manifest

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--exe",required=True,type=Path)
    parser.add_argument("--source",required=True)
    parser.add_argument("--out",required=True,type=Path)
    args=parser.parse_args()
    assert len(args.source)==40 and all(c in "0123456789abcdef" for c in args.source)
    exe_source=args.exe.resolve(strict=True); assert not args.out.exists()
    with tempfile.TemporaryDirectory(prefix="tc-feather-runtime-") as tmp:
        package=Path(tmp).resolve()/"prepared";package.mkdir()
        exe=package/("jogo-qa.exe" if os.name=="nt" else "jogo-qa");shutil.copy2(exe_source,exe)
        exe_hash=sha(exe)
        root=package/"qa-end-nativo";(root/"mundos").mkdir(parents=True)
        write(package/"previa-manifesto.json",json.dumps({"tipo":"previa-geral-30","fonte":args.source,"sha256":"0"*64,"sha256_qa":exe_hash}))
        write(root/"techcraft-geral-root.txt",f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-30\nsource={args.source}\nexe_sha256={exe_hash}\nrelative=qa-end-nativo")
        write(root/"atualizador.txt","off\n")
        write(root/"qa-astra-root.txt","TECHCRAFT QA ASTRA ROOT 1\n")
        write(root/"qa-end-procedural.txt","TECHCRAFT QA END PROCEDURAL 1\n")
        for slug in ("qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural"):
            d=root/"mundos"/slug;d.mkdir()
            write(d/"meta.cfg","synthetic launch identity only\n");write(d/"mundo.dvxl","synthetic launch identity only\n")
        jar=package/"synthetic-launch-identity.jar";write(jar,"identity only; no assets")
        output=run(exe,root,jar,"--techcraft-qa-feather-prepare")
        assert "FEATHER_RUNTIME_STAGE_OK seed=291211 boots=4 pearls=16 files=5 new_room=1 copy_manifest=1" in output
        manifest=check_manifest(root);old_manifest=(root/"qa-feather-copy-manifest.json").read_bytes()
        run(exe,root,jar,"--techcraft-qa-feather-prepare",ok=False)
        assert check_manifest(root)==manifest and (root/"qa-feather-copy-manifest.json").read_bytes()==old_manifest
        # Probe only a fresh physical copy; prepared source never modified.
        probe=Path(tmp).resolve()/"probe";shutil.copytree(package,probe)
        proot=probe/"qa-end-nativo";pexe=probe/exe.name;pjar=probe/jar.name
        save=proot/"mundos/qa-feather-falling/mundo.dvxl";before=sha(save)
        run(pexe,proot,pjar,"--techcraft-qa-feather-probe",t=False,ok=False)
        assert sha(save)==before
        marker=proot/"mundos/qa-feather-falling/qa-feather-room.txt";signed=marker.read_bytes()
        marker.write_bytes(b"wrong marker")
        run(pexe,proot,pjar,"--techcraft-qa-feather-probe",ok=False)
        assert sha(save)==before
        marker.write_bytes(signed)
        output=run(pexe,proot,pjar,"--techcraft-qa-feather-probe")
        assert "FEATHER_RUNTIME_PROCESS_OK T=1 equip=4 unequip=3 menu_reopen=8 landing=4 pearl=1 shared_window=1 tick10=1 wear=0 marker_refused=1 wrong_slot=1 portals_refused=2 legacy_reader_refused=4 final_health=4.40" in output
        assert sha(save)!=before and check_manifest(root)==manifest
        out=args.out.resolve();out.mkdir(parents=True,exist_ok=False)
        for f in manifest["files"]:
            d=out/f["path"];d.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(root/f["path"],d)
        shutil.copy2(root/"qa-feather-copy-manifest.json",out/"qa-feather-copy-manifest.json")
        assert check_manifest(out)==manifest
        print("FEATHER_RUNTIME_COPY_OK files=5 source_unchanged=1 prepare_repeat_refused=1 normal_refused=1 wrong_marker_refused=1 probe_copy=1")
if __name__=="__main__":main()
