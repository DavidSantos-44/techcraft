#!/usr/bin/env python3
"""Actual dedicated P CPS3 executable on a synthetic, disposable local room."""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile

def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def run(args,cwd=None,env=None,ok=True):
    p=subprocess.run([str(x) for x in args],cwd=cwd,env=env,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=120)
    print(p.stdout,end="");print(p.stderr,end="")
    assert (p.returncode==0)==ok,(args,p.returncode)
    return p.stdout+p.stderr
exe=pathlib.Path(sys.argv[1]).resolve();stage=pathlib.Path(sys.argv[2]).resolve()
fixture=pathlib.Path(__file__).with_name("composter_synthetic_fixture.py").resolve()
with tempfile.TemporaryDirectory(prefix="tc-cps3-process-") as tmp:
    tmp=pathlib.Path(tmp);package=tmp/"package";package.mkdir();root=package/"qa-compoteira";root.mkdir()
    binary=package/exe.name;shutil.copyfile(exe,binary);binary.chmod(0o755)
    jar=tmp/"local-synthetic.jar";run([sys.executable,fixture,jar,"1.21.1"])
    digest=sha(binary);source="b"*40
    (package/"previa-manifesto.json").write_text(json.dumps({"tipo":"previa-geral-43","fonte":source,"sha256":"a"*64,"sha256_composter":digest}))
    (root/"atualizador.txt").write_bytes(b"off\n")
    (root/"techcraft-geral-root.txt").write_text(f"TECHCRAFT GERAL ROOT 1\nmode=P\ntipo=previa-geral-43\nsource={source}\nexe_sha256={digest}\nrelative=qa-compoteira",encoding="utf-8",newline="\n")
    out=run([stage,root]);assert "COMPOSTER_CPS3_STAGE_OK" in out
    world=root/"mundos/qa-compoteira-funis/mundo.dvxl";initial=world.read_bytes();assert initial[:4]==b"CPS3"
    run([stage,root],ok=False);assert world.read_bytes()==initial
    pin=root/"qa-compoteira-java.sha256";pin.write_text(sha(jar),encoding="ascii")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_GERAL_LAUNCH_MODE="P",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_COMPOSTER="1",TECHCRAFT_QA_COMPOSTER_ROOT=str(root),TECHCRAFT_JAVA_REF=str(jar),TECHCRAFT_UPDATE_URL="off",SONS_MINECRAFT="off")
    check=[binary,"--techcraft-launch-root-check"];probe=[binary,"--techcraft-qa-composter-hopper-probe"]
    out=run(check,root,env);assert "TECHCRAFT_LAUNCH_ROOT_OK mode=P" in out and "COMPOSTER_CPS3_RUNTIME_ROOT_OK exclusive_room=1 two_native_hoppers=1 local_models=9" in out
    bad=dict(env);bad.pop("TECHCRAFT_JAVA_REF");run(check,root,bad,False)
    bad=dict(env);bad["TECHCRAFT_QA_SHELF"]="1";run(check,root,bad,False)
    bad=dict(env);bad["TECHCRAFT_GERAL_LAUNCH_MODE"]="T";run(check,root,bad,False)
    run(check,package,{k:v for k,v in env.items() if not k.startswith("TECHCRAFT_")},False)
    original_jar=jar.read_bytes();jar.write_bytes(original_jar+b"changed");run(check,root,env,False);jar.write_bytes(original_jar)
    pin.write_text("c"*64);run(check,root,env,False);pin.write_text(sha(jar))
    marker=root/"qa-compoteira-funis-root.txt";good=marker.read_bytes();marker.write_bytes(b"TECHCRAFT CPS2 QA ROOT\n");run(check,root,env,False);marker.write_bytes(good)
    run([binary,"--techcraft-qa-composter-probe"],root,env,False)
    run(probe,root,env,False);assert world.read_bytes()==initial
    (root/"qa-compoteira-funis-process-proof.txt").write_bytes(b"TECHCRAFT CPS3 DISPOSABLE PROCESS PROOF 1\n")
    out=run(probe,root,env);assert "COMPOSTER_CPS3_ACTUAL_PROCESS_OK signed=1 real_rays=5 five_slots=1 ui_reopen=1 chest_ui=1 power_controls=2 local_model_transitions=2 composter_cmp8=1 half_tick=1 transit_reopen=1 delivered_once=1 final_reopen=1 no_drop=1" in out
    final=world.read_bytes();assert final!=initial and final[:4]==b"CPS3" and jar.read_bytes()==original_jar
    run(probe,root,env,False);assert world.read_bytes()==final
    print("COMPOSTER_CPS3_REAL_PROCESS_GATE_OK checks=1 invalid_refused=9 stage_replay_refused=1 proof_replay_refused=1 native_cps3=1 synthetic_only=1 no_assets_packaged=1")
