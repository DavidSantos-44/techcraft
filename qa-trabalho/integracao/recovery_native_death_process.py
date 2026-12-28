"""Actual ordinary game executable, no local assets or signed QA room."""
import os,shutil,subprocess,sys,tempfile,time
from pathlib import Path

def run_proof(command,root,env):
    # Wait for the real process and close its pipes even on timeout.
    # Do not leave the copied executable open by our own Popen handle.
    with subprocess.Popen(command,cwd=root,env=env,stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT,encoding="utf-8",errors="replace") as child:
        try:
            output,_=child.communicate(timeout=300)
        except subprocess.TimeoutExpired:
            child.kill()
            child.communicate()
            child.wait()
            raise
        status=child.wait()
    del child
    return status,output

def remove_disposable(temp):
    # Windows can hold an exited image briefly (sharing violation32).
    # This is a bounded cleanup retry, NOT an ignored cleanup failure.
    for attempt in range(41):
        try:
            temp.cleanup()
            if attempt:print(f"RECOVERY_NATIVE_DEATH_CLEANUP_OK retries={attempt}")
            return
        except PermissionError as err:
            if os.name!="nt" or getattr(err,"winerror",None)!=32 or attempt==40:
                raise
            time.sleep(0.25)

exe=Path(sys.argv[1]).resolve()
temp=tempfile.TemporaryDirectory(prefix="recovery-death-native-")
try:
    root=Path(temp.name);(root/"mundos").mkdir();shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-recovery-native-death-process.txt").write_bytes(b"TECHCRAFT NATIVE DEATH TARGET DISPOSABLE PROCESS 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") or k in ("TECHCRAFT_NATIVE_DEATH_BEFORE","TECHCRAFT_NATIVE_DEATH_AFTER")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    status,output=run_proof([str(root/"TechCraft.exe"),"--techcraft-native-death-proof"],root,env)
    print(output);assert status==0 and "RECOVERY_NATIVE_DEATH_ACTUAL_OK" in output
finally:
    remove_disposable(temp)
