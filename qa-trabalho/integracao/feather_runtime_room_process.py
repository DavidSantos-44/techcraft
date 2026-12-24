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

def check_manifest(root: Path, rod=False):
    kind="rod" if rod else "feather";room="qa-rod-fishing" if rod else "qa-feather-falling"
    manifest=json.loads((root/f"qa-{kind}-copy-manifest.json").read_text("utf-8"))
    assert manifest["schema"]==1 and manifest["room"]==room
    expected={f"qa-{kind}-root.txt",f"mundos/{room}/mundo.dvxl",f"mundos/{room}/meta.cfg",
        f"mundos/{room}/qa-{kind}-room.txt",f"mundos/{room}/LEIA-TESTE.txt"}
    assert len(manifest["files"])==5 and {v["path"] for v in manifest["files"]}==expected
    for f in manifest["files"]:
        path=root/f["path"]
        assert path.is_file() and not path.is_symlink() and path.stat().st_size==f["bytes"] and sha(path)==f["sha256"]
    return manifest

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--exe",required=True,type=Path)
    parser.add_argument("--stage-exe",required=True,type=Path)
    parser.add_argument("--rod-stage-exe",type=Path)
    parser.add_argument("--rod-out",type=Path)
    parser.add_argument("--snowball-scope",action="store_true")
    parser.add_argument("--g32-extended",action="store_true")
    parser.add_argument("--source",required=True)
    parser.add_argument("--out",required=True,type=Path)
    args=parser.parse_args()
    assert len(args.source)==40 and all(c in "0123456789abcdef" for c in args.source)
    exe_source=args.exe.resolve(strict=True);stage_exe=args.stage_exe.resolve(strict=True); assert not args.out.exists()
    assert bool(args.rod_stage_exe)==bool(args.rod_out)
    if args.rod_out:assert not args.rod_out.exists()
    with tempfile.TemporaryDirectory(prefix="tc-feather-runtime-") as tmp:
        package=Path(tmp).resolve()/"prepared";package.mkdir()
        exe=package/("jogo-qa.exe" if os.name=="nt" else "jogo-qa");shutil.copy2(exe_source,exe)
        exe_hash=sha(exe)
        root=package/"qa-end-nativo";(root/"mundos").mkdir(parents=True)
        kind="previa-geral-32" if args.g32_extended else "previa-geral-31"
        identity={"tipo":kind,"fonte":args.source,"sha256":"0"*64,"sha256_qa":exe_hash,"qa_golem_repair":True,"qa_omen_app":True,"qa_feather_room":True,"qa_wolf_care":True}
        if args.rod_stage_exe:identity["qa_rod_room"]=True
        if args.snowball_scope:identity["qa_snowball_room"]=True
        if args.g32_extended:
            assert args.rod_stage_exe and args.snowball_scope
            identity.update(qa_rod_extended_loot=True,qa_wolf_absorption=True)
        write(package/"previa-manifesto.json",json.dumps(identity))
        write(root/"techcraft-geral-root.txt",f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo={kind}\nsource={args.source}\nexe_sha256={exe_hash}\nrelative=qa-end-nativo")
        write(root/"atualizador.txt","off\n")
        write(root/"qa-astra-root.txt","TECHCRAFT QA ASTRA ROOT 1\n")
        write(root/"qa-end-procedural.txt","TECHCRAFT QA END PROCEDURAL 1\n")
        for slug in ("qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural","qa-pearl-clock","qa-mansao-nativa","qa-reparo-golem","qa-agouro-compartilhado","qa-reparo-armadura-lobo"):
            d=root/"mundos"/slug;d.mkdir()
            write(d/"meta.cfg","synthetic launch identity only\n");write(d/"mundo.dvxl","synthetic launch identity only\n")
        jar=package/"synthetic-launch-identity.jar";write(jar,"identity only; no assets")
        for name,contents in [
            ("qa-pearl-root.txt","TECHCRAFT QA PEARL ROOT 1\n"),
            ("mundos/qa-pearl-clock/qa-pearl-world.txt","TECHCRAFT QA PEARL ROOM 1\n"),
            ("qa-golem-repair-root.txt","TECHCRAFT QA GOLEM REPAIR ROOT 1\n"),
            ("mundos/qa-reparo-golem/qa-golem-repair-world.txt","TECHCRAFT QA GOLEM REPAIR WORLD 1\n"),
            ("qa-omen-app-root.txt","TECHCRAFT QA OMEN APP ROOT 1\n"),
            ("mundos/qa-agouro-compartilhado/qa-omen-app-world.txt","TECHCRAFT QA OMEN APP WORLD 1\n"),
            ("qa-wolf-repair-root.txt","TECHCRAFT QA WOLF REPAIR ROOT 1\n"),
            ("mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt","TECHCRAFT QA WOLF REPAIR WORLD 1\n"),
        ]:write(root/name,contents)
        if args.snowball_scope:
            d=root/"mundos"/"qa-bola-de-neve";d.mkdir()
            write(d/"meta.cfg","synthetic launch identity only\n");write(d/"mundo.dvxl","synthetic launch identity only\n")
            write(root/"qa-snowball-root.txt","TECHCRAFT QA SNOWBALL ROOT 1\n")
            write(d/"qa-snowball-world.txt","TECHCRAFT QA SNOWBALL ROOM 1\n")
        stage=Path(tmp).resolve()/"stage"
        output=subprocess.run([str(stage_exe),str(stage)],capture_output=True,text=True,check=True,timeout=180).stdout
        print(output,end="")
        assert "FEATHER_RUNTIME_STAGE_OK seed=291211 boots=4 pearls=16 files=5 new_room=1 copy_manifest=1" in output
        manifest=check_manifest(stage);old_manifest=(stage/"qa-feather-copy-manifest.json").read_bytes()
        repeat=subprocess.run([str(stage_exe),str(stage)],capture_output=True,timeout=180)
        assert repeat.returncode!=0 and check_manifest(stage)==manifest and (stage/"qa-feather-copy-manifest.json").read_bytes()==old_manifest
        for row in manifest["files"]:
            dst=root/row["path"];dst.parent.mkdir(parents=True,exist_ok=True);assert not dst.exists();shutil.copy2(stage/row["path"],dst)
        shutil.copy2(stage/"qa-feather-copy-manifest.json",root/"qa-feather-copy-manifest.json")
        assert check_manifest(root)==manifest
        if args.rod_stage_exe:
            rod_stage=Path(tmp).resolve()/"rod-stage"
            output=subprocess.run([str(args.rod_stage_exe.resolve(strict=True)),str(rod_stage)],capture_output=True,text=True,check=True,timeout=180).stdout;print(output,end="")
            assert "ROD_RUNTIME_STAGE_OK seed=291212 rods=6 reserve=1 pool=1 files=5 new_room=1 copy_manifest=1" in output
            rod_manifest=check_manifest(rod_stage,True);rod_original=(rod_stage/"qa-rod-copy-manifest.json").read_bytes()
            repeat=subprocess.run([str(args.rod_stage_exe.resolve(strict=True)),str(rod_stage)],capture_output=True,timeout=180)
            assert repeat.returncode!=0 and check_manifest(rod_stage,True)==rod_manifest and (rod_stage/"qa-rod-copy-manifest.json").read_bytes()==rod_original
            for row in rod_manifest["files"]:
                dst=root/row["path"];dst.parent.mkdir(parents=True,exist_ok=True);assert not dst.exists();shutil.copy2(rod_stage/row["path"],dst)
            shutil.copy2(rod_stage/"qa-rod-copy-manifest.json",root/"qa-rod-copy-manifest.json")
            assert check_manifest(root,True)==rod_manifest
        # Probe only a fresh physical copy; prepared source never modified.
        probe=Path(tmp).resolve()/"probe";shutil.copytree(package,probe)
        proot=probe/"qa-end-nativo";pexe=probe/exe.name;pjar=probe/jar.name
        save=proot/"mundos/qa-feather-falling/mundo.dvxl";before=sha(save)
        run(pexe,proot,pjar,"--techcraft-qa-feather-probe",t=False,ok=False)
        assert sha(save)==before
        # Direct generic T request with exact executable/room hashes is
        # insufficient when capability absent. Refuse before App opens.
        m=probe/"previa-manifesto.json";original=m.read_bytes();data=json.loads(original)
        del data["qa_feather_room"];data.pop("qa_rod_room",None);data.pop("qa_rod_extended_loot",None);m.write_text(json.dumps(data),encoding="utf8")
        assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Flags" in run(pexe,proot,pjar,"--techcraft-qa-feather-probe",ok=False)
        assert sha(save)==before;m.write_bytes(original)

        marker=proot/"mundos/qa-feather-falling/qa-feather-room.txt";signed=marker.read_bytes()
        marker.write_bytes(b"wrong marker")
        run(pexe,proot,pjar,"--techcraft-qa-feather-probe",ok=False)
        assert sha(save)==before
        marker.write_bytes(signed)
        output=run(pexe,proot,pjar,"--techcraft-qa-feather-probe")
        assert "FEATHER_RUNTIME_PROCESS_OK T=1 equip=4 unequip=3 menu_reopen=8 landing=4 pearl=1 shared_window=1 tick10=1 wear=0 marker_refused=1 wrong_slot=1 portals_refused=2 legacy_reader_refused=4 final_health=4.40" in output
        assert sha(save)!=before and check_manifest(root)==manifest and check_manifest(stage)==manifest
        out=args.out.resolve();out.mkdir(parents=True,exist_ok=False)
        for f in manifest["files"]:
            d=out/f["path"];d.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(root/f["path"],d)
        shutil.copy2(root/"qa-feather-copy-manifest.json",out/"qa-feather-copy-manifest.json")
        assert check_manifest(out)==manifest
        print("FEATHER_RUNTIME_COPY_OK files=5 source_unchanged=1 prepare_repeat_refused=1 normal_refused=1 wrong_marker_refused=1 probe_copy=1 generic_T_refused=1 golem_omen_markers=1")
        if args.rod_stage_exe:
            import re
            rod_probe=Path(tmp).resolve()/"rod-probe";shutil.copytree(package,rod_probe)
            rroot=rod_probe/"qa-end-nativo";rexe=rod_probe/exe.name;rjar=rod_probe/jar.name
            rsave=rroot/"mundos/qa-rod-fishing/mundo.dvxl";before=sha(rsave)
            run(rexe,rroot,rjar,"--techcraft-qa-rod-probe",t=False,ok=False)
            m=rod_probe/"previa-manifesto.json";orig=m.read_bytes();data=json.loads(orig);del data["qa_rod_room"];data.pop("qa_rod_extended_loot",None);m.write_text(json.dumps(data),encoding="utf8")
            assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Flags" in run(rexe,rroot,rjar,"--techcraft-qa-rod-probe",ok=False)
            assert sha(rsave)==before;m.write_bytes(orig)
            if args.g32_extended:
                data=json.loads(orig);del data["qa_rod_extended_loot"];m.write_text(json.dumps(data),encoding="utf8")
                assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Flags" in run(rexe,rroot,rjar,"--techcraft-qa-rod-probe",ok=False)
                assert sha(rsave)==before;m.write_bytes(orig)
                print("GERAL32_ROD_NEW_CAP_NEGATIVE_OK absent=1 no_save=1")
            marker=rroot/"mundos/qa-rod-fishing/qa-rod-room.txt";old=marker.read_bytes();marker.write_bytes(b"wrong marker")
            assert "TECHCRAFT_LAUNCH_ROOT_REFUSED Marker" in run(rexe,rroot,rjar,"--techcraft-qa-rod-probe",ok=False)
            assert sha(rsave)==before;marker.write_bytes(old)
            output=run(rexe,rroot,rjar,"--techcraft-qa-rod-probe")
            assert re.search(r"ROD_RUNTIME_LOOT_SCOPE_OK attempts=([1-9]|1[0-9]|2[0-4]) unresolved=1 no_debit=1 reserve_named_unbreaking=1",output)
            x=re.search(r"ROD_RUNTIME_PROCESS_OK T=1 casts=6 caught=(\d+) unresolved=(\d+) typed_xp=(\d+) normal=1 menu_reopen=7 active_hook_cancel=1 name_wear_exact=1 cross_room_refused=2 legacy_reader_refused=2 rng_sequence_claim=0",output)
            assert x and int(x[1])+int(x[2])==6 and int(x[1])>0 and int(x[3])>=int(x[1])
            assert sha(rsave)!=before and check_manifest(rroot)==manifest and check_manifest(root,True)==rod_manifest and check_manifest(rod_stage,True)==rod_manifest
            rout=args.rod_out.resolve();rout.mkdir(parents=True,exist_ok=False)
            for row in rod_manifest["files"]:
                d=rout/row["path"];d.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(rod_stage/row["path"],d)
            shutil.copy2(rod_stage/"qa-rod-copy-manifest.json",rout/"qa-rod-copy-manifest.json")
            assert check_manifest(rout,True)==rod_manifest
            print("ROD_RUNTIME_COPY_OK files=5 source_unchanged=1 repeat_refused=1 normal_refused=1 generic_T_refused=1 wrong_marker_refused=1 feather_unchanged=1")

if __name__=="__main__":main()
