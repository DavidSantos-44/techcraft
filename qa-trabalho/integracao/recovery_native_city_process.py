"""Normal generated Ancient City chest with an authored local table."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="native-city-echo-") as t:
    root=Path(t);(root/"mundos").mkdir();shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-recovery-native-city-process.txt").write_bytes(b"TECHCRAFT NATIVE CITY ECHO DISPOSABLE PROCESS 1\n")
    data=root/"authored-data";loot=data/"data/minecraft/loot_table/chests/ancient_city.json";loot.parent.mkdir(parents=True)
    loot.write_text('{"type":"minecraft:chest","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:echo_shard","functions":[{"function":"minecraft:set_count","count":2}]}]}]}',encoding="ascii")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT=str(data),TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-native-city-echo-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout);assert p.returncode==0 and "RECOVERY_NATIVE_CITY_LOCAL_OK" in p.stdout
