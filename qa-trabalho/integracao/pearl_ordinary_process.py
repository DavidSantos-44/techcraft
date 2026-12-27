"""Ordinary launch, isolated copy; never touches existing user worlds."""
import os,shutil,subprocess,sys,tempfile
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="pearl-ordinary-") as tmp:
    root=Path(tmp);(root/"mundos").mkdir();shutil.copy2(exe,root/"TechCraft.exe")
    (root/"atualizador.txt").write_text("off",encoding="ascii")
    (root/"qa-pearl-ordinary-proof.txt").write_bytes(b"TECHCRAFT PEARL ORDINARY DISPOSABLE 1\n")
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") or k in ("TECHCRAFT_NATIVE_PEARL_WITNESS","TECHCRAFT_PEARL_TRANSIT_WITNESS")}
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",DADOS_MINECRAFT="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off")
    p=subprocess.run([str(root/"TechCraft.exe"),"--techcraft-pearl-ordinary-proof"],cwd=root,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",timeout=300)
    print(p.stdout);assert p.returncode==0 and "PEARL_ORDINARY_APP_OK" in p.stdout and "PEARL_ORDINARY_HANGING_APP_OK" in p.stdout
    if os.environ.get("TECHCRAFT_EXPECT_PEARL_TICKETS")=="1":
        assert "PEARL_COLLISION_WORKER_OK" in p.stdout and "PEARL_GATEWAY_REAL_APP_OK" in p.stdout

    if os.environ.get("TECHCRAFT_EXPECT_PEARL_TRANSIT")=="1":
        assert "PEARL_END_TRANSIT_APP_OK" in p.stdout
        assert "genuine_platform=1 missing_border_refused=1 occupied_arrival_refused=1 two_height_ray=1" in p.stdout

    if os.environ.get("TECHCRAFT_EXPECT_PEARL_REMOTE")=="1":
        assert "PEARL_REMOTE_END_APP_OK hot_owner=1 actual_inactive_collision=1 no_player_portal=1 raw5=1 debit1=1 terminal_once=1 cold_reopen=1" in p.stdout
