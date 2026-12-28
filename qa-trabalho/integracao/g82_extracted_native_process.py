"""Exact extracted release native cold processes, on fresh CI copies only."""
import hashlib,json,os,shutil,subprocess,sys,tempfile,zipfile
from pathlib import Path
from vesper_native_process import png
from disposable_stage_cleanup import owned_stage_dir
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def saves(root):return {p.relative_to(root).as_posix():sha(p) for p in root.rglob("mundo.dvxl")}
def clean(root):
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",JOGO_SEM_PAUSA="1",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
    (root/"empty-java").mkdir(exist_ok=True);(root/"empty-appdata").mkdir(exist_ok=True)
    return env
def run(exe,args,root,env,markers,ok=True):
    p=subprocess.run([str(exe),*args],cwd=root,env=env,capture_output=True,encoding="utf-8",errors="replace",timeout=240)
    s=p.stdout+p.stderr;print(s,flush=True)
    assert (p.returncode==0)==ok
    assert all(m in s for m in markers),markers
    return s
def untouched(before,root,excepts=()):
    after=saves(root);assert set(after)==set(before)
    assert all(v==after[k] for k,v in before.items() if k not in excepts)
def t_env(copy,local):
    root=copy/"Morcego-T"/"qa-end-nativo";env=clean(copy)
    env.update(TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1",TECHCRAFT_JAVA_REF=str(local))
    return root,env
def main(root,expiry):
    before=saves(root);m=json.loads((root/"versao-geral82.json").read_text(encoding="utf-8"));cow=bool(m["cow_scope"])
    with owned_stage_dir(prefix="g82-release-cold-") as d:
        d=Path(d)
        for slug,marker,sign,arg,proof in [
            ("papagaio-domar-e-seguir","qa-parrot-open-proof.txt","TECHCRAFT PARROT DISPOSABLE PROCESS 1\n","--techcraft-parrot-open-proof",("IRISARA_NATIVE_FOLLOW_WITNESS_OK","IRISARA_NATIVE_PARTY_WITNESS_OK","IRISARA_NATIVE_SHOULDER_WITNESS_OK","PARROT_APP_OPEN_OK","PARROT_SHOULDER_APP_OK")),
            ("papagaio-poleiros-e-festa","qa-parrot-wander-proof.txt","TECHCRAFT PARROT WANDER DISPOSABLE PROCESS 1\n","--techcraft-parrot-wander-proof",("IRISARA_NATIVE_PERCH_WITNESS_OK","PARROT_WANDER_OPEN_OK"))]:
            copy=d/slug;shutil.copytree(root,copy);h=saves(copy)
            (copy/marker).write_bytes(sign.encode("ascii"))
            run(copy/"TechCraft.exe",[arg],copy,clean(copy),proof)
            untouched(h,copy,("mundos/"+slug+"/mundo.dvxl",))
        local=d/"authored-T.jar"
        with zipfile.ZipFile(local,"x") as z:
            z.writestr("assets/minecraft/textures/entity/bat.png",png(64,64));z.writestr("assets/minecraft/textures/entity/endermite.png",png(64,32))
        for slug,marker,sign,arg,required in [
            ("qa-morcego-nativo","qa-bat-process-copy.txt",b"TECHCRAFT BAT QA PROCESS COPY 1\n","--techcraft-qa-bat-native-probe","BAT_NATIVE_ACTUAL_PROCESS_OK"),
            ("qa-endermite-nativo","qa-endermite-process-copy.txt",b"TECHCRAFT ENDERMITE QA PROCESS COPY 1\n","--techcraft-qa-endermite-native-probe","ENDERMITE_NATIVE_ACTUAL_PROCESS_OK")]:
            copy=d/slug;shutil.copytree(root,copy);r,env=t_env(copy,local);exe=copy/"Morcego-T"/"techcraft-morcego-t.exe"
            if slug=="qa-endermite-nativo":
                # Only separate CI copy receives the existing exact proof-expiry witness.
                shutil.copy2(expiry/"mundos"/slug/"mundo.dvxl",r/"mundos"/slug/"mundo.dvxl")
            h=saves(copy);(r/marker).write_bytes(sign)
            run(exe,[arg],r,env,[required])
            untouched(h,copy,("Morcego-T/qa-end-nativo/mundos/"+slug+"/mundo.dvxl",))
            # Same exact executable with ordinary/foreign T claims cannot admit the signed archive.
            run(copy/"TechCraft.exe",["--techcraft-launch-root-check"],r,env,["TECHCRAFT_LAUNCH_ROOT_REFUSED"],False)
        if cow:
            copy=d/"cow";shutil.copytree(root,copy);r=copy/"Vaca-QA";exe=r/"techcraft-cow-qa.exe";h=saves(copy)
            env=clean(copy)
            # Both package executables reject all private Cow reserved args before normal/T launch.
            for wrong in [copy/"TechCraft.exe",copy/"Morcego-T"/"techcraft-morcego-t.exe"]:
                for arg in ["--techcraft-qa-normal-cow-room","--techcraft-qa-normal-cow-prepare","--techcraft-qa-normal-cow-process-proof"]:
                    run(wrong,[arg],r,env,["GENERAL82_PRIVATE_COW_WRONG_EXE_REFUSED"],False)
            assert not (r/"jogo.log").exists() and not (copy/"jogo.log").exists()
            for args,scope in [([],r),(["--techcraft-qa-normal-cow-room","extra"],r),(["--techcraft-qa-normal-cow-room"],copy)]:
                run(exe,args,scope,env,["NORMAL_COW_PLAYABLE_REFUSED"],False)
            untouched(h,copy)
            # Owner process proof, with only the existing authentic disposable marker.
            (r/"qa-normal-cow-process-proof.txt").write_bytes(b"TECHCRAFT NORMAL COW DISPOSABLE PROCESS PROOF 1\n")
            export=Path(os.environ["RUNNER_TEMP"])/"cow-playable-proof-export";assert not export.exists()
            env["TC_NORMAL_COW_PLAYABLE_EXPORT"]=str(export)
            run(exe,["--techcraft-qa-normal-cow-process-proof"],r,env,["NORMAL_COW_PLAYABLE_PROCESS_OK"])
            untouched(h,copy,("Vaca-QA/mundos/qa-vaca-normal/mundo.dvxl",))
            print("G82_EXTRACTED_PRIVATE_COW_COLD_OK true_owner_process=1 no_normal_egg=1")
    assert saves(root)==before
    print("G82_EXTRACTED_RELEASE_COLD_SCOPES_OK native_parrot2=1 T_bat_mite2=1 foreign_T_refused=1 pristine_source=1")
if __name__=="__main__":main(Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve())
