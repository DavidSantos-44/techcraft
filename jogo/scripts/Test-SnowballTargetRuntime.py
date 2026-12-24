"""Actual process-only target room; also regression test old block-only entry."""
import hashlib,json,os,pathlib,runpy,shutil,subprocess,sys,tempfile,zipfile
helpers=runpy.run_path(str(pathlib.Path(__file__).with_name('Test-SnowballRuntime.py')))
digest,write,execute,root_marker,clean=(helpers[k] for k in ('digest','write','execute','root_marker','clean'))
def main():
    suffix='.exe' if os.name=='nt' else ''
    bins=pathlib.Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix='tc-snowball-target-private-') as td:
        package=pathlib.Path(td).resolve();exe=package/('TechCraft'+suffix);shutil.copy2(bins/('jogo-voxel-david'+suffix),exe)
        prep=bins/'examples'/('qa_snowball_target_scene'+suffix);root=package/'qa-end-nativo'
        subprocess.run([str(prep),str(root)],check=True,timeout=30)
        world=root/'mundos/qa-bola-de-neve/mundo.dvxl';initial=world.read_bytes();assert initial.startswith(b'SBT1')
        kind='previa-geral-27';source=os.environ['GITHUB_SHA'];sha=digest(exe)
        write(package/'previa-manifesto.json',json.dumps({'tipo':kind,'fonte':source,'sha256':sha}))
        root_marker(root,kind,source,sha,'T','qa-end-nativo')
        jar=package/'synthetic.jar'
        with zipfile.ZipFile(jar,'w') as z:z.writestr('fixture.txt','synthetic no assets')
        jarhash=digest(jar);env=clean();env['TECHCRAFT_UPDATE_URL']='off';env['TECHCRAFT_JAVA_REF']=str(jar)
        execute(exe,package,env,'--techcraft-launch-root-check',True,'SNOWBALL_TARGET_RUNTIME_ROOT_OK active=0')
        t=env|{'TECHCRAFT_GERAL_LAUNCH_MODE':'T','TECHCRAFT_GERAL_LAUNCH_ROOT':str(root),'TECHCRAFT_QA_END_NATIVO_ROOT':str(root),'TECHCRAFT_QA_PHANTOM_ROOT':str(root),'TECHCRAFT_QA_PHANTOM_TIMING':'1','TECHCRAFT_QA_PHANTOM_NATURAL':'1','TECHCRAFT_QA_ICONES':'1'}
        block=t|{'TECHCRAFT_QA_SNOWBALL':'1','TECHCRAFT_QA_SNOWBALL_ROOT':str(root)}
        execute(exe,root,block,'--techcraft-launch-root-check',True,'SNOWBALL_TARGET_RUNTIME_ROOT_OK active=0')
        execute(exe,root,block,'--techcraft-qa-snowball-target-probe',False,'SNOWBALL_TARGET_PROCESS_REFUSED')
        execute(exe,root,block,'--techcraft-qa-snowball-probe',False) # SBT1 cannot fall into SBQ1 reader
        execute(exe,root,block|{'TECHCRAFT_QA_SNOWBALL_TARGET':'1'},'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED')
        target_pair={'TECHCRAFT_QA_SNOWBALL_TARGET':'1','TECHCRAFT_QA_SNOWBALL_TARGET_ROOT':str(root)}
        execute(exe,root,t|target_pair,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED')
        execute(exe,package,env|target_pair,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED')
        signed=block|target_pair
        marker=root/'mundos/qa-bola-de-neve/qa-snowball-target-world.txt';stamp=marker.read_bytes();marker.write_bytes(b'wrong')
        execute(exe,root,signed,'--techcraft-launch-root-check',False,'TECHCRAFT_LAUNCH_ROOT_REFUSED');marker.write_bytes(stamp)
        execute(exe,root,signed,'--techcraft-launch-root-check',True,'SNOWBALL_TARGET_RUNTIME_ROOT_OK active=1')
        execute(exe,root,signed,'--ordinary-interactive-launch',False,'SNOWBALL_TARGET_PROCESS_ONLY')
        assert world.read_bytes()==initial
        execute(exe,root,signed,'--techcraft-qa-snowball-target-probe',True,'SNOWBALL_TARGET_PROCESS_APP_OK menu=1 blaze3=2 cow0=1 actual_kb=2 event3=4 no_cooldown=1 target_models=2 live_ids=3 nested_reopens=2 exact_targets=2 transient_reset=2 post_reopen_full3=1 final_plain_inner=1 ordinary_refused=3 fixed_target=1 no_normal_mobs=1')
        assert world.read_bytes().startswith(b'SBT1') and world.read_bytes()!=initial
        assert digest(jar)==jarhash
        print('SNOWBALL_TARGET_AUTH_PROCESS_OK normal_off=1 old_block_off=1 target_probe_refused=1 old_reader_refused=1 half_pair_refused=1 no_base_pair_refused=1 inherited_refused=1 bad_marker_refused=1 interactive_refused=1 preflight_exact=1 local_unchanged=1')
if __name__=='__main__':main()
