"""Actual G32 dual game executable, two real native Omen scenes, no Java assets.
All other T markers are selector-only fixtures and are never opened by the probe.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

FILES = ("qa-omen-visual14-root.txt", "mundos/qa-agouro-visual-14/meta.cfg",
         "mundos/qa-agouro-visual-14/mundo.dvxl", "mundos/qa-agouro-visual-14/qa-omen-visual14-world.txt")

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def put(path, raw):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(raw.encode("utf-8") if isinstance(raw,str) else raw)

def run(exe, root, env, arg, ok, mark):
    p=subprocess.run([str(exe),arg],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                     encoding="utf-8",errors="replace",timeout=180)
    print(p.stdout,flush=True)
    assert (p.returncode==0)==ok and mark in p.stdout,(p.returncode,arg,p.stdout)

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--exe",required=True,type=Path);p.add_argument("--visual-stage",required=True,type=Path)
    p.add_argument("--adjacent-stage",required=True,type=Path);p.add_argument("--source",required=True)
    a=p.parse_args();assert len(a.source)==40 and all(c in "0123456789abcdef" for c in a.source)
    with tempfile.TemporaryDirectory(prefix="tc-g32-visual-") as tmp:
        package=Path(tmp).resolve()/"package";package.mkdir()
        exe=package/("TechCraft-QA.exe" if os.name=="nt" else "TechCraft-QA");shutil.copy2(a.exe.resolve(strict=True),exe)
        root=package/"qa-end-nativo";(root/"mundos").mkdir(parents=True)
        put(root/"atualizador.txt","off\n")
        put(root/"techcraft-geral-root.txt","TECHCRAFT GERAL ROOT 1\nmode=T\n")
        for tool,marker in [(a.adjacent_stage,"OMEN_RUNTIME_STAGE_OK"),(a.visual_stage,"TRIAL_VISUAL_RUNTIME_STAGE_OK")]:
            r=subprocess.run([str(tool.resolve(strict=True)),str(root)],capture_output=True,text=True,check=True,timeout=180)
            print(r.stdout,flush=True);assert marker in r.stdout
        save=root/FILES[2];adjacent=root/"mundos/qa-agouro-compartilhado/mundo.dvxl"
        before={f:sha(root/f) for f in FILES};adjacent_before=sha(adjacent)
        stage_manifest=root/"trial-visual-manifest.sha256";put(stage_manifest,"".join(f"{before[f]}  {f}\n" for f in sorted(FILES)))
        for slug in ("qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural","qa-pearl-clock","qa-mansao-nativa",
                     "qa-reparo-golem","qa-feather-falling","qa-reparo-armadura-lobo","qa-rod-fishing","qa-bola-de-neve"):
            d=root/"mundos"/slug
            put(d/"meta.cfg","selector fixture only\n");put(d/"mundo.dvxl","selector fixture only\n")
        for slug in ("qa-feather-falling","qa-rod-fishing"):put(root/"mundos"/slug/"LEIA-TESTE.txt","selector fixture only\n")
        markers={
          "qa-astra-root.txt":"TECHCRAFT QA ASTRA ROOT 1\n","qa-end-procedural.txt":"TECHCRAFT QA END PROCEDURAL 1\n",
          "qa-pearl-root.txt":"TECHCRAFT QA PEARL ROOT 1\n","mundos/qa-pearl-clock/qa-pearl-world.txt":"TECHCRAFT QA PEARL ROOM 1\n",
          "qa-golem-repair-root.txt":"TECHCRAFT QA GOLEM REPAIR ROOT 1\n","mundos/qa-reparo-golem/qa-golem-repair-world.txt":"TECHCRAFT QA GOLEM REPAIR WORLD 1\n",
          "qa-feather-root.txt":"TECHCRAFT QA FEATHER ROOT 1\n","mundos/qa-feather-falling/qa-feather-room.txt":"TECHCRAFT QA FEATHER ROOM 1\nseed=291211\n",
          "qa-wolf-repair-root.txt":"TECHCRAFT QA WOLF REPAIR ROOT 1\n","mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt":"TECHCRAFT QA WOLF REPAIR WORLD 1\n",
          "qa-rod-root.txt":"TECHCRAFT QA ROD ROOT 1\n","mundos/qa-rod-fishing/qa-rod-room.txt":"TECHCRAFT QA ROD ROOM 1\nseed=291212\n",
          "qa-snowball-root.txt":"TECHCRAFT QA SNOWBALL ROOT 1\n","mundos/qa-bola-de-neve/qa-snowball-world.txt":"TECHCRAFT QA SNOWBALL ROOM 1\n"
        }
        for f,v in markers.items():put(root/f,v)
        ident={"tipo":"previa-geral-32","fonte":a.source,"sha256":"0"*64,"sha256_qa":sha(exe),
               "qa_golem_repair":True,"qa_omen_app":True,"qa_feather_room":True,"qa_wolf_care":True,
               "qa_rod_room":True,"qa_snowball_room":True,"qa_rod_extended_loot":True,"qa_wolf_absorption":True,
               "qa_trial_visual14":True,"trial_visual_manifest_sha256":sha(stage_manifest)}
        manifest=package/"previa-manifesto.json";put(manifest,json.dumps(ident))
        put(root/"techcraft-geral-root.txt",f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-32\nsource={a.source}\nexe_sha256={sha(exe)}\nrelative=qa-end-nativo")
        jar=package/"synthetic.jar"
        with zipfile.ZipFile(jar,"w") as z:z.writestr("fixture.txt","synthetic no assets")
        env={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        env.update(TECHCRAFT_UPDATE_URL="off",TECHCRAFT_JAVA_REF=str(jar),TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        t=env|dict(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
            TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),
            TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1")
        check="--techcraft-launch-root-check";probe="--techcraft-qa-trial-visual-probe"
        run(exe,package,env,probe,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED")
        old=dict(ident);del old["qa_trial_visual14"];del old["trial_visual_manifest_sha256"];put(manifest,json.dumps(old))
        run(exe,root,t,check,True,"TRIAL_VISUAL_RUNTIME_ROOT_OK active=0")
        run(exe,root,t,probe,False,"TRIAL_VISUAL_PROCESS_REFUSED")
        put(manifest,json.dumps(dict(ident,trial_visual_manifest_sha256="a"*64)))
        run(exe,root,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest")
        put(manifest,json.dumps(ident))
        marker=root/FILES[3];raw=marker.read_bytes();put(marker,"wrong marker")
        run(exe,root,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Marker");put(marker,raw)
        manifest_raw=stage_manifest.read_bytes();put(stage_manifest,"changed")
        run(exe,root,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest");put(stage_manifest,manifest_raw)
        assert all(sha(root/f)==before[f] for f in FILES) and sha(adjacent)==adjacent_before
        run(exe,root,t,check,True,"TRIAL_VISUAL_RUNTIME_ROOT_OK active=1")
        run(exe,root,t,probe,False,"Visual14 process proof requires disposable copy marker")
        assert sha(save)==before[FILES[2]] and sha(adjacent)==adjacent_before
        put(root/"trial-visual-process-only.txt","TECHCRAFT TRIAL VISUAL PROCESS COPY 1\n")
        run(exe,root,t,probe,True,"TRIAL_VISUAL_G32_ACTUAL_PROCESS_OK")
        assert sha(save)!=before[FILES[2]] and sha(adjacent)==adjacent_before and stage_manifest.read_bytes()==manifest_raw
        run(exe,root,t,check,True,"TRIAL_VISUAL_RUNTIME_ROOT_OK active=1")
        assert all((root/f).read_text(encoding="utf8")==v for f,v in markers.items())
        print("TRIAL_VISUAL_G32_ACTUAL_SCOPE_OK generic_off=1 normal_refused=1 cap_missing_refused=1 hash_refused2=1 marker_refused1=1 shipped_probe_refused=1 native_ready=1 save_reopen=1 prior_markers14=1")

if __name__=="__main__":main()
