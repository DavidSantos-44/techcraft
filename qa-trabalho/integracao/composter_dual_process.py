#!/usr/bin/env python3
"""Actual dual P runtime, same App session and unrelated saved rooms."""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(args,cwd=None,env=None,ok=True):
    r=subprocess.run([str(a) for a in args],cwd=cwd,env=env,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=120)
    print(r.stdout,end="");print(r.stderr,end="");assert (r.returncode==0)==ok,(args,r.returncode)
    return r.stdout+r.stderr
exe=pathlib.Path(sys.argv[1]).resolve();stage=pathlib.Path(sys.argv[2]).resolve()
fixture=pathlib.Path(__file__).with_name("composter_synthetic_fixture.py").resolve()
with tempfile.TemporaryDirectory(prefix="tc-dual-p-") as tmp:
    tmp=pathlib.Path(tmp);package=tmp/"package";package.mkdir();root=package/"qa-compoteira";root.mkdir()
    binary=package/exe.name;shutil.copyfile(exe,binary);binary.chmod(0o755)
    jar=tmp/"synthetic-local.jar";run([sys.executable,fixture,jar,"1.21.1"]);pin=root/"qa-compoteira-java.sha256";pin.write_text(sha(jar))
    digest=sha(binary);source="b"*40;version=int(sys.argv[3]) if len(sys.argv)>3 else 44;assert version in (43,44,45);mf=package/"previa-manifesto.json"
    data={"tipo":f"previa-geral-{version}","fonte":source,"sha256":"a"*64,"sha256_composter":digest,"qa_composter_dual":True}
    if version==45:data.update(qa_bat_native=True,qa_endermite_native=True)
    mf.write_text(json.dumps(data));(root/"atualizador.txt").write_bytes(b"off\n")
    (root/"techcraft-geral-root.txt").write_text(f"TECHCRAFT GERAL ROOT 1\nmode=P\ntipo=previa-geral-{version}\nsource={source}\nexe_sha256={digest}\nrelative=qa-compoteira",encoding="utf-8",newline="\n")
    assert "COMPOSTER_DUAL_STAGE_OK" in run([stage,root])
    p2=root/"mundos/qa-compoteira-tempo/mundo.dvxl";p3=root/"mundos/qa-compoteira-funis/mundo.dvxl";s2,s3=p2.read_bytes(),p3.read_bytes();assert s2[:4]==b"CPS2" and s3[:4]==b"CPS3"
    run([stage,root],ok=False);assert (p2.read_bytes(),p3.read_bytes())==(s2,s3)
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_GERAL_LAUNCH_MODE="P",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_COMPOSTER="1",TECHCRAFT_QA_COMPOSTER_ROOT=str(root),TECHCRAFT_JAVA_REF=str(jar),TECHCRAFT_UPDATE_URL="off",SONS_MINECRAFT="off")
    check=[binary,"--techcraft-launch-root-check"];probe=[binary,"--techcraft-qa-composter-dual-probe"]
    assert "COMPOSTER_DUAL_RUNTIME_ROOT_OK rooms=2 codecs=2 single_p_refused=1" in run(check,root,env)
    bad=dict(data);bad.pop("qa_composter_dual");mf.write_text(json.dumps(bad));run(check,root,env,False);mf.write_text(json.dumps(data))
    marker=root/"qa-compoteira-tempo-root.txt";original=marker.read_bytes();marker.write_bytes(b"bad");run(check,root,env,False);marker.write_bytes(original)
    extra=root/"mundos/extra";extra.mkdir();run(check,root,env,False);extra.rmdir()
    run([binary,"--techcraft-qa-composter-hopper-probe"],root,env,False);run([binary,"--techcraft-qa-composter-probe"],root,env,False)
    run(probe,root,env,False);assert (p2.read_bytes(),p3.read_bytes())==(s2,s3)
    (root/"qa-compoteira-dual-process-proof.txt").write_bytes(b"TECHCRAFT CPS2 CPS3 DISPOSABLE DUAL PROCESS PROOF 1\n")
    out=run(probe,root,env);assert "G44_COMPOSTER_DUAL_FULL_PROCESS_OK same_app=1 native_switches=5 independent_clocks=2 independent_saves=2 cps2_manual=1 cps3_tick=1 no_cross_read=4 no_cross_write=1 full_auto=1 transit_reopen=1 delivered_once=1 separate_owners=1" in out
    final2,final3=p2.read_bytes(),p3.read_bytes();assert final2!=s2 and final3!=s3 and final2[:4]==b"CPS2" and final3[:4]==b"CPS3"
    run(probe,root,env,False);assert (p2.read_bytes(),p3.read_bytes())==(final2,final3)
    print("COMPOSTER_DUAL_REAL_PROCESS_GATE_OK two_rooms=1 invalid_refused=6 stage_replay_refused=1 proof_replay_refused=1 exact_codecs=2 synthetic_only=1")
