"""Actual signed T process on an isolated private fixture, never normal saves."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from pathlib import Path

def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def write(p, data):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(data, encoding='utf8', newline='\n')
def snap(p): return {x.relative_to(p).as_posix():sha(x) for x in p.rglob('*') if x.is_file()}
def launch(exe,root,jar,t=True,ok=True):
    env={k:v for k,v in os.environ.items() if not k.startswith('TECHCRAFT_')}
    env.update(TECHCRAFT_UPDATE_URL='off',TEXTURAS_MINECRAFT='off',DADOS_MINECRAFT='off',JOGO_SEM_PAUSA='1')
    if t: env.update(TECHCRAFT_GERAL_LAUNCH_MODE='T',TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),TECHCRAFT_QA_PHANTOM_TIMING='1',TECHCRAFT_QA_PHANTOM_NATURAL='1',TECHCRAFT_QA_ICONES='1',TECHCRAFT_JAVA_REF=str(jar))
    p=subprocess.run([str(exe),'--techcraft-qa-composter-probe'],cwd=root,env=env,capture_output=True,text=True,encoding='utf8',errors='replace',timeout=180)
    msg=p.stdout+p.stderr;print(msg,end='');assert (p.returncode==0)==ok,msg;return msg

def main():
    p=argparse.ArgumentParser();p.add_argument('--exe',type=Path,required=True);p.add_argument('--stage-exe',type=Path,required=True);p.add_argument('--source',required=True);a=p.parse_args()
    assert len(a.source)==40 and all(c in '0123456789abcdef' for c in a.source)
    with tempfile.TemporaryDirectory(prefix='tc-composter-') as tmp:
        base=Path(tmp).resolve();stage=base/'stage';prep=a.stage_exe.resolve(strict=True)
        result=subprocess.run([str(prep),str(stage)],capture_output=True,text=True,check=True,timeout=180);print(result.stdout)
        assert 'COMPOSTER_STAGE_OK' in result.stdout
        original=snap(stage);assert len(original)==3
        assert subprocess.run([str(prep),str(stage)],capture_output=True,timeout=180).returncode!=0 and snap(stage)==original
        package=base/'package';root=package/'qa-end-nativo';shutil.copytree(stage,root)
        exe=package/('TechCraft-QA.exe' if os.name=='nt' else 'TechCraft-QA');shutil.copy2(a.exe.resolve(strict=True),exe)
        for slug in ('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural','qa-pearl-clock','qa-mansao-nativa'):
            write(root/'mundos'/slug/'meta.cfg','selector only\n');write(root/'mundos'/slug/'mundo.dvxl','selector only\n')
        for rel,val in {'qa-astra-root.txt':'TECHCRAFT QA ASTRA ROOT 1\n','qa-end-procedural.txt':'TECHCRAFT QA END PROCEDURAL 1\n','qa-pearl-root.txt':'TECHCRAFT QA PEARL ROOT 1\n','mundos/qa-pearl-clock/qa-pearl-world.txt':'TECHCRAFT QA PEARL ROOM 1\n'}.items():write(root/rel,val)
        manifest=package/'previa-manifesto.json';ident={'tipo':'previa-geral-31','fonte':a.source,'sha256':'0'*64,'sha256_qa':sha(exe),'qa_composter_room':True}
        write(manifest,json.dumps(ident));write(root/'techcraft-geral-root.txt',f'TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-31\nsource={a.source}\nexe_sha256={sha(exe)}\nrelative=qa-end-nativo');write(root/'atualizador.txt','off\n')
        jar=package/'fixture.jar';write(jar,'selector path only; no assets')
        save=root/'qa-composter-entity/scene.cpq';before=snap(root)
        launch(exe,root,jar,t=False,ok=False)
        d=dict(ident);del d['qa_composter_room'];write(manifest,json.dumps(d))
        assert 'TECHCRAFT_LAUNCH_ROOT_REFUSED Flags' in launch(exe,root,jar,ok=False)
        write(manifest,json.dumps(dict(ident,tipo='previa-geral-30')))
        assert 'TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest' in launch(exe,root,jar,ok=False)
        write(manifest,json.dumps(ident));marker=root/'qa-composter-entity/qa-composter-room.txt';data=marker.read_bytes();write(marker,'wrong')
        assert 'TECHCRAFT_LAUNCH_ROOT_REFUSED Marker' in launch(exe,root,jar,ok=False)
        marker.write_bytes(data);assert snap(root)==before
        assert 'COMPOSTER_PROCESS_OK T=1 spent=8 failed_roll=1 ticks=20 physical_reopens=3 named_remainder=1 stale_refused=1 native_empty=1 ready_reader_refused=2 replace_reset=1 normal_menu=0 player_use=0' in launch(exe,root,jar)
        after=snap(root);assert set(after)==set(before) and all(after[k]==v for k,v in before.items() if k!='qa-composter-entity/scene.cpq') and sha(save)!=before['qa-composter-entity/scene.cpq']
        assert snap(stage)==original
        launch(exe,root,jar,ok=False);assert snap(root)==after
        print('COMPOSTER_PROCESS_COPY_OK source_unchanged=1 other_rooms_unchanged=1 capability_missing=1 prior_version=1 wrong_marker=1 repeat_refused=1 normal_refused=1')
if __name__=='__main__': main()
