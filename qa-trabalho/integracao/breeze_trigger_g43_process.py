"""Actual App process gate; four genuine native stages, no protected assets."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path

def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--exe",type=Path,required=True);ap.add_argument("--examples",type=Path,required=True);ap.add_argument("--source",required=True)
    a=ap.parse_args();assert len(a.source)==40
    ext=".exe" if os.name=="nt" else ""
    with tempfile.TemporaryDirectory(prefix="tc-breeze-body-") as tmp:
        p=Path(tmp).resolve();r=p/"qa-end-nativo";r.mkdir();(r/"mundos").mkdir()
        exe=p/("TechCraft"+ext);shutil.copy2(a.exe.resolve(strict=True),exe)
        for name,slug,marks in [("astra_camaras","qa-camara-da-patina",()),("astra_cidade","qa-cidade-do-silencio",()),
           ("dot_qa_native_end_procedural","qa-end-procedural",("qa-end-procedural.txt",)),
           ("qa_breeze_native_body_stage","qa-brisa-nativa",("qa-breeze-body-root.txt",))]:
            st=p/name
            subprocess.run([str(a.examples.resolve(strict=True)/(name+ext)),str(st)]+(["1"] if name=="qa_breeze_native_body_stage" else []),check=True,timeout=180)
            for m in marks:shutil.copy2(st/m,r/m)
            shutil.copytree(st/"mundos"/slug,r/"mundos"/slug)
            shutil.rmtree(st)
        two=p/"second-count-native-stage"
        subprocess.run([str(a.examples.resolve(strict=True)/("qa_breeze_native_body_stage"+ext)),str(two),"2"],check=True,timeout=180)
        two_raw=(two/"mundos/qa-brisa-nativa/mundo.dvxl").read_bytes()
        shutil.rmtree(two)
        (r/"qa-astra-root.txt").write_bytes(b"TECHCRAFT QA ASTRA ROOT 1\n")
        (r/"atualizador.txt").write_bytes(b"off\n")
        base={"tipo":"previa-geral-41","fonte":a.source,"sha256":sha(exe)}
        manifest=p/"previa-manifesto.json"
        def mf(extra):manifest.write_text(json.dumps(base|extra))
        mf({"qa_breeze_native_body":True})
        def marker(mode,relative):return f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo=previa-geral-41\nsource={a.source}\nexe_sha256={base['sha256']}\nrelative={relative}"
        (r/"techcraft-geral-root.txt").write_bytes(marker("T",r.name).encode())
        # A non-media identity-only placeholder is solely the headless
        # selector's jar path. Never opened as assets, never distributed.
        jar=p/"identity-only.jar";jar.write_bytes(b"identity-only selector fixture; no assets")
        off={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        off.update(TECHCRAFT_UPDATE_URL="off",TECHCRAFT_JAVA_REF=str(jar),TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",JOGO_SEM_PAUSA="1")
        t=off|dict(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(r),TECHCRAFT_QA_END_NATIVO_ROOT=str(r),TECHCRAFT_QA_PHANTOM_ROOT=str(r),TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1")
        def run(cwd,env,arg,ok,mark):
            x=subprocess.run([str(exe),arg],cwd=cwd,env=env,capture_output=True,text=True,encoding="utf8",errors="replace",timeout=180)
            print(x.stdout,x.stderr,flush=True)
            assert (x.returncode==0)==ok and mark in x.stdout+x.stderr,(arg,x.returncode,x.stdout,x.stderr)
        n=p/"mundo-livre";n.mkdir();(n/"mundos").mkdir()
        (n/"atualizador.txt").write_bytes(b"off\n");(n/"techcraft-geral-root.txt").write_bytes(marker("N",n.name).encode())
        normal=off|dict(TECHCRAFT_GERAL_LAUNCH_MODE="N",TECHCRAFT_GERAL_LAUNCH_ROOT=str(n),TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
        probe="--techcraft-qa-breeze-body-probe";check="--techcraft-launch-root-check"
        run(p,off,probe,False,"BRQ1 requires signed T capability")
        run(n,normal,probe,False,"BRQ1 requires signed T capability")
        mf({});run(r,t,probe,False,"BRQ1 requires signed T capability")
        mf({"qa_breeze_native_body":True})
        m=r/"qa-breeze-body-root.txt";raw=m.read_bytes();m.write_bytes(b"wrong")
        run(r,t,probe,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Marker");m.write_bytes(raw)
        run(r,t,check,True,"TECHCRAFT_LAUNCH_ROOT_OK mode=T")
        run(r,t,probe,False,"probe requires disposable copy")
        old={q:sha(q) for q in (r/"mundos").glob("*/mundo.dvxl") if q.parent.name!="qa-brisa-nativa"}
        proof=r/"qa-breeze-body-process-copy.txt";proof.write_bytes(b"TECHCRAFT BREEZE BODY PROCESS COPY 1\n")
        target=r/"mundos/qa-brisa-nativa/mundo.dvxl";initial=target.read_bytes()
        phase=r/"qa-breeze-phase-process.txt";phase.write_bytes(b"TECHCRAFT BREEZE PHASE PROCESS 1\n")
        run(r,t,probe,True,"BREEZE_NATIVE_STANDING_PHASE_OK")
        assert target.read_bytes()==initial
        phase.unlink()
        wind=r/"qa-breeze-wind-process.txt";wind.write_bytes(b"TECHCRAFT BREEZE WIND PROCESS 1\n")
        run(r,t,probe,True,"BREEZE_NATIVE_LAUNCH_ARCHIVE_OK")
        assert target.read_bytes()[:4]==b"BWL1"
        wind.unlink();target.write_bytes(initial)
        flight=r/"qa-breeze-flight-process.txt";flight.write_bytes(b"TECHCRAFT BREEZE FLIGHT PROCESS 1\n")
        case=r/"qa-breeze-flight-case.txt"
        for kind in ["direct","block","long","owner","chunk"]:
            case.write_text(kind)
            run(r,t,probe,True,"BREEZE_NATIVE_FLIGHT_PROCESS_OK case="+kind)
            assert target.read_bytes()[:4]==b"BWF1"
            target.write_bytes(initial)
        burst=r/"qa-breeze-burst-process.txt";burst.write_bytes(b"TECHCRAFT BREEZE BURST PROCESS 1\n")
        burst_case=r/"qa-breeze-burst-case.txt"
        for kind in ["clear","partial","wall","far","flying","unknown"]:
            burst_case.write_text(kind)
            run(r,t,probe,True,"BREEZE_NATIVE_PLAYER_BURST_OK case="+kind)
            assert target.read_bytes()[:4]==(b"BWF1" if kind=="unknown" else b"BWB1")
            target.write_bytes(initial)
        owner=r/"qa-breeze-owner-burst-process.txt";owner.write_bytes(b"TECHCRAFT BREEZE OWNER BURST PROCESS 1\n")
        owner_case=r/"qa-breeze-owner-burst-case.txt"
        for kind in ["clear","wall","far","unknown"]:
            owner_case.write_text(kind)
            run(r,t,probe,True,"BREEZE_NATIVE_OWNER_BURST_OK case="+kind)
            assert target.read_bytes()[:4]==(b"BWB1" if kind=="unknown" else b"BWO1")
            target.write_bytes(initial)
        trigger=r/"qa-breeze-trigger-process.txt";trigger.write_bytes(b"TECHCRAFT BREEZE TRIGGER PROCESS 1\n")
        trigger_case=r/"qa-breeze-trigger-case.txt"
        for kind in ["lever","lever-on","button","button-powered","griefing-off","immune","multi","unknown"]:
            trigger_case.write_text(kind)
            run(r,t,probe,True,"BREEZE_NATIVE_TRIGGER_OK case="+kind)
            assert (target.read_bytes()[:4]==b"BWT1")== (kind!="unknown")
            target.write_bytes(initial)
        trigger.unlink();trigger_case.unlink()
        owner.unlink();owner_case.unlink()
        burst.unlink();burst_case.unlink()
        flight.unlink();case.unlink()
        run(r,t,probe,True,"rods=1 xp=10")
        # All resets are only a harness-owned disposable copy.
        target.write_bytes(two_raw)
        rod2=r/"qa-breeze-body-rod2-case.txt";rod2.write_bytes(b"TECHCRAFT BREEZE BODY ROD 2\n")
        run(r,t,probe,True,"rods=2 xp=10")
        rod2.unlink();target.write_bytes(initial)
        (r/"qa-breeze-body-env-case.txt").write_bytes(b"TECHCRAFT BREEZE BODY ENVIRONMENT 1\n")
        run(r,t,probe,True,"rods=0 xp=0")
        assert all(sha(q)==h for q,h in old.items())
        print("BREEZE_G41_BODY_PROCESS_GATE_OK actual_app=28 trigger=8 owner_burst=4 player_burst=6 native_flight=5 standing_phase=1 wind_launch_archive=1 player_rods1_2=1 environmental_zero=1 native_prior=3 normal_refused=2 no_cap_refused=1 tamper_refused=1 proof_copy_only=1 prior_unchanged=1")
if __name__=="__main__":main()
