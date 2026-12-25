#!/usr/bin/env python3
"""Real process proof for dedicated composter P; all files temporary."""
import hashlib, json, os, pathlib, shutil, subprocess, sys, tempfile
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def run(args,cwd=None,env=None,ok=True):
    p=subprocess.run([str(a) for a in args],cwd=cwd,env=env,capture_output=True,text=True,encoding='utf-8',errors='replace',timeout=120)
    print(p.stdout,end='');print(p.stderr,end='')
    assert (p.returncode==0)==ok,(args,p.returncode)
    return p.stdout+p.stderr
exe=pathlib.Path(sys.argv[1]).resolve();stage=pathlib.Path(sys.argv[2]).resolve()
fixture=pathlib.Path(__file__).with_name('composter_synthetic_fixture.py').resolve()
with tempfile.TemporaryDirectory(prefix='tc-composter-process-') as tmp:
    tmp=pathlib.Path(tmp);package=tmp/'package';package.mkdir();root=package/'qa-compoteira';root.mkdir()
    binary=package/exe.name;shutil.copyfile(exe,binary);binary.chmod(0o755)
    jar=tmp/'local-synthetic.jar';run([sys.executable,fixture,jar,'1.21.1'])
    digest=sha(binary);normal='a'*64
    manifest={'tipo':'previa-geral-43','fonte':'b'*40,'sha256':normal,'sha256_composter':digest}
    (package/'previa-manifesto.json').write_text(json.dumps(manifest))
    (root/'atualizador.txt').write_bytes(b'off\n')
    marker=f'TECHCRAFT GERAL ROOT 1\nmode=P\ntipo=previa-geral-43\nsource={"b"*40}\nexe_sha256={digest}\nrelative=qa-compoteira'
    (root/'techcraft-geral-root.txt').write_text(marker,encoding='utf-8',newline='\n')
    run([stage,root])
    world=root/'mundos/qa-compoteira-tempo/mundo.dvxl';pristine=world.read_bytes()
    (root/'qa-compoteira-java.sha256').write_text(sha(jar),encoding='ascii')
    env={k:v for k,v in os.environ.items() if not k.upper().startswith('TECHCRAFT_')}
    env.update(TECHCRAFT_GERAL_LAUNCH_MODE='P',TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_COMPOSTER='1',TECHCRAFT_QA_COMPOSTER_ROOT=str(root),TECHCRAFT_JAVA_REF=str(jar),TECHCRAFT_UPDATE_URL='off',SONS_MINECRAFT='off')
    out=run([binary,'--techcraft-launch-root-check'],root,env)
    assert 'COMPOSTER_RUNTIME_ROOT_OK states=9 existing_block=180 existing_item=424' in out and 'TECHCRAFT_LAUNCH_ROOT_OK mode=P' in out
    # All invalid forms refuse before changing native room bytes.
    bad=dict(env);bad.pop('TECHCRAFT_JAVA_REF');run([binary,'--techcraft-launch-root-check'],root,bad,False)
    bad=dict(env);bad['TECHCRAFT_QA_SHELF']='1';run([binary,'--techcraft-launch-root-check'],root,bad,False)
    bad=dict(env);bad['TECHCRAFT_GERAL_LAUNCH_MODE']='T';run([binary,'--techcraft-launch-root-check'],root,bad,False)
    run([binary,'--techcraft-launch-root-check'],package,{k:v for k,v in env.items() if not k.startswith('TECHCRAFT_')},False)
    goodjar=jar.read_bytes();jar.write_bytes(goodjar+b'mismatch');run([binary,'--techcraft-launch-root-check'],root,env,False);jar.write_bytes(goodjar)
    (root/'qa-compoteira-java.sha256').write_text('c'*64);run([binary,'--techcraft-launch-root-check'],root,env,False);(root/'qa-compoteira-java.sha256').write_text(sha(jar))
    run([binary,'--techcraft-qa-composter-probe'],root,env,False)
    assert world.read_bytes()==pristine
    (root/'qa-compoteira-process-proof.txt').write_bytes(b'TECHCRAFT COMPOSTER DISPOSABLE PROCESS PROOF 1\n')
    out=run([binary,'--techcraft-qa-composter-probe'],root,env)
    assert 'COMPOSTER_RUNTIME_PROCESS_OK actual_exe=1 rays=9 half_tick_reopened=1 two_reopens=1 levels=9 model_transitions=2 atlas_tail_exact=1 cmp8=1 unique_drop=1 ordinary_refused=1 rng11=1' in out
    if '--lifecycle' in sys.argv:
        assert 'COMPOSTER_LIFECYCLE_PROCESS_OK actual_placements=2 collision_refused=1 hand18=1 axe3=1 release_cancel=1 ready_loot=2 empty_loot=1 wear1=1 reopen_exact=1 designated_only=1' in out
    assert world.read_bytes()!=pristine and world.read_bytes()[:4]==b'CPS2' and jar.read_bytes()==goodjar
    run([binary,'--techcraft-qa-composter-probe'],root,env,False)
    print('COMPOSTER_P_REAL_PROCESS_GATE_OK checks=1 invalid_refused=7 replay_refused=1 native_cps2=1 synthetic_only=1 no_assets_packaged=1')
