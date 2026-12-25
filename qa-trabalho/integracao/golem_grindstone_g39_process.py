"""One G38 signed disposable T root; no packaged proof markers or user saves.

The reusable stage_rooms() adds only three explicitly enumerated native
scenes to an existing T staging root and returns optional manifest fields.
Production assembly must supply real prior rooms and sign the actual exe.
"""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path

CREATION=("qa-golem-create-root.txt","mundos/qa-criacao-golem/meta.cfg","mundos/qa-criacao-golem/mundo.dvxl","mundos/qa-criacao-golem/qa-golem-create-world.txt")
REPAIR=("qa-golem-repair-root.txt","mundos/qa-reparo-golem/meta.cfg","mundos/qa-reparo-golem/mundo.dvxl","mundos/qa-reparo-golem/qa-golem-repair-world.txt")
GRIND=("qa-grindstone-root.txt","mundos/qa-rebolo/meta.cfg","mundos/qa-rebolo/mundo.dvxl","mundos/qa-rebolo/qa-grindstone-world.txt","mundos/qa-rebolo/LEIA-TESTE.txt")
STATIC="golem-creation-manifest.sha256"

def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def put(path,raw):
    path.parent.mkdir(parents=True,exist_ok=True)
    with path.open("xb") as f:f.write(raw.encode("utf8") if isinstance(raw,str) else raw)
def real(path):
    if path.is_symlink() or getattr(path.lstat(),"st_file_attributes",0)&0x400:raise RuntimeError(f"Non-real path {path}")
def files(root):
    result=set()
    for p in root.rglob("*"):
        real(p)
        if p.is_file():result.add(p.relative_to(root).as_posix())
    return result
def stage_rooms(root,creation_stage,repair_stage,grind_stage):
    """Add known scenes to an already prepared, caller-owned disposable root.

    Existing valid repair room remains unmodified. Any other collision
    fails before copying; old worlds and root markers are never rewritten.
    No process-only markers, placeholder worlds, package or updater writes.
    """
    root=Path(root).resolve(strict=True)
    real(root);real(root/"mundos");real(root/"atualizador.txt")
    if root.name!="qa-end-nativo" or (root/"atualizador.txt").read_text().strip()!="off":raise RuntimeError("Dedicated T staging root required")
    all_before={p:sha(root/p) for p in files(root)}
    existing_repair=any((root/p).exists() for p in REPAIR)
    if existing_repair:
        if not all((root/p).is_file() for p in REPAIR):raise RuntimeError("Partial existing repair room")
        assert (root/REPAIR[0]).read_bytes()==b"TECHCRAFT QA GOLEM REPAIR ROOT 1\n"
        assert (root/REPAIR[3]).read_bytes()==b"TECHCRAFT QA GOLEM REPAIR WORLD 1\n"
    paths=list(CREATION)+list(GRIND)+([] if existing_repair else list(REPAIR))
    if any((root/p).exists() for p in paths+[STATIC]):raise RuntimeError("T stage collision")
    for folder in ("mundos/qa-criacao-golem","mundos/qa-rebolo")+( () if existing_repair else ("mundos/qa-reparo-golem",)):
        if (root/folder).exists():raise RuntimeError("Scene directory collision")
    with tempfile.TemporaryDirectory(prefix="tc-native-rooms-",dir=root.parent) as temp:
        scratch=Path(temp).resolve()
        staged=[]
        for tool,sub,wanted in [(creation_stage,"creation",CREATION),(grind_stage,"grind",GRIND)]+([] if existing_repair else [(repair_stage,"repair",REPAIR)]):
            target=scratch/sub
            subprocess.run([str(Path(tool).resolve(strict=True)),str(target)],check=True,timeout=120)
            if files(target)!=set(wanted):raise RuntimeError(f"Unexpected native stage {sub}")
            staged.extend((target,p) for p in wanted)
        hashes={p:sha(target/p) for target,p in staged}
        added=[]
        try:
            for target,p in staged:
                dest=root/p
                put(dest,(target/p).read_bytes());added.append(dest)
                assert sha(dest)==hashes[p]==sha(target/p)
            rows="".join(f"{hashes[p]}  {p}\n" for p in sorted(CREATION))
            put(root/STATIC,rows);added.append(root/STATIC)
            assert all(sha(root/p)==h for p,h in all_before.items())
        except Exception:
            for f in reversed(added):f.unlink(missing_ok=True)
            for folder in ("qa-criacao-golem","qa-rebolo","qa-reparo-golem"):
                if folder=="qa-reparo-golem" and existing_repair:continue
                try:(root/"mundos"/folder).rmdir()
                except OSError:pass
            raise
    return {"qa_golem_creation":True,"golem_creation_manifest_sha256":sha(root/STATIC),"qa_grindstone_room":True}

def main():
    p=argparse.ArgumentParser()
    for name in ("exe","creation-stage","repair-stage","grind-stage"):p.add_argument("--"+name,required=True,type=Path)
    p.add_argument("--source",required=True);p.add_argument("--version",choices=[38,39,40,41,42],type=int,default=39);a=p.parse_args()
    assert len(a.source)==40 and all(c in "0123456789abcdef" for c in a.source)
    with tempfile.TemporaryDirectory(prefix="tc-g38-shared-t-") as tmp:
        package=Path(tmp).resolve();exe=package/("TechCraft.exe" if os.name=="nt" else "TechCraft")
        shutil.copy2(a.exe.resolve(strict=True),exe);digest=sha(exe)
        root=package/"qa-end-nativo";root.mkdir()
        put(root/"atualizador.txt","off\n")
        # Existing signed prior profile markers: selector-only synthetic
        # neighbors in CI, never emitted by stage_rooms or shipped.
        for slug in ("qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural","qa-pearl-clock","qa-mansao-nativa",
                     "qa-agouro-compartilhado","qa-feather-falling","qa-reparo-armadura-lobo","qa-rod-fishing","qa-bola-de-neve"):
            for name in ("meta.cfg","mundo.dvxl"):put(root/"mundos"/slug/name,"selector fixture only\n")
        for slug in ("qa-feather-falling","qa-rod-fishing"):put(root/"mundos"/slug/"LEIA-TESTE.txt","selector fixture only\n")
        markers={
          "qa-astra-root.txt":"TECHCRAFT QA ASTRA ROOT 1\n","qa-end-procedural.txt":"TECHCRAFT QA END PROCEDURAL 1\n",
          "qa-pearl-root.txt":"TECHCRAFT QA PEARL ROOT 1\n","mundos/qa-pearl-clock/qa-pearl-world.txt":"TECHCRAFT QA PEARL ROOM 1\n",
          "qa-omen-app-root.txt":"TECHCRAFT QA OMEN APP ROOT 1\n","mundos/qa-agouro-compartilhado/qa-omen-app-world.txt":"TECHCRAFT QA OMEN APP WORLD 1\n",
          "qa-feather-root.txt":"TECHCRAFT QA FEATHER ROOT 1\n","mundos/qa-feather-falling/qa-feather-room.txt":"TECHCRAFT QA FEATHER ROOM 1\nseed=291211\n",
          "qa-wolf-repair-root.txt":"TECHCRAFT QA WOLF REPAIR ROOT 1\n","mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt":"TECHCRAFT QA WOLF REPAIR WORLD 1\n",
          "qa-rod-root.txt":"TECHCRAFT QA ROD ROOT 1\n","mundos/qa-rod-fishing/qa-rod-room.txt":"TECHCRAFT QA ROD ROOM 1\nseed=291212\n",
          "qa-snowball-root.txt":"TECHCRAFT QA SNOWBALL ROOT 1\n","mundos/qa-bola-de-neve/qa-snowball-world.txt":"TECHCRAFT QA SNOWBALL ROOM 1\n"
        }
        for p,v in markers.items():put(root/p,v)
        prior={p:sha(root/p) for p in files(root)}
        caps=stage_rooms(root,a.creation_stage,a.repair_stage,a.grind_stage)
        staged={p:sha(root/p) for p in files(root)}
        try:stage_rooms(root,a.creation_stage,a.repair_stage,a.grind_stage)
        except RuntimeError:pass
        else:raise AssertionError("Repeated stage accepted")
        assert all(sha(root/p)==h for p,h in staged.items())
        assert not any((root/p).exists() for p in ("golem-creation-process-only.txt","qa-grindstone-process-proof.txt"))
        base={"tipo":f"previa-geral-{a.version}","fonte":a.source,"sha256":digest}
        manifest=package/"previa-manifesto.json"
        def mf(extra):manifest.write_text(json.dumps(base|extra),encoding="utf8")
        mf(caps)
        def marker(mode,relative):return f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo=previa-geral-{a.version}\nsource={a.source}\nexe_sha256={digest}\nrelative={relative}"
        put(root/"techcraft-geral-root.txt",marker("T","qa-end-nativo"))
        jar=package/"identity-only.jar";put(jar,b"synthetic identity; no assets")
        clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        env=clean|dict(TECHCRAFT_UPDATE_URL="off",TECHCRAFT_JAVA_REF=str(jar),TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        t=env|dict(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
            TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),
            TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1")
        normal=package/"mundo-livre";put(normal/"atualizador.txt","off\n");(normal/"mundos").mkdir()
        put(normal/"techcraft-geral-root.txt",marker("N","mundo-livre"))
        n=env|dict(TECHCRAFT_GERAL_LAUNCH_MODE="N",TECHCRAFT_GERAL_LAUNCH_ROOT=str(normal),
                   TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
        golem="--techcraft-qa-golem-creation-probe";grind="--techcraft-qa-grindstone-probe";check="--techcraft-launch-root-check"
        def run(arg,ok,mark,cwd=root,e=t):
            proc=subprocess.run([str(exe),arg],cwd=cwd,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,encoding="utf8",errors="replace",timeout=180)
            print(proc.stdout,flush=True);assert (proc.returncode==0)==ok and mark in proc.stdout,(arg,proc.returncode,proc.stdout)
            return proc.stdout
        for arg,msg in ((golem,"GOLEM_CREATION_PROCESS_REFUSED"),(grind,"Grindstone exact T required")):
            run(arg,False,msg,normal,n);run(arg,False,msg,package,env)
        run(check,True,"GOLEM_CREATION_RUNTIME_ROOT_OK active=0",normal,n)
        mf({})
        run(golem,False,"requires explicit Geral37/38 T capability")
        run(grind,False,"Grindstone exact T required")
        mf({k:v for k,v in caps.items() if k!="qa_grindstone_room"})
        run(golem,False,"disposable copy marker")
        run(grind,False,"Grindstone exact T required")
        mf({"qa_grindstone_room":True})
        run(golem,False,"requires explicit Geral37/38 T capability")
        run(grind,False,"Dedicated disposable")
        mf(caps|{"golem_creation_manifest_sha256":"a"*64});run(check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest");mf(caps)
        marker_path=root/GRIND[3];raw=marker_path.read_bytes();marker_path.write_bytes(raw.replace(b"93031",b"93030"))
        run(check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Marker");marker_path.write_bytes(raw)
        run(check,True,"GOLEM_CREATION_RUNTIME_ROOT_OK active=1")
        if os.name=="nt":
            # Validate the same PS launcher helper with the promoted
            # single-exe manifest, not merely the Rust selector.
            binder=(Path(__file__).resolve().parents[2]/"jogo/qa/visual-b/Liga-Raiz-Geral.ps1").resolve(strict=True)
            ps=package/"check-binder.ps1"
            put(ps, """param($Binder,$Package,$Exe,$Root)
$ErrorActionPreference='Stop'
. $Binder
Set-GeralLaunchRoot $Package $Exe $Root 'T'
Write-Output 'G38_SHARED_PS_BINDER_OK'
""")
            out=subprocess.run(["pwsh","-NoProfile","-File",str(ps),str(binder),str(package),str(exe),str(root)],env=t,capture_output=True,text=True,timeout=90)
            print(out.stdout,out.stderr)
            assert out.returncode==0 and "G38_SHARED_PS_BINDER_OK" in out.stdout
        run(golem,False,"disposable copy marker");run(grind,False,"Dedicated disposable")
        assert all(sha(root/p)==h for p,h in staged.items())
        put(root/"golem-creation-process-only.txt","TECHCRAFT GOLEM CREATION PROCESS COPY 1\n")
        put(root/"qa-grindstone-process-proof.txt","TECHCRAFT GRINDSTONE DISPOSABLE PROCESS PROOF 1\n")
        out=run(golem,True,"GOLEM_G38_ACTUAL_PROCESS_OK")
        assert "GOLEM_G38_SHARED_ROOM_SWITCH_OK same_app=1 golem_released=1 grindstone_active=1 both_native_unchanged=1" in out
        assert sha(root/CREATION[2])!=staged[CREATION[2]] and sha(root/GRIND[2])==staged[GRIND[2]]
        saved_golem=sha(root/CREATION[2])
        run(grind,True,"GRINDSTONE_RUNTIME_PROCESS_OK")
        assert sha(root/GRIND[2])!=staged[GRIND[2]] and sha(root/CREATION[2])==saved_golem
        run(grind,False,"Fresh initial fixture required")
        assert sha(root/REPAIR[2])==staged[REPAIR[2]] and sha(root/STATIC)==staged[STATIC]
        assert all(sha(root/p)==h for p,h in prior.items())
        # Independent reusable assembly witness: an already prepared prior
        # repair room is carried through unchanged, not overwritten.
        carry=package/"preserve-prior"/"qa-end-nativo";carry.parent.mkdir()
        subprocess.run([str(a.repair_stage.resolve(strict=True)),str(carry)],check=True,timeout=120)
        put(carry/"atualizador.txt","off\n")
        prior_repair={p:sha(carry/p) for p in REPAIR}
        cc=stage_rooms(carry,a.creation_stage,a.repair_stage,a.grind_stage)
        assert cc["qa_golem_creation"] and cc["qa_grindstone_room"] and all(sha(carry/p)==h for p,h in prior_repair.items())
        print("G38_SHARED_T_PROCESS_OK two_rooms=1 same_app_switch=1 native_reopens=2 capability_independent=2 normal_off=2 standalone_off=2 tamper_refused=2 no_probe_stage=1 repeated_stage_refused=1 old_neighbors_unchanged=1 repair_unchanged=1 existing_repair_unchanged=1")
if __name__=="__main__":main()
