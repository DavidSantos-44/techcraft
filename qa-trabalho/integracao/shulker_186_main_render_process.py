"""Actual standalone main-profile render process in an owned CI fixture root.
No special game flags, no user save, no network assets.
"""
import os, shutil, subprocess, sys, time
from pathlib import Path
exe=Path(sys.argv[1]).resolve();root=Path(sys.argv[2]).resolve()
assert exe.is_file() and root.is_dir()
assert len(list((root/"mundos").glob("*/mundo.dvxl")))==1
game=root/"TechCraft";assert not game.exists();shutil.copy2(exe,game)
log=root/"jogo.log"
if log.exists():log.unlink() # only the just-authored disposable fixture root
env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
env.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"),GEODO_MAIN_RENDER_PROOF="1",JOGO_SEM_PAUSA="1")
with (root/"render.stdout").open("wb") as stdout:
    p=subprocess.Popen([str(game)],cwd=root,env=env,stdout=stdout,stderr=subprocess.STDOUT)
    def contents():return log.read_text(encoding="utf-8",errors="replace") if log.exists() else ""
    def wait(marker,seconds):
        for _ in range(seconds*2):
            if p.poll() is not None:raise RuntimeError(f"normal game exited {p.returncode}: {contents()[-4000:]}")
            s=contents()
            if marker in s:return
            time.sleep(.5)
        raise RuntimeError(f"missing {marker}: {contents()[-5000:]}")
    try:
        wait("primeiro frame apresentado",180)
        windows=subprocess.check_output(["xdotool","search","--onlyvisible","--pid",str(p.pid)],encoding="utf-8").split()
        assert windows
        win=windows[-1]
        subprocess.check_call(["xdotool","windowfocus","--sync",win])
        subprocess.check_call(["xdotool","key","Return"]);time.sleep(2)
        subprocess.check_call(["xdotool","key","Return"])
        wait("SHULKER_GEODO_MAIN_PROFILE_LIVE_BODY_OK",120)
        wait("SHULKER_GEODO_MAIN_PROFILE_DRAW_PRESENT_OK",120)
        time.sleep(2)
        s=contents();print(s)
        assert "gpu: erro nao capturado" not in s and "gpu: device perdido" not in s
        print("SHULKER_GEODO_MAIN_ACTUAL_GPU_OK normal_args=1 live_body=1 upload_draw_present=1 no_device_error=1 software_only=1")
    finally:
        if p.poll() is None:
            p.terminate()
            try:p.wait(timeout=15)
            except subprocess.TimeoutExpired:p.kill();p.wait()
