"""Actual dual G31 executable and menu proof. Separate prepared source, no Java assets."""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile,zipfile
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def write(p,raw):
    p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(raw.encode('utf-8'))
def execute(exe,cwd,env,arg,ok,marker=None):
    p=subprocess.run([str(exe),arg],cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,encoding="utf-8",errors="replace",timeout=180)
    print(p.stdout,flush=True)
    assert (p.returncode==0)==ok,(p.returncode,arg,p.stdout)
    if marker:assert marker in p.stdout,p.stdout
def root_marker(r,kind,source,sha,mode,relative):
    write(r/'techcraft-geral-root.txt',f'TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={kind}\nsource={source}\nexe_sha256={sha}\nrelative={relative}')
def clean():
    return {k:v for k,v in os.environ.items() if not k.startswith('TECHCRAFT_')}
FILES=('qa-snowball-root.txt','mundos/qa-bola-de-neve/meta.cfg','mundos/qa-bola-de-neve/mundo.dvxl','mundos/qa-bola-de-neve/qa-snowball-world.txt')
def snapshot(root):
    assert {p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()}==set(FILES)
    return {rel:digest(root/rel) for rel in FILES}
def main():
    suffix='.exe' if os.name=='nt' else ''
    bins=pathlib.Path(sys.argv[1]).resolve();g32='--g32-extended' in sys.argv[2:]
    with tempfile.TemporaryDirectory(prefix='tc-snowball-g31-') as td:
        base=pathlib.Path(td).resolve();package=base/'package';package.mkdir()
        exe=package/('TechCraft-QA'+suffix);shutil.copy2(bins/('jogo-voxel-david'+suffix),exe)
        prep=bins/'examples'/('qa_snowball_scene'+suffix)
        stage=base/'stage';subprocess.run([str(prep),str(stage)],check=True,timeout=60)
        hashes=snapshot(stage)
        repeat=subprocess.run([str(prep),str(stage)],capture_output=True,timeout=60)
        assert repeat.returncode!=0 and snapshot(stage)==hashes
        root=package/'qa-end-nativo';root.mkdir()
        for rel in FILES:
            dst=root/rel;dst.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(stage/rel,dst)
            assert digest(dst)==hashes[rel]
        world=root/'mundos/qa-bola-de-neve/mundo.dvxl';old=world.read_bytes();assert old.startswith(b'DVXL')
        # Other world is an actual, ordinary plain DVXL copy but no QA markers.
        control=root/'mundos/qa-neve-controle';control.mkdir()
        shutil.copy2(world,control/'mundo.dvxl');shutil.copy2(root/'mundos/qa-bola-de-neve/meta.cfg',control/'meta.cfg')
        # Prior G31 rooms use selector-only files. This process never loads them.
        for slug in ('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural','qa-pearl-clock','qa-mansao-nativa',
                     'qa-reparo-golem','qa-agouro-compartilhado','qa-feather-falling','qa-reparo-armadura-lobo','qa-rod-fishing'):
            d=root/'mundos'/slug
            write(d/'meta.cfg','selector fixture only\n');write(d/'mundo.dvxl','selector fixture only\n')
        for slug in ('qa-feather-falling','qa-rod-fishing'):write(root/'mundos'/slug/'LEIA-TESTE.txt','selector fixture only\n')
        markers={
            'qa-astra-root.txt':'TECHCRAFT QA ASTRA ROOT 1\n','qa-end-procedural.txt':'TECHCRAFT QA END PROCEDURAL 1\n',
            'qa-pearl-root.txt':'TECHCRAFT QA PEARL ROOT 1\n','mundos/qa-pearl-clock/qa-pearl-world.txt':'TECHCRAFT QA PEARL ROOM 1\n',
            'qa-golem-repair-root.txt':'TECHCRAFT QA GOLEM REPAIR ROOT 1\n','mundos/qa-reparo-golem/qa-golem-repair-world.txt':'TECHCRAFT QA GOLEM REPAIR WORLD 1\n',
            'qa-omen-app-root.txt':'TECHCRAFT QA OMEN APP ROOT 1\n','mundos/qa-agouro-compartilhado/qa-omen-app-world.txt':'TECHCRAFT QA OMEN APP WORLD 1\n',
            'qa-feather-root.txt':'TECHCRAFT QA FEATHER ROOT 1\n','mundos/qa-feather-falling/qa-feather-room.txt':'TECHCRAFT QA FEATHER ROOM 1\nseed=291211\n',
            'qa-wolf-repair-root.txt':'TECHCRAFT QA WOLF REPAIR ROOT 1\n','mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt':'TECHCRAFT QA WOLF REPAIR WORLD 1\n',
            'qa-rod-root.txt':'TECHCRAFT QA ROD ROOT 1\n','mundos/qa-rod-fishing/qa-rod-room.txt':'TECHCRAFT QA ROD ROOM 1\nseed=291212\n',
        }
        for rel,data in markers.items():write(root/rel,data)
        write(root/'atualizador.txt','off\n')
        kind='previa-geral-32' if g32 else 'previa-geral-31';source=os.environ['GITHUB_SHA'];sha=digest(exe)
        m=package/'previa-manifesto.json';ident={'tipo':kind,'fonte':source,'sha256':'0'*64,'sha256_qa':sha,'qa_golem_repair':True,
            'qa_omen_app':True,'qa_feather_room':True,'qa_wolf_care':True,'qa_rod_room':True,'qa_snowball_room':True}
        if g32:ident.update(qa_rod_extended_loot=True,qa_wolf_absorption=True)
        write(m,json.dumps(ident));root_marker(root,kind,source,sha,'T','qa-end-nativo')
        jar=package/'synthetic.jar'
        with zipfile.ZipFile(jar,'w') as z:z.writestr('fixture.txt','synthetic no assets')
        jarhash=digest(jar)
        env=clean();env.update(TECHCRAFT_UPDATE_URL='off',TECHCRAFT_JAVA_REF=str(jar),TEXTURAS_MINECRAFT='off',DADOS_MINECRAFT='off',JOGO_SEM_PAUSA='1')
        execute(exe,package,env,'--techcraft-qa-snowball-probe',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED')
        t=env|{'TECHCRAFT_GERAL_LAUNCH_MODE':'T','TECHCRAFT_GERAL_LAUNCH_ROOT':str(root),'TECHCRAFT_QA_END_NATIVO_ROOT':str(root),'TECHCRAFT_QA_PHANTOM_ROOT':str(root),'TECHCRAFT_QA_PHANTOM_TIMING':'1','TECHCRAFT_QA_PHANTOM_NATURAL':'1','TECHCRAFT_QA_ICONES':'1'}
        no=dict(ident);del no['qa_snowball_room'];write(m,json.dumps(no))
        execute(exe,root,t,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED Flags')
        write(m,json.dumps(dict(ident,tipo='previa-geral-30')))
        execute(exe,root,t,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest')
        write(m,json.dumps(ident))
        marker=root/'mundos/qa-bola-de-neve/qa-snowball-world.txt';stamp=marker.read_bytes();marker.write_bytes(b'wrong')
        execute(exe,root,t,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED Marker');marker.write_bytes(stamp)
        execute(exe,root,t|{'TECHCRAFT_QA_SNOWBALL':'1'},'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED Flags')
        assert world.read_bytes()==old
        execute(exe,root,t,'--techcraft-launch-root-check',True,'SNOWBALL_RUNTIME_ROOT_OK active=1')
        assert world.read_bytes()==old
        execute(exe,root,t,'--techcraft-qa-snowball-probe',True,'PLAYER_SNOWBALL_PROCESS_APP_OK menu=1 no_cooldown=1 debit2=1 named=1 ids=2 owner_sweep=1 frame_split=1 flight_reopens=2 ordinary_refused=2 unarchived_refused=1 unsupported_entity_retained=1 event3=2 discard=2 settled_plain=1 sprites=24 other_t_open=3 control_unchanged=1')
        assert world.read_bytes().startswith(b'DVXL') and world.read_bytes()!=old and (control/'mundo.dvxl').read_bytes()==old
        assert digest(jar)==jarhash and snapshot(stage)==hashes
        print('PLAYER_SNOWBALL_G31_PROCESS_OK normal_refused=1 missing_capability=1 old_version_refused=1 legacy_env_refused=1 marker_refused=1 prior_markers=14 source_unchanged=1 other_t_unmodified=1')
if __name__=='__main__':main()
