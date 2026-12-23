"""Real executable check mode, using real deterministic QA preparation.
No window, personal save, artifact release, or third-party resources.
"""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile,uuid
Game=pathlib.Path(sys.argv[1]).resolve()
Prepare=pathlib.Path(sys.argv[2]).resolve()
Flag='TECHCRAFT_PERF_SNAPSHOT_HALO'
Perf=['TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK']
Source='b4837e39e80e8b5fa798c248580432cc5fa9da7b'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(args,env,cwd):
    return subprocess.run([str(x) for x in args],env=env,cwd=cwd,text=True,capture_output=True,check=False)
with tempfile.TemporaryDirectory(prefix='tc-snapshot-halo-root-') as temp:
    base=pathlib.Path(temp).resolve(); package=base/'package';package.mkdir()
    outside=base/'outside';outside.mkdir()
    exe=package/Game.name;shutil.copy2(Game,exe)
    exe_sha=sha(exe);jar=outside/'fixture.jar';jar.write_bytes(b'headless path/hash only')
    stage=base/'prepared'
    env0={k:v for k,v in os.environ.items() if not k.startswith('TECHCRAFT_')}
    p=run([Prepare,stage],env0,outside)
    assert p.returncode==0 and 'MESH_AB_SCENE_READY' in p.stdout,(p.stdout,p.stderr)
    saves=list(stage.glob('mundos/*/mundo.dvxl'));assert len(saves)==1
    original=sha(saves[0])
    # Preparation must refuse reuse; first file is kept intact.
    p=run([Prepare,stage],env0,outside);assert p.returncode!=0 and sha(saves[0])==original
    pair=package/('malha-ab-'+uuid.uuid4().hex);pair.mkdir()
    roots={'M-A':pair/'A','M-B':pair/'B','T':package/'qa-end-nativo','N':package/'mundo-livre','S':package/'mundo-nascentes-piloto'}
    for mode,root in roots.items():
        if mode.startswith('M-'):shutil.copytree(stage,root)
        else:
            (root/'mundos/controle').mkdir(parents=True)
            (root/'mundos/controle/mundo.dvxl').write_bytes(('control '+mode).encode())
        (root/'atualizador.txt').write_text('off',encoding='ascii')
        relative=root.relative_to(package).as_posix()
        marker=f'TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo=previa-geral-25\nsource={Source}\nexe_sha256={exe_sha}\nrelative={relative}'
        (root/'techcraft-geral-root.txt').write_text(marker,encoding='ascii')
    (pair/'identidade.txt').write_text(f'exe_sha256={exe_sha}\njava_sha256={sha(jar)}\nsave_inicial_sha256={original}\nordem=AB\n',encoding='ascii')
    manifest=package/'previa-manifesto.json'
    def setmanifest(cap):
        data={'tipo':'previa-geral-25','fonte':Source,'sha256':exe_sha}
        if cap is not None:data['snapshot_halo_qa']=cap
        manifest.write_text(json.dumps(data),encoding='utf-8')
    setmanifest(True)
    tracked={p:sha(p) for root in roots.values() for p in root.rglob('*') if p.is_file()}
    def envmode(mode,flag=None):
        root=roots[mode]
        e=dict(env0,TECHCRAFT_GERAL_LAUNCH_MODE=mode,TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_UPDATE_URL='off',TECHCRAFT_JAVA_REF=str(jar))
        if mode=='T':
            e.update(TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),TECHCRAFT_QA_PHANTOM_TIMING='1',TECHCRAFT_QA_PHANTOM_NATURAL='1',TECHCRAFT_QA_ICONES='1')
        elif mode=='N':e.update(TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1',TECHCRAFT_END_NAVIO_EXIGIR='1')
        elif mode=='S':e['TECHCRAFT_NASCENTES_NOVO_MUNDO']='1'
        else:
            e.update(TECHCRAFT_QA_MALHA_AB_ROOT=str(root),TECHCRAFT_QA_MALHA_AB_MODE=mode[-1])
            if mode=='M-B':e.update({k:'1' for k in Perf})
        if flag is not None:e[Flag]=flag
        return e
    def check(mode,flag,enabled=None,reason=None,measure=None):
        p=run([exe,'--techcraft-launch-root-check'],envmode(mode,flag),roots[mode])
        if reason:assert p.returncode==1 and f'TECHCRAFT_LAUNCH_ROOT_REFUSED {reason}' in p.stderr,(mode,flag,p.stdout,p.stderr)
        else:
            if measure is None:measure=mode in ('M-A','M-B')
            assert p.returncode==0 and f'TECHCRAFT_LAUNCH_ROOT_OK mode={mode} root=' in p.stdout and f'SNAPSHOT_HALO_SCOPE enabled={int(enabled)} measurement={int(measure)}' in p.stdout,(mode,flag,p.stdout,p.stderr)
            if measure:
                assert 'SNAPSHOT_HALO_PROCESS_DISPATCH_OK resident=1 missing=1 exact=2' in p.stdout,(mode,p.stdout)
                assert f'total=2 resident=1 direct={int(enabled)} missing=1 legacy={2-int(enabled)} resident_samples=1' in p.stdout,(mode,p.stdout)
            else:assert 'SNAPSHOT_HALO_PROCESS_DISPATCH_OK' not in p.stdout,(mode,p.stdout)
    for mode in ['T','N','S','M-A']:
        check(mode,None,False);check(mode,'1',reason='Flags')
    check('M-B','1',True);check('M-B',None,reason='Flags');check('M-B','0',reason='Flags')
    p=run([exe,'--techcraft-launch-root-check'],dict(env0,**{Flag:'1'}),outside)
    assert p.returncode==0 and 'TECHCRAFT_LAUNCH_ROOT_OK mode=normal root=' in p.stdout and 'SNAPSHOT_HALO_SCOPE enabled=0 measurement=0' in p.stdout,(p.stdout,p.stderr)
    setmanifest(None);check('M-B',None,False,measure=False);check('M-B','1',reason='Flags')
    setmanifest('true');check('M-B','1',reason='Manifest')
    setmanifest(True)
    assert all(sha(p)==digest for p,digest in tracked.items())
    assert not list(package.rglob('jogo.log'))
    assert sha(saves[0])==original
    print('GENERAL_SNAPSHOT_HALO_REAL_PROCESS_OK prep=1 reuse_refused=1 signed_modes=5 actual_dispatch=2 B_on=1 non_b_refused=4 missing_wrong_refused=2 ordinary_off=1 legacy_off=1 legacy_inherited_refused=1 malformed_refused=1 unchanged=1 no_log=1')
