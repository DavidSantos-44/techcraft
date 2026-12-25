"""Synthetic local JAR only; native R chest marginal integration. No client downloads."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import warnings
import zipfile
from recovery_g40_process import fixture

KEY="data/minecraft/loot_table/chests/ancient_city.json"
TABLE={"type":"minecraft:chest","random_sequence":"minecraft:chests/ancient_city","pools":[
    {"rolls":1,"bonus_rolls":0,"entries":[{"type":"minecraft:item","name":"minecraft:echo_shard","weight":1,
        "functions":[{"function":"minecraft:set_count","count":8}]}]},
    {"rolls":1,"bonus_rolls":0,"entries":[{"type":"minecraft:item","name":"minecraft:disc_fragment_5","weight":3},
        {"type":"minecraft:item","name":"minecraft:book","weight":2,"functions":[{"function":"minecraft:enchant_randomly"}]}]}]}
def append(path,table):
    with zipfile.ZipFile(path,"a",zipfile.ZIP_DEFLATED) as z:
        z.writestr(KEY,json.dumps(table,separators=(",",":")))

def main():
    exe,stage=(Path(a).resolve(strict=True) for a in sys.argv[1:3])
    sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
    src=subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()
    clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
    ext=".exe" if os.name=="nt" else ""
    with tempfile.TemporaryDirectory(prefix="tc-r-echo-g41-") as tmp:
        pkg=Path(tmp).resolve()
        copy=pkg/("TechCraft-Recovery"+ext);shutil.copy2(exe,copy)
        local=pkg/"synthetic-echo.jar";fixture(local);append(local,TABLE);digest=sha(local)
        missing=pkg/"missing.jar";fixture(missing)
        duplicate=pkg/"duplicate.jar";shutil.copy2(local,duplicate)
        with warnings.catch_warnings():
            warnings.simplefilter("ignore");append(duplicate,TABLE)
        changed=pkg/"changed.jar";fixture(changed)
        changed_table=json.loads(json.dumps(TABLE));changed_table["pools"][0]["entries"][0]["functions"][0]["count"]=7
        append(changed,changed_table)
        bad=pkg/"bad.jar";fixture(bad)
        bad_table=json.loads(json.dumps(TABLE));bad_table["pools"][0]["entries"][0]["type"]="minecraft:tag"
        append(bad,bad_table)
        def run(args,env,cwd,ok,expect):
            p=subprocess.run([str(i) for i in args],cwd=cwd,env=env,capture_output=True,text=True,timeout=180)
            msg=p.stdout+p.stderr;print(msg,flush=True)
            assert (p.returncode==0)==ok,(p.returncode,msg)
            assert expect in msg,(expect,msg)
        root=pkg/"qa-bussola-recuperacao"
        for source,expect in [(missing,"loot entry absent"),(duplicate,"duplicate or oversized"),(bad,"unsupported weighted entry")]:
            run([stage,root,"--echo-local",source],clean,pkg,False,expect)
            assert not root.exists()
        run([stage,root,"--echo-local",local],clean,pkg,True,"RECOVERY_ECHO_STAGE_OK count=8")
        world=root/"mundos/qa-bussola-recuperacao/mundo.dvxl";before=world.read_bytes()
        assert b"RCP1" in before
        hd=sha(copy)
        manifest={"tipo":"previa-geral-41","fonte":src,"sha256":"1"*64,"sha256_perf":"2"*64,
                  "sha256_stonecutter":"3"*64,"sha256_shelf":"4"*64,"sha256_recovery":hd}
        (pkg/"previa-manifesto.json").write_text(json.dumps(manifest),encoding="utf8")
        (root/"techcraft-geral-root.txt").write_bytes(f"TECHCRAFT GERAL ROOT 1\nmode=R\ntipo=previa-geral-41\nsource={src}\nexe_sha256={hd}\nrelative=qa-bussola-recuperacao".encode())
        env={**clean,"TECHCRAFT_GERAL_LAUNCH_MODE":"R","TECHCRAFT_GERAL_LAUNCH_ROOT":str(root),
            "TECHCRAFT_QA_RECOVERY_COMPASS":"1","TECHCRAFT_QA_RECOVERY_ROOT":str(root),
            "TECHCRAFT_UPDATE_URL":"off","TECHCRAFT_JAVA_REF":str(local)}
        run([copy,"--techcraft-launch-root-check"],env,root,True,"RECOVERY_RUNTIME_ROOT_OK active=1 item=1 echo=1")
        run([copy,"--techcraft-launch-root-check"],{**env,"TECHCRAFT_JAVA_REF":str(missing)},root,False,"loot entry absent")
        run([copy,"--techcraft-launch-root-check"],{**env,"TECHCRAFT_JAVA_REF":str(changed)},root,False,"source/catalog digest mismatch")
        run([copy,"--techcraft-launch-root-check"],{**env,"TECHCRAFT_QA_SHELF":"1"},root,False,"TECHCRAFT_LAUNCH_ROOT_REFUSED")
        run([copy,"--techcraft-recovery-echo-process-proof"],env,root,False,"Dedicated echo disposable proof required")
        assert world.read_bytes()==before
        (root/"qa-recovery-echo-proof.txt").write_bytes(b"TECHCRAFT R ECHO DISPOSABLE PROOF 1\n")
        run([copy,"--techcraft-recovery-echo-process-proof"],env,root,True,"RECOVERY_ECHO_REAL_CHEST_OK count=8 clicks=2 native_reopens=2 chest_empty=1 no_reroll=1")
        assert world.read_bytes()!=before and sha(local)==digest
        run([copy,"--techcraft-recovery-echo-process-proof"],env,root,False,"Not a fresh echo stage")
        print("RECOVERY_ECHO_G41_GATE_OK missing_refused=2 duplicate_refused=1 unsupported_refused=1 changed_refused=1 crossed_refused=1 source_unchanged=1 real_chest=1 synthetic=1")
if __name__=="__main__":
    main()
