"""Focused package process QA. Copies only a disposable package;
the actual App proves native fauna and R without touching the staged originals."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path
from recovery_g40_process import fixture
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main():
    ap=argparse.ArgumentParser();ap.add_argument("--package",type=Path,required=True);ap.add_argument("--examples",type=Path,required=True)
    a=ap.parse_args();source=a.package.resolve(strict=True);examples=a.examples.resolve(strict=True)
    profile=json.loads((source/"previa-manifesto.json").read_text(encoding="utf-8-sig"))
    assert profile["tipo"]=="previa-geral-46" and profile["qa_focus_only"]
    assert len(profile)==10 and len(list(source.rglob("mundo.dvxl")))==profile["mundos"]
    expected={"qa-morcego-nativo","qa-endermite-nativo"}|({"qa-lhama-trela"} if profile["qa_focus_llama"] else set())
    assert {p.name for p in (source/"qa-end-nativo"/"mundos").iterdir()}==expected
    assert {p.name for p in source.glob("*.exe")}=={"TechCraft.exe","TechCraft-Recovery.exe"} if os.name=="nt" else True
    originals={p:sha(p) for p in source.rglob("mundo.dvxl")}
    ext=".exe" if os.name=="nt" else ""
    with tempfile.TemporaryDirectory(prefix="tc-g46-focused-") as temp:
        temp=Path(temp).resolve();pkg=temp/"package";shutil.copytree(source,pkg)
        exe=pkg/("TechCraft"+ext);r=pkg/"qa-end-nativo";rexe=pkg/("TechCraft-Recovery"+ext);rr=pkg/"qa-bussola-recuperacao"
        assert sha(exe)==profile["sha256"] and sha(rexe)==profile["sha256_recovery"]
        jar=temp/"fixture.jar";fixture(jar)
        clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        clean.update(TECHCRAFT_UPDATE_URL="off",TECHCRAFT_JAVA_REF=str(jar),TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        t=clean|dict(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(r),TECHCRAFT_QA_END_NATIVO_ROOT=str(r),TECHCRAFT_QA_PHANTOM_ROOT=str(r),TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1")
        renv=clean|dict(TECHCRAFT_GERAL_LAUNCH_MODE="R",TECHCRAFT_GERAL_LAUNCH_ROOT=str(rr),TECHCRAFT_QA_RECOVERY_COMPASS="1",TECHCRAFT_QA_RECOVERY_ROOT=str(rr))
        def run(binary,cwd,env,arg,ok,marker):
            proc=subprocess.run([str(binary),arg],cwd=cwd,env=env,capture_output=True,text=True,encoding="utf8",errors="replace",timeout=180)
            msg=proc.stdout+proc.stderr;print(msg,flush=True)
            assert (proc.returncode==0)==ok and marker in msg,(arg,proc.returncode,msg)
        check="--techcraft-launch-root-check";bat="--techcraft-qa-bat-native-probe";mite="--techcraft-qa-endermite-native-probe"
        run(exe,pkg,clean,check,True,"TECHCRAFT_LAUNCH_ROOT_OK")
        run(exe,r,t,check,True,"TECHCRAFT_LAUNCH_ROOT_OK mode=T")
        run(rexe,rr,renv,check,True,"RECOVERY_RUNTIME_ROOT_OK active=1")
        extra=r/"mundos"/"qa-compoteira-tempo";extra.mkdir()
        run(exe,r,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Root");extra.rmdir()
        manifest=pkg/"previa-manifesto.json";old=manifest.read_bytes()
        manifest.write_text(json.dumps(profile|{"sha256_composter":"c"*64}))
        run(exe,r,t,check,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest");manifest.write_bytes(old)
        run(exe,r,t,bat,False,"probe requires disposable copy")
        run(exe,r,t,mite,False,"probe requires disposable copy")
        others={p:sha(p) for p in (r/"mundos").glob("*/mundo.dvxl") if p.parent.name!="qa-endermite-nativo"}
        proof=temp/"mite-expiry"
        subprocess.run([str(examples/("qa_endermite_native_stage"+ext)),str(proof),"--proof-expiry"],check=True,timeout=180)
        target=r/"mundos/qa-endermite-nativo/mundo.dvxl";shutil.copy2(proof/"mundos/qa-endermite-nativo/mundo.dvxl",target)
        (r/"qa-endermite-process-copy.txt").write_bytes(b"TECHCRAFT ENDERMITE QA PROCESS COPY 1\n")
        run(exe,r,t,mite,True,"ENDERMITE_NATIVE_ACTUAL_PROCESS_OK")
        assert all(sha(p)==h for p,h in others.items())
        mite_hash=sha(target)
        (r/"qa-bat-process-copy.txt").write_bytes(b"TECHCRAFT BAT QA PROCESS COPY 1\n")
        run(exe,r,t,bat,True,"BAT_NATIVE_ACTUAL_PROCESS_OK")
        assert sha(target)==mite_hash
        assert all(sha(p)==h for p,h in others.items() if p.parent.name!="qa-morcego-nativo")
        (rr/"qa-recovery-process-proof.txt").write_bytes(b"TECHCRAFT RECOVERY DISPOSABLE PROCESS PROOF 1\n")
        run(rexe,rr,renv,"--techcraft-recovery-process-proof",True,"RECOVERY_R_PROCESS_OK")
        assert all(sha(p)==h for p,h in originals.items())
        print("G46_FOCUS_ACTUAL_PROCESS_OK normal=1 identities=2 native_fauna=2 recovery=1 approved_room_refused=1 approved_digest_refused=1 original_unchanged=1")
if __name__=="__main__":main()
