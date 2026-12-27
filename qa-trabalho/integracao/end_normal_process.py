"""Real standalone executable, original local catalog interface, new ordinary world.
All generated catalog data is authored test material; never a client JAR.
"""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from java_end_g47_fixture import make

def run(exe, root, env, flag, marker):
    p = subprocess.run([str(exe), flag], cwd=root, env=env, text=True, encoding="utf8",
                       errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    print(p.stdout, flush=True)
    assert p.returncode == 0 and marker in p.stdout, (p.returncode, marker)
    if flag=="--techcraft-end-normal-process-proof" and os.environ.get("TECHCRAFT_EXPECT_PEARL_EJN1")=="1":
        assert "PEARL_EJN1_GATEWAY_APP_OK" in p.stdout

def main(exe):
    with tempfile.TemporaryDirectory(prefix="end-common-process-") as temp:
        temp = Path(temp)
        jar = temp/"authored.jar"
        make(jar)
        root = temp/"normal"
        fallback = temp/"fallback"
        before = {}
        for d in [root, fallback]:
            (d/"mundos").mkdir(parents=True)
            shutil.copy2(exe, d/"TechCraft.exe")
            (d/"atualizador.txt").write_text("off", encoding="ascii")
            (d/"qa-end-normal-process-proof.txt").write_bytes(b"TECHCRAFT ORDINARY END DISPOSABLE PROCESS PROOF 1\n")
        env = {k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")
               and k.upper() not in ("TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT")}
        env.update(TECHCRAFT_UPDATE_URL="off", JOGO_SEM_PAUSA="1", TECHCRAFT_JAVA_REF=str(jar), SONS_MINECRAFT="off", TEXTURAS_MINECRAFT="off")
        run(root/"TechCraft.exe", root, env, "--techcraft-end-normal-process-proof", "END_NORMAL_ACTUAL_PROCESS_OK")
        saved = [(p, p.read_bytes()) for p in (root/"mundos").glob("*/mundo.dvxl")]
        assert len(saved) == 2 and sum(b.startswith(b"EJN1") for _,b in saved) == 1
        bad = dict(env, TECHCRAFT_JAVA_REF=str(temp/"absent.jar"))
        run(root/"TechCraft.exe", root, bad, "--techcraft-end-normal-refusal-proof", "END_NORMAL_WRONG_LOCAL_SOURCE_PROCESS_REFUSED save_unchanged=1")
        for p,b in saved:
            assert p.read_bytes() == b
        run(fallback/"TechCraft.exe",fallback,dict(env,DADOS_MINECRAFT="off"),"--techcraft-end-normal-fallback-proof","END_NORMAL_NO_LOCAL_FALLBACK_PROCESS_OK")
        print("END_NORMAL_STANDALONE_INTEGRATION_OK new_ejn1=1 old_dvxl=1 wrong_source_unchanged=1 no_local_fallback=1")
if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
