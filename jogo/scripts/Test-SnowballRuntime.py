"""Actual executable entry and menu proof. Entire stage disposable; no Java assets."""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile,zipfile
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def write(p,raw):p.write_bytes(raw.encode('utf-8'))
def execute(exe,cwd,env,arg,ok,marker=None):
    p=subprocess.run([str(exe),arg],cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=120)
    print(p.stdout,flush=True)
    assert (p.returncode==0)==ok,(p.returncode,arg,p.stdout)
    if marker:assert marker in p.stdout,p.stdout
def root_marker(r,kind,source,sha,mode,relative):
    write(r/'techcraft-geral-root.txt',f'TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={kind}\nsource={source}\nexe_sha256={sha}\nrelative={relative}')
def clean():
    return {k:v for k,v in os.environ.items() if not k.startswith(('TECHCRAFT_QA_','TECHCRAFT_GERAL_','TECHCRAFT_END_NAVIO_','TECHCRAFT_NASCENTES_','TECHCRAFT_PERF_')) and k not in ('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY')}
def main():
    suffix='.exe' if os.name=='nt' else ''
    bins=pathlib.Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix='tc-snowball-private-') as td:
        package=pathlib.Path(td).resolve()
        exe=package/('TechCraft'+suffix);shutil.copy2(bins/('jogo-voxel-david'+suffix),exe)
        prep=bins/'examples'/('qa_snowball_scene'+suffix)
        root=package/'qa-end-nativo';subprocess.run([str(prep),str(root)],check=True,timeout=30)
        world=root/'mundos/qa-bola-de-neve/mundo.dvxl';old=world.read_bytes()
        assert old.startswith(b'DVXL')
        kind='previa-geral-27';source=os.environ['GITHUB_SHA'];sha=digest(exe)
        write(package/'previa-manifesto.json',json.dumps({'tipo':kind,'fonte':source,'sha256':sha}))
        root_marker(root,kind,source,sha,'T','qa-end-nativo')
        jar=package/'synthetic.jar'
        with zipfile.ZipFile(jar,'w') as z:z.writestr('fixture.txt','synthetic no assets')
        jarhash=digest(jar)
        env=clean();env['TECHCRAFT_UPDATE_URL']='off';env['TECHCRAFT_JAVA_REF']=str(jar)
        execute(exe,package,env,'--techcraft-launch-root-check',True,'SNOWBALL_RUNTIME_ROOT_OK active=0')
        execute(exe,package,env,'--techcraft-qa-snowball-probe',False,'SNOWBALL_PROCESS_REFUSED')
        t=env|{'TECHCRAFT_GERAL_LAUNCH_MODE':'T','TECHCRAFT_GERAL_LAUNCH_ROOT':str(root),'TECHCRAFT_QA_END_NATIVO_ROOT':str(root),'TECHCRAFT_QA_PHANTOM_ROOT':str(root),'TECHCRAFT_QA_PHANTOM_TIMING':'1','TECHCRAFT_QA_PHANTOM_NATURAL':'1','TECHCRAFT_QA_ICONES':'1'}
        execute(exe,root,t,'--techcraft-launch-root-check',True,'SNOWBALL_RUNTIME_ROOT_OK active=0')
        signed=t|{'TECHCRAFT_QA_SNOWBALL':'1','TECHCRAFT_QA_SNOWBALL_ROOT':str(root)}
        execute(exe,root,t|{'TECHCRAFT_QA_SNOWBALL':'1'},'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED')
        execute(exe,package,env|{'TECHCRAFT_QA_SNOWBALL':'1','TECHCRAFT_QA_SNOWBALL_ROOT':str(root)},'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED')
        marker=root/'mundos/qa-bola-de-neve/qa-snowball-world.txt';stamp=marker.read_bytes();marker.write_bytes(b'wrong')
        execute(exe,root,signed,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED');marker.write_bytes(stamp)
        extra=root/'mundos/foreign';extra.mkdir()
        execute(exe,root,signed,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED');extra.rmdir()
        for mode,rel in [('N','mundo-livre'),('S','mundo-nascentes-piloto')]:
            other=package/rel;(other/'mundos').mkdir(parents=True);write(other/'atualizador.txt','off\n');root_marker(other,kind,source,sha,mode,rel)
            e=env|{'TECHCRAFT_GERAL_LAUNCH_MODE':mode,'TECHCRAFT_GERAL_LAUNCH_ROOT':str(other)}
            if mode=='N':e|={'TECHCRAFT_END_NAVIO_NOVOS_MUNDOS':'1','TECHCRAFT_END_NAVIO_EXIGIR':'1'}
            else:e['TECHCRAFT_NASCENTES_NOVO_MUNDO']='1'
            execute(exe,other,e,'--techcraft-launch-root-check',True,'SNOWBALL_RUNTIME_ROOT_OK active=0')
            execute(exe,other,e|{'TECHCRAFT_QA_SNOWBALL':'1','TECHCRAFT_QA_SNOWBALL_ROOT':str(other)},'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED')
        assert world.read_bytes()==old
        execute(exe,root,signed,'--techcraft-launch-root-check',True,'SNOWBALL_RUNTIME_ROOT_OK active=1')
        assert world.read_bytes()==old
        execute(exe,root,signed,'--techcraft-qa-snowball-probe',True,'PLAYER_SNOWBALL_PROCESS_APP_OK menu=1 no_cooldown=1 debit2=1 named=1 ids=2 owner_sweep=1 frame_split=1 flight_reopens=2 ordinary_refused=2 unarchived_refused=1 unsupported_entity_retained=1 event3=2 discard=2 settled_plain=1 sprites=24')
        assert world.read_bytes().startswith(b'DVXL') and world.read_bytes()!=old
        assert digest(jar)==jarhash
        print('PLAYER_SNOWBALL_AUTH_PROCESS_OK normal_off=1 T_without_pair_off=1 N_off=1 S_off=1 partial_refused=1 inherited_refused=1 missing_marker_refused=1 extra_room_refused=1 cross_modes_refused=2 preflight_unchanged=1 local_unchanged=1')
if __name__=='__main__':main()
