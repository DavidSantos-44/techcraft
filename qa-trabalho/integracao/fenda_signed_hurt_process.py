"""Actual App process gate; four genuine native stages, no protected assets."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path

def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--exe",type=Path,required=True);ap.add_argument("--examples",type=Path,required=True);ap.add_argument("--source",required=True);ap.add_argument("--profile",choices=("39","44","45"),default="39")
    a=ap.parse_args();assert len(a.source)==40
    ext=".exe" if os.name=="nt" else ""
    with tempfile.TemporaryDirectory(prefix="tc-endermite-native-") as tmp:
        p=Path(tmp).resolve();r=p/"qa-end-nativo";r.mkdir();(r/"mundos").mkdir()
        exe=p/("TechCraft"+ext);shutil.copy2(a.exe.resolve(strict=True),exe)
        for name,slug,marks in [("astra_camaras","qa-camara-da-patina",()),("astra_cidade","qa-cidade-do-silencio",()),
           ("dot_qa_native_end_procedural","qa-end-procedural",("qa-end-procedural.txt",)),
           ("qa_endermite_native_stage","qa-endermite-nativo",("qa-endermite-root.txt",)),
           ("qa_bat_native_stage","qa-morcego-nativo",("qa-bat-root.txt",))]:
            st=p/name
            subprocess.run([str(a.examples.resolve(strict=True)/(name+ext)),str(st)]+(["--proof-expiry"] if name=="qa_endermite_native_stage" else []),check=True,timeout=180)
            for m in marks:shutil.copy2(st/m,r/m)
            shutil.copytree(st/"mundos"/slug,r/"mundos"/slug)
            shutil.rmtree(st)
        fresh=p/"default-native-stage"
        witness=subprocess.run([str(a.examples.resolve(strict=True)/("qa_endermite_native_stage"+ext)),str(fresh)],check=True,timeout=180,capture_output=True,text=True,encoding="utf8",errors="replace")
        print(witness.stdout,flush=True);assert "life_ticks=0" in witness.stdout
        shutil.rmtree(fresh)
        (r/"qa-astra-root.txt").write_bytes(b"TECHCRAFT QA ASTRA ROOT 1\n")
        (r/"atualizador.txt").write_bytes(b"off\n")
        base={"tipo":"previa-geral-"+a.profile,"fonte":a.source,"sha256":sha(exe)}
        if a.profile in ("44","45"):
            base.update(sha256_composter="9"*64,qa_composter_dual=True)
            assert base["sha256"]!=base["sha256_composter"]
        manifest=p/"previa-manifesto.json"
        def mf(extra):manifest.write_text(json.dumps(base|extra))
        mf({"qa_endermite_native":True,"qa_bat_native":True})
        def marker(mode,relative):return f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={base['tipo']}\nsource={a.source}\nexe_sha256={base['sha256']}\nrelative={relative}"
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
            return x.stdout+x.stderr
        n=p/"mundo-livre";n.mkdir();(n/"mundos").mkdir()
        (n/"atualizador.txt").write_bytes(b"off\n");(n/"techcraft-geral-root.txt").write_bytes(marker("N",n.name).encode())
        normal=off|dict(TECHCRAFT_GERAL_LAUNCH_MODE="N",TECHCRAFT_GERAL_LAUNCH_ROOT=str(n),TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
        probe="--techcraft-qa-endermite-native-probe";check="--techcraft-launch-root-check"
        run(p,off,probe,False,"EMQ1 requires signed T capability")
        run(n,normal,probe,False,"EMQ1 requires signed T capability")
        mf({"qa_bat_native":True});run(r,t,probe,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest" if a.profile=="45" else "EMQ1 requires signed T capability")
        mf({"qa_endermite_native":True,"qa_bat_native":True})
        original=manifest.read_text()
        manifest.write_text(original[:-1]+',"qa_endermite_native":true}')
        run(r,t,probe,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest")
        manifest.write_text(original)
        m=r/"qa-endermite-root.txt";raw=m.read_bytes();m.write_bytes(b"wrong")
        run(r,t,probe,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED Marker");m.write_bytes(raw)
        run(r,t,check,True,"TECHCRAFT_LAUNCH_ROOT_OK mode=T")
        run(r,t,probe,False,"probe requires disposable copy")
        old={q:sha(q) for q in (r/"mundos").glob("*/mundo.dvxl") if q.parent.name!="qa-endermite-nativo"}
        proof=r/"qa-endermite-process-copy.txt";proof.write_bytes(b"TECHCRAFT ENDERMITE QA PROCESS COPY 1\n")
        target=r/"mundos/qa-endermite-nativo/mundo.dvxl";initial=target.read_bytes()
        run(r,t,probe,True,"ENDERMITE_NATIVE_ACTUAL_PROCESS_OK")
        # Only the harness-owned disposable save is reset for the
        # independent named case. No package/user source is affected.
        target.write_bytes(initial)
        (r/"qa-endermite-name-case.txt").write_bytes(b"TECHCRAFT ENDERMITE NAME CASE 1\n")
        assert "FENDA_EMQ1_HURT_REFUSED_OK" in run(r,t,probe,True,"ENDERMITE_NATIVE_NAME_OK")
        assert all(sha(q)==h for q,h in old.items())
        # Both signed rooms in one T root; exercise the other real native
        # owner after the mite and confirm it cannot change the mite save.
        mite_hash=sha(r/"mundos/qa-endermite-nativo/mundo.dvxl")
        bat_probe="--techcraft-qa-bat-native-probe"
        (r/"qa-bat-process-copy.txt").write_bytes(b"TECHCRAFT BAT QA PROCESS COPY 1\n")
        run(r,t,bat_probe,True,"BAT_NATIVE_ACTUAL_PROCESS_OK")
        assert sha(r/"mundos/qa-endermite-nativo/mundo.dvxl")==mite_hash
        assert all(sha(q)==h for q,h in old.items() if q.parent.name!="qa-morcego-nativo")
        print(f"ENDERMITE_G{a.profile}_PROCESS_GATE_OK actual_app=1 native_prior=3 default_full_life=1 normal_refused=2 no_cap_refused=1 tamper_refused=1 proof_copy_only=1 prior_unchanged=1 both_owners=1")
if __name__=="__main__":main()
