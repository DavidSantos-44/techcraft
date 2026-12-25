"""Disposable real executable N scope. Synthetic geometry only; no client assets."""
import hashlib,json,os, pathlib,shutil,subprocess,sys,tempfile,zipfile
P=pathlib.Path
exe=P(sys.argv[1]).resolve();fixture=P(sys.argv[2]).resolve();helpers=P(sys.argv[3]).resolve()
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory(prefix='tc-g42-n-promoted-') as tmp:
    base=P(tmp);pkg=base/'package';pkg.mkdir();game=pkg/('TechCraft.exe' if os.name=='nt' else 'TechCraft');shutil.copy2(exe,game)
    valid=base/'1.21.8.jar';bad=base/'incomplete.jar';shutil.copy2(fixture,valid)
    # Existing resolver checks filenames only. These synthetic bytes are
    # not decoded by any rendered process and are never shipped.
    for p,mode in [(valid,'a'),(bad,'x')]:
        with zipfile.ZipFile(p,mode) as z:
            for name in ('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still'):
                z.writestr('assets/minecraft/textures/block/'+name+'.png',b'fixture only; no render')
    before={p:sha(p) for p in [valid,bad,game]};source='a'*40;digest=sha(game)
    manifest={'tipo':'previa-geral-41','fonte':source,'sha256':digest,'atualizador':'off'}
    (pkg/'previa-manifesto.json').write_text(json.dumps(manifest));(pkg/'atualizador.txt').write_text('off')
    root=pkg/'mundo-livre'
    env={k:v for k,v in os.environ.items() if not k.startswith('TECHCRAFT_')};env.update(TECHCRAFT_UPDATE_URL='off',TEXTURAS_MINECRAFT='off',DADOS_MINECRAFT='off',SONS_MINECRAFT='off',JOGO_SEM_PAUSA='1')
    def run(args,ok,where=pkg,e=env,marker=None):
        result=subprocess.run([str(game),*map(str,args)],cwd=where,env=e,text=True,encoding="utf-8",errors="replace",capture_output=True,timeout=90)
        out=result.stdout+result.stderr
        if (result.returncode==0)!=ok or (marker and marker not in out):raise AssertionError((args,result.returncode,out))
        return out
    run(['--techcraft-end-catalog-check',valid],False,marker='END_LOCAL_CATALOG_REFUSED')
    nenv=dict(env,TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1',TECHCRAFT_END_NAVIO_EXIGIR='1',TECHCRAFT_JAVA_REF=str(valid))
    run(['--techcraft-end-catalog-check',valid],True,e=nenv,marker='END_LOCAL_CATALOG_OK pieces=20 rotations=4')
    run(['--techcraft-end-catalog-check',bad],False,e=nenv,marker='END_LOCAL_CATALOG_REFUSED')
    run(['--techcraft-end-catalog-check',bad],False,e=dict(nenv,TECHCRAFT_JAVA_REF=str(bad)),marker='END_LOCAL_CATALOG_REFUSED')
    run(['--techcraft-end-catalog-check',valid],False,e=dict(nenv,TECHCRAFT_QA_PHANTOM_TIMING='1'),marker='END_LOCAL_CATALOG_REFUSED')
    assert not root.exists() and not (pkg/'jogo.log').exists()
    if os.name=='nt':
        for name in ['Liga-Raiz-Geral.ps1','Resolve-Java-Geral39.ps1','Jogar-Mundo-Novo-G42.ps1']:
            shutil.copy2(helpers/name,pkg/name)
        def ps(args,e,ok,marker=None):
            r=subprocess.run(['powershell.exe','-NoLogo','-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',str(pkg/'Jogar-Mundo-Novo-G42.ps1'),*args],cwd=pkg,env=e,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=120)
            out=r.stdout+r.stderr
            if (r.returncode==0)!=ok or (marker and marker not in out):raise AssertionError((args,r.returncode,out))
        ps(['-CheckOnly'],nenv,True,'G42_END_N_PREFLIGHT_OK writes=0');assert not root.exists()
        ps(['-CheckOnly'],dict(nenv,TECHCRAFT_JAVA_REF=str(bad)),False);assert not root.exists()
        ps(['-ProvarProcesso'],dict(nenv,GITHUB_ACTIONS='true',TECHCRAFT_GERAL_PROVA_ROOT=str(pkg)),True,'GENERAL_LAUNCH_ENTRY_OK mode=N writes=0 log=0')
        print('END_N_PROMOTED_PS51_OK checked=1 invalid_refused=1 actual_N_entry=1 no_save=1')
    else:
        (root/'mundos').mkdir(parents=True);(root/'atualizador.txt').write_text('off')
        (root/'techcraft-geral-root.txt').write_text(f'TECHCRAFT GERAL ROOT 1\nmode=N\ntipo=previa-geral-41\nsource={source}\nexe_sha256={digest}\nrelative=mundo-livre')
    env_bound=dict(nenv,TECHCRAFT_GERAL_LAUNCH_MODE='N',TECHCRAFT_GERAL_LAUNCH_ROOT=str(root))
    run(['--techcraft-launch-root-check'],True,where=root,e=env_bound,marker='TECHCRAFT_LAUNCH_ROOT_OK mode=N root=')
    run(['--techcraft-launch-root-check'],False,where=pkg,e=env_bound,marker='TECHCRAFT_LAUNCH_ROOT_REFUSED')
    run(['--techcraft-end-catalog-check',valid],False,where=root,e=env_bound,marker='END_LOCAL_CATALOG_REFUSED')
    run(['--techcraft-launch-root-check'],True,where=pkg,e=env,marker='TECHCRAFT_LAUNCH_ROOT_OK mode=normal')
    assert not list((root/'mundos').iterdir()) and not (root/'jogo.log').exists() and not (pkg/'jogo.log').exists()
    assert all(sha(p)==digest for p,digest in before.items())
    print('END_N_PROMOTED_REAL_PROCESS_OK valid=1 missing_scope=1 wrong_jar=1 bad_catalog=1 mixed=1 bound_N=1 wrong_cwd=1 normal=1 no_saves=1 unchanged=3')
