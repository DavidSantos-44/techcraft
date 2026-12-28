"""Combined G82 actual ordinary no-args visible menu + native Geodo title reset.
Only disposable CI stage; no user saves, no external assets. Reuses existing input helpers.
"""
import os,shutil,subprocess,sys,time
from pathlib import Path
from vesper_native_process import start_windows_input,start_linux_input
exe=Path(sys.argv[1]).resolve();root=Path(sys.argv[2]).resolve()
assert exe.is_file() and root.is_dir()
assert len(list((root/"mundos").glob("*/mundo.dvxl")))==1
game=root/("TechCraft.exe" if os.name=="nt" else "TechCraft")
assert not game.exists();shutil.copy2(exe,game)
log=root/"jogo.log"
if log.exists():log.unlink()
env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
env.update(TECHCRAFT_UPDATE_URL="off",TEXTURAS_MINECRAFT="off",SONS_MINECRAFT="off",DADOS_MINECRAFT="off",MINECRAFT_HOME=str(root/"empty-java"),APPDATA=str(root/"empty-appdata"),GEODO_MAIN_RENDER_PROOF="1",JOGO_SEM_PAUSA="1")
with (root/"g82-render.stdout").open("wb") as out:
    p=subprocess.Popen([str(game)],cwd=root,env=env,stdout=out,stderr=subprocess.STDOUT)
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
        if os.name=="nt":start_windows_input(p)
        else:start_linux_input(p)
        wait("SHULKER_GEODO_MAIN_PROFILE_LIVE_BODY_OK",120)
        wait("SHULKER_GEODO_MAIN_PROFILE_DRAW_PRESENT_OK",120)
        # After real world surface, wait for the genuine pause surface before touching its controls.
        time.sleep(2)
        if os.name=="nt":
            import ctypes
            from ctypes import wintypes
            u=ctypes.windll.user32
            u.GetForegroundWindow.restype=wintypes.HWND
            u.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
            active=u.GetForegroundWindow();pid=wintypes.DWORD();u.GetWindowThreadProcessId(active,ctypes.byref(pid))
            assert pid.value==p.pid,"game focus lost"
            scan=u.MapVirtualKeyW(27,0);assert scan
            u.keybd_event(27,scan,0,0);time.sleep(.35);u.keybd_event(27,scan,2,0)
        else:
            windows=subprocess.check_output(["xdotool","search","--onlyvisible","--pid",str(p.pid)],encoding="utf-8").split()
            assert windows
            subprocess.check_call(["xdotool","windowfocus","--sync",windows[-1]])
            subprocess.check_call(["xdotool","key","Escape"])
        wait("G82_GEODO_PAUSE_PRESENT_OK",120)
        # Exact legacy pause-button coordinates: top=.10, third center=-.245 NDC, y=.6225.
        if os.name=="nt":
            assert u.GetForegroundWindow()==active
            u.GetClientRect.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.RECT)]
            u.ClientToScreen.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.POINT)]
            r=wintypes.RECT();origin=wintypes.POINT()
            assert u.GetClientRect(active,ctypes.byref(r)) and u.ClientToScreen(active,ctypes.byref(origin))
            x=origin.x+(r.right-r.left)//2;y=origin.y+int((r.bottom-r.top)*.6225)
            assert 0<=x<u.GetSystemMetrics(0) and 0<=y<u.GetSystemMetrics(1)
            assert u.SetCursorPos(x,y)
        else:
            rect=dict(v.split("=",1) for v in subprocess.check_output(["xdotool","getwindowgeometry","--shell",windows[-1]],encoding="utf-8").splitlines() if "=" in v)
            subprocess.check_call(["xdotool","mousemove","--window",windows[-1],str(int(rect["WIDTH"])//2),str(int(int(rect["HEIGHT"])*.6225))])
        wait("G82_GEODO_SAVE_TITLE_HOVER_PRESENT_OK",120)
        save=list((root/"mundos").glob("*/mundo.dvxl"))[0]
        before=save.stat().st_mtime_ns
        if os.name=="nt":
            assert u.GetForegroundWindow()==active
            u.mouse_event(2,0,0,0,0);time.sleep(.35);u.mouse_event(4,0,0,0,0)
        else:subprocess.check_call(["xdotool","click", "1"])
        wait("G82_GEODO_SAVE_TITLE_WRITE_OK",120)
        assert save.is_file() and save.stat().st_mtime_ns>before
        wait("G82_GEODO_TITLE_ZERO_PRESENT_OK",120)
        s=contents();print(s)
        assert "gpu: erro nao capturado" not in s and "gpu: device perdido" not in s
        print("G82_GEODO_REAL_NORMAL_TITLE_TRANSITION_OK actual_visible_row=1 live_upload_draw=1 title_all_zero=1 no_device_error=1")
    finally:
        if p.poll() is None:
            p.terminate()
            try:p.wait(timeout=15)
            except subprocess.TimeoutExpired:p.kill();p.wait()
