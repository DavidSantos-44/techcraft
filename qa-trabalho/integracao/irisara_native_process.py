"""Actual signed native App menu state and cold witnesses. No user data/media."""
import os,shutil,subprocess,sys
from pathlib import Path
from disposable_stage_cleanup import owned_stage_dir
exe=Path(sys.argv[1]).resolve()
native=Path(sys.argv[2]).resolve()
wander=Path(sys.argv[3]).resolve()
out=Path(sys.argv[4]).resolve()
out.mkdir(parents=False,exist_ok=False)
for stage,marker,sign,command,wants in [
 (native,"qa-parrot-open-proof.txt",b"TECHCRAFT PARROT DISPOSABLE PROCESS 1\n","--techcraft-parrot-open-proof",
  ["IRISARA_NATIVE_FOLLOW_WITNESS_OK","IRISARA_NATIVE_SHOULDER_WITNESS_OK","IRISARA_NATIVE_PARTY_WITNESS_OK","PARROT_APP_OPEN_OK","PARROT_SHOULDER_APP_OK"]),
 (wander,"qa-parrot-wander-proof.txt",b"TECHCRAFT PARROT WANDER DISPOSABLE PROCESS 1\n","--techcraft-parrot-wander-proof",
  ["IRISARA_NATIVE_PERCH_WITNESS_OK","PARROT_WANDER_OPEN_OK"])]:
    with owned_stage_dir(prefix="irisara-native-") as tmp:
        root=Path(tmp)/"stage";shutil.copytree(stage,root);shutil.copy2(exe,root/"TechCraft.exe")
        (root/"atualizador.txt").write_text("off",encoding="ascii")
        (root/marker).write_bytes(sign)
        (root/"empty-java").mkdir();(root/"empty-appdata").mkdir()
        env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
        env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"))
        p=subprocess.run([str(root/"TechCraft.exe"),command],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=900)
        print(p.stdout);assert p.returncode==0
        for marker in wants:assert marker in p.stdout,marker
        rows=list((root/"mundos").glob("*/mundo.dvxl"));assert len(rows)==1 and rows[0].is_file() and not rows[0].is_symlink()
        if stage==native:
            raw=rows[0].read_bytes();assert raw[4:8]==b"PRA1",raw[:8]
            (out/"actual-PRA1.dvxl").write_bytes(raw)
