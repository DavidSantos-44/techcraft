"""G37 actual native Golem creation on a disposable signed copy only."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

FILES=("qa-golem-create-root.txt","mundos/qa-criacao-golem/meta.cfg",
       "mundos/qa-criacao-golem/mundo.dvxl","mundos/qa-criacao-golem/qa-golem-create-world.txt")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def put(path,raw):
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_bytes(raw.encode("utf8") if isinstance(raw,str) else raw)
def run(exe,root,env,arg,ok,mark):
    p=subprocess.run([str(exe),arg],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                     encoding="utf8",errors="replace",timeout=180)
    print(p.stdout,flush=True)
    assert (p.returncode==0)==ok and mark in p.stdout,(p.returncode,arg,p.stdout)
def main():
    p=argparse.ArgumentParser()
    p.add_argument("--exe",required=True,type=Path);p.add_argument("--creation-stage",required=True,type=Path)
    p.add_argument("--repair-stage",required=True,type=Path);p.add_argument("--source",required=True)
    a=p.parse_args();assert len(a.source)==40 and all(c in "0123456789abcdef" for c in a.source)
    with tempfile.TemporaryDirectory(prefix="tc-g37-created-") as tmp:
        base=Path(tmp).resolve();package=base/"package";package.mkdir()
        exe=package/("TechCraft.exe" if os.name=="nt" else "TechCraft");shutil.copy2(a.exe.resolve(strict=True),exe)
        root=package/"qa-end-nativo";repair=base/"repair"
        for tool,target,mark in [(a.creation_stage,root,"GOLEM_CREATION_PREPARE_OK"),(a.repair_stage,repair,"GOLEM_REPAIR_STAGE_OK")]:
            r=subprocess.run([str(tool.resolve(strict=True)),str(target)],capture_output=True,text=True,check=True,timeout=180)
            print(r.stdout,flush=True);assert mark in r.stdout
        assert {f.relative_to(root).as_posix() for f in root.rglob("*") if f.is_file()}==set(FILES)
        shutil.copy2(repair/"qa-golem-repair-root.txt",root/"qa-golem-repair-root.txt")
        shutil.copytree(repair/"mundos/qa-reparo-golem",root/"mundos/qa-reparo-golem")
        control=root/"mundos/qa-reparo-golem/mundo.dvxl";control_sha=sha(control)
        before={f:sha(root/f) for f in FILES};save=root/FILES[2]
        stat=root/"golem-creation-manifest.sha256";put(stat,"".join(f"{before[f]}  {f}\n" for f in sorted(FILES)))
        put(root/"atualizador.txt","off\n")
        for slug in ("qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural","qa-pearl-clock","qa-mansao-nativa",
                     "qa-agouro-compartilhado","qa-feather-falling","qa-reparo-armadura-lobo","qa-rod-fishing","qa-bola-de-neve"):
            d=root/"mundos"/slug;put(d/"meta.cfg","selector fixture only\n");put(d/"mundo.dvxl","selector fixture only\n")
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
        for f,v in markers.items():put(root/f,v)
        ident={"tipo":"previa-geral-37","fonte":a.source,"sha256":sha(exe),
               "qa_golem_creation":True,"golem_creation_manifest_sha256":sha(stat)}
        mf=package/"previa-manifesto.json";put(mf,json.dumps(ident))
        put(root/"techcraft-geral-root.txt",f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-37\nsource={a.source}\nexe_sha256={sha(exe)}\nrelative=qa-end-nativo")
        jar=package/"synthetic.jar"
        with zipfile.ZipFile(jar,"w") as z:z.writestr("fixture.txt","synthetic no assets")
        env={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        env.update(TECHCRAFT_UPDATE_URL="off",TECHCRAFT_JAVA_REF=str(jar),TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        t=env|dict(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
            TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),
            TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1")
        check="--techcraft-launch-root-check";probe="--techcraft-qa-golem-creation-probe"
        run(exe,package,env,probe,False,"GOLEM_CREATION_PROCESS_REFUSED")
        # Same promoted executable, N explicitly authenticated, yet GQA1 is off.
        normal=package/"mundo-livre";put(normal/"atualizador.txt","off\n");(normal/"mundos").mkdir()
        put(normal/"techcraft-geral-root.txt",f"TECHCRAFT GERAL ROOT 1\nmode=N\ntipo=previa-geral-37\nsource={a.source}\nexe_sha256={sha(exe)}\nrelative=mundo-livre")
        n=env|dict(TECHCRAFT_GERAL_LAUNCH_MODE="N",TECHCRAFT_GERAL_LAUNCH_ROOT=str(normal),
                   TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
        run(exe,normal,n,check,True,"GOLEM_CREATION_RUNTIME_ROOT_OK active=0")
        run(exe,normal,n,probe,False,"GOLEM_CREATION_PROCESS_REFUSED")
        old=dict(ident);del old["qa_golem_creation"];del old["golem_creation_manifest_sha256"];put(mf,json.dumps(old))
        run(exe,root,t,check,True,"GOLEM_CREATION_RUNTIME_ROOT_OK active=0")
        run(exe,root,t,probe,False,"GOLEM_CREATION_PROCESS_REFUSED")
        put(mf,json.dumps(dict(ident,golem_creation_manifest_sha256="a"*64)))
        run(exe,root,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest")
        put(mf,json.dumps(ident))
        marker=root/FILES[3];raw=marker.read_bytes();put(marker,"wrong")
        run(exe,root,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Marker");put(marker,raw)
        initial_stat=stat.read_bytes();put(stat,"changed")
        run(exe,root,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest");put(stat,initial_stat)
        run(exe,root,t,check,True,"GOLEM_CREATION_RUNTIME_ROOT_OK active=1")
        run(exe,root,t,probe,False,"Golem creation process proof requires disposable copy marker")
        assert all(sha(root/f)==before[f] for f in FILES) and sha(control)==control_sha
        put(root/"golem-creation-process-only.txt","TECHCRAFT GOLEM CREATION PROCESS COPY 1\n")
        run(exe,root,t,probe,True,"GOLEM_G37_ACTUAL_PROCESS_OK")
        assert sha(save)!=before[FILES[2]] and sha(control)==control_sha and stat.read_bytes()==initial_stat
        run(exe,root,t,check,True,"GOLEM_CREATION_RUNTIME_ROOT_OK active=1")
        assert all((root/f).read_text(encoding="utf8")==v for f,v in markers.items())
        print("GOLEM_G37_ACTUAL_SCOPE_OK generic_off=1 normal_refused=1 cap_missing_refused=1 hash_refused2=1 marker_refused1=1 shipped_probe_refused=1 native_ready=1 save_reopen=1 prior_markers14=1")
if __name__=="__main__":main()
