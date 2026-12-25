"""Dedicated C actual App proof. All recipe/model/PNG fixtures synthetic,
not Java assets; the interactive launcher uses only the player's local JAR."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib


def png():
    # Deliberately synthetic flat-color RGBA: a parser/model-binding witness.
    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload))
    row = b"\x00" + b"\x88\x99\xaa\xff" * 256
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 256, 256, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(row * 256)) + chunk(b"IEND", b"")


def local_fixture(path, missing=False):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        def put(name, obj):
            z.writestr(name, json.dumps(obj).encode())
        data = "data/minecraft/"
        art = "assets/minecraft/"
        put(data + "recipe/stonecutter.json", {"type":"minecraft:crafting_shaped","pattern":[" I ","SSS"],
            "key":{"I":{"item":"minecraft:iron_ingot"},"S":{"item":"minecraft:stone"}},
            "result":{"id":"minecraft:stonecutter","count":1}})
        put(data + "recipe/qa_stone_bricks.json", {"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:stone"},"result":{"id":"minecraft:stone_bricks","count":1}})
        put(data + "recipe/qa_slab.json", {"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}})
        put(data + "loot_table/blocks/stonecutter.json", {"type":"minecraft:block","pools":[{"bonus_rolls":0,"rolls":1,"conditions":[{"condition":"minecraft:survives_explosion"}],"entries":[{"type":"minecraft:item","name":"minecraft:stonecutter"}]}],"random_sequence":"minecraft:blocks/stonecutter"})
        for tag in ("mineable/pickaxe","mineable/axe","mineable/hoe","mineable/shovel","needs_stone_tool","needs_iron_tool","needs_diamond_tool"):
            put(data + "tags/block/" + tag + ".json", {"values":["minecraft:stonecutter"] if tag=="mineable/pickaxe" else []})
        put(art + "blockstates/stonecutter.json", {"variants": {"facing="+f: {"model":"minecraft:block/stonecutter", **({"y":angle} if angle else {})} for f,angle in [("north",0),("east",90),("south",180),("west",270)]}})
        put(art + "models/block/stonecutter.json", {"textures":{f:"minecraft:block/stonecutter_"+f for f in ("top","side","bottom","saw")},
            "elements":[{"from":[0,0,0],"to":[16,9,16],"faces":{f:{"texture":"#"+("top" if f=="up" else "bottom" if f=="down" else "side")} for f in ("up","down","north","south","east","west")}},
            {"from":[2,9,4],"to":[6,12,12],"faces":{"east":{"texture":"#saw"},"west":{"texture":"#saw"}}}]})
        z.writestr(art+"textures/gui/container/stonecutter.png",png())
        for name in ("stonecutter_top","stonecutter_side","stonecutter_bottom","stonecutter_saw","stone","dirt","grass_block_top","grass_block_side","sand","gravel","oak_log","oak_leaves","water_still","jungle_log_top","acacia_log_top"):
            if not(missing and name=="stonecutter_saw"):
                z.writestr(art+"textures/block/"+name+".png",png())


def main():
    exe, scene = (Path(arg).resolve(strict=True) for arg in sys.argv[1:3])
    source = subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()
    sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory(prefix="tc-g39-stonecutter-") as tmp:
        pkg=Path(tmp).resolve()
        copy=pkg/("TechCraft-Stonecutter.exe" if os.name=="nt" else "TechCraft-Stonecutter"); shutil.copy2(exe,copy)
        digest=sha(copy)
        normal=pkg/("TechCraft.exe" if os.name=="nt" else "TechCraft");normal.write_bytes(b"normal only")
        perf=pkg/("TechCraft-Perf.exe" if os.name=="nt" else "TechCraft-Perf");perf.write_bytes(b"performance only")
        oldqa=pkg/"oldqa.identity";oldqa.write_bytes(b"legacy QA only")
        root=pkg/"qa-cortador-pedra";subprocess.check_call([str(scene),str(root)])
        world=root/"mundos/qa-cortador-pedra/mundo.dvxl"
        original=world.read_bytes()
        jar=pkg/"synthetic.jar";local_fixture(jar)
        missing=pkg/"synthetic-missing.jar";local_fixture(missing,True)
        jar_sha=sha(jar)
        manifest=pkg/"previa-manifesto.json"
        modern={"tipo":"previa-geral-39","fonte":source,"sha256":sha(normal),"sha256_perf":sha(perf),"sha256_stonecutter":digest,
                "qa_grindstone_room":True,"qa_golem_creation":True,"golem_creation_manifest_sha256":"a"*64,
                "qa_connectivity_map_ab":True,"malha_map_helper_sha256":"b"*64,"malha_preparador_sha256":"c"*64}
        def set_manifest(m,mode):
            manifest.write_text(json.dumps(m),encoding="utf-8")
            (root/"techcraft-geral-root.txt").write_bytes(f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={m['tipo']}\nsource={source}\nexe_sha256={digest}\nrelative=qa-cortador-pedra".encode())
        set_manifest(modern,"C")
        clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
        env={**clean,"TECHCRAFT_GERAL_LAUNCH_MODE":"C","TECHCRAFT_GERAL_LAUNCH_ROOT":str(root),
             "TECHCRAFT_QA_STONECUTTER":"1","TECHCRAFT_QA_STONECUTTER_ROOT":str(root),"TECHCRAFT_UPDATE_URL":"off",
             "TECHCRAFT_JAVA_REF":str(jar)}
        def run(ok, env=env,cwd=root,proof=False,expected=""):
            result=subprocess.run([str(copy), "--techcraft-stonecutter-process-proof" if proof else "--techcraft-launch-root-check"],env=env,cwd=cwd,capture_output=True,text=True,timeout=180)
            msg=result.stdout+result.stderr
            print(msg,flush=True)
            assert (result.returncode==0)==ok, result.returncode
            assert expected in msg, expected
            return msg
        run(True,expected="STONECUTTER_RUNTIME_ROOT_OK active=1 item=1 block=1 recipe=1")
        if os.name=="nt":
            scripts=Path("jogo/qa/visual-b")
            for name in ("Liga-Raiz-Geral.ps1","Resolve-Java-Geral39.ps1","Jogar-Cortador-Geral40.ps1"):
                shutil.copy2(scripts/name,pkg/name)
            result=subprocess.run(["powershell.exe","-NoProfile","-ExecutionPolicy","Bypass","-File",str(pkg/"Jogar-Cortador-Geral40.ps1"),"-CheckOnly"],env={**clean,"TECHCRAFT_JAVA_REF":str(jar)},cwd=pkg,capture_output=True,text=True,timeout=180)
            msg=result.stdout+result.stderr;print(msg,flush=True)
            assert result.returncode==0 and "STONECUTTER_RUNTIME_ROOT_OK active=1 item=1 block=1 recipe=1" in msg
            assert "mode=C" in msg
            print("STONECUTTER_G39_WINDOWS_LAUNCHER_OK mode=C source_local=1")
        assert world.read_bytes()==original
        run(False,proof=True,expected="Dedicated disposable C process proof marker required")
        # Duplicate and swapped C identities, plus wrong flags.
        for other in (sha(normal),sha(perf)):
            set_manifest({**modern,"sha256_stonecutter":other},"C")
            run(False,expected="TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest")
        set_manifest(modern,"C")
        for key,value in [("TECHCRAFT_GERAL_LAUNCH_MODE","T"),("TECHCRAFT_QA_STONECUTTER","0"),("TECHCRAFT_QA_STONECUTTER_ROOT",str(pkg)),("TECHCRAFT_QA_GRINDSTONE_ROOM","1"),("TECHCRAFT_QA_MESH_BITSET","1")]:
            run(False,env={**env,key:value},expected="TECHCRAFT_LAUNCH_ROOT_REFUSED")
        # Existing G40 caps retain the same separate hashes; legacy G31 T still works.
        set_manifest({**modern,"tipo":"previa-geral-40"},"C")
        run(True,expected="TECHCRAFT_LAUNCH_ROOT_OK mode=C")
        set_manifest({**modern,"tipo":"previa-geral-41","sha256_recovery":"a"*64,"sha256_shelf":"b"*64},"C")
        run(True,expected="TECHCRAFT_LAUNCH_ROOT_OK mode=C")
        print("STONECUTTER_G41_RL_COMBINED_MANIFEST_OK C=1 recovery=1 shelf=1")
        legacy={"tipo":"previa-geral-31","fonte":source,"sha256":sha(normal),"sha256_qa":sha(oldqa),"sha256_stonecutter":digest}
        set_manifest(legacy,"T")
        run(True,env={**env,"TECHCRAFT_GERAL_LAUNCH_MODE":"T"},expected="TECHCRAFT_LAUNCH_ROOT_OK mode=T")
        run(False,expected="TECHCRAFT_LAUNCH_ROOT_REFUSED")
        set_manifest(modern,"C")
        run(True,env=clean,cwd=pkg,expected="STONECUTTER_RUNTIME_ROOT_OK active=0 item=0 block=0 recipe=0")
        run(False,env={**env,"TECHCRAFT_JAVA_REF":str(missing)},proof=True,expected="STONECUTTER_RUNTIME_REFUSED")
        assert world.read_bytes()==original
        for mode,rel in [("N","mundo-livre"),("T","qa-end-nativo"),("S","mundo-nascentes-piloto")]:
            other=pkg/rel;(other/"mundos").mkdir(parents=True);(other/"atualizador.txt").write_bytes(b"off\n")
            oenv={**clean,"TECHCRAFT_GERAL_LAUNCH_MODE":mode,"TECHCRAFT_GERAL_LAUNCH_ROOT":str(other),"TECHCRAFT_UPDATE_URL":"off","TECHCRAFT_JAVA_REF":str(jar)}
            run(False,env=oenv,cwd=other,expected="TECHCRAFT_LAUNCH_ROOT_REFUSED")
        (root/"qa-stonecutter-process-proof.txt").write_bytes(b"TECHCRAFT STONECUTTER DISPOSABLE PROCESS PROOF 1\n")
        run(True,proof=True,expected="STONECUTTER_PROCESS_APP_OK craft=1 actual_ui=1 placed=1 cut=1 break=1")
        assert world.read_bytes()!=original and world.read_bytes().startswith(b"STC1")
        assert world.with_suffix(".before-stc").read_bytes()==original
        assert sha(jar)==jar_sha
        print("STONECUTTER_G39_C_PROCESS_GATE_OK C=1 G40=1 G31_T=1 normal_off=1 cross_scope=8 duplicate_hash=2 missing_local_refused=1 legacy_backup=1 local_unchanged=1 actual_app=1 synthetic=1")
if __name__=="__main__":
    main()
