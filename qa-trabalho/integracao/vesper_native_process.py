"""Disposable proof for the existing signed native BTQ1 room; no player saves."""
import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import zipfile
import zlib

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def png(w,h):
    # Authored synthetic opaque sheet, only for existing admission/atlas
    # checks. It is NOT Minecraft artwork and is not shipped.
    def chunk(k,b):
        return struct.pack(">I",len(b))+k+b+struct.pack(">I",zlib.crc32(k+b)&0xffffffff)
    rows=b"".join(b"\0"+bytes((61,96,114,255))*w for _ in range(h))
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",w,h,8,6,0,0,0))+chunk(b"IDAT",zlib.compress(rows))+chunk(b"IEND",b"")

def write(p,s):
    p.write_bytes(s.encode("utf-8"))

def output(cmd,**kw):
    r=subprocess.run([str(x) for x in cmd],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding="utf-8",errors="replace",**kw)
    print(r.stdout,flush=True)
    if r.returncode:
        raise RuntimeError(f"{cmd[0]} failed with {r.returncode}")
    return r.stdout

def log_text(root):
    p=root/"jogo.log"
    return p.read_text(encoding="utf-8",errors="replace") if p.exists() else ""

def poll(proc,root,marker,seconds):
    for _ in range(seconds*2):
        if marker in log_text(root):
            return
        if proc.poll() is not None:
            raise RuntimeError(f"GUI exited ({proc.returncode}): {log_text(root)[-5000:]}")
        time.sleep(.5)
    raise RuntimeError(f"Timeout {marker}: {log_text(root)[-7000:]}")

def start_windows_input(proc):
    from ctypes import wintypes
    u=ctypes.windll.user32
    u.SetProcessDPIAware()
    u.GetForegroundWindow.restype=wintypes.HWND
    u.GetClientRect.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.RECT)]
    u.ClientToScreen.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.POINT)]
    u.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
    u.SetForegroundWindow.argtypes=[wintypes.HWND]
    u.ShowWindowAsync.argtypes=[wintypes.HWND,ctypes.c_int]
    u.IsWindowVisible.argtypes=[wintypes.HWND]
    u.SetWindowPos.argtypes=[wintypes.HWND,wintypes.HWND,ctypes.c_int,ctypes.c_int,ctypes.c_int,ctypes.c_int,wintypes.UINT]
    cbtype=ctypes.WINFUNCTYPE(wintypes.BOOL,wintypes.HWND,wintypes.LPARAM)
    hwnd=[]
    @cbtype
    def collect(h,l):
        pid=wintypes.DWORD()
        u.GetWindowThreadProcessId(h,ctypes.byref(pid))
        if pid.value==proc.pid and u.IsWindowVisible(h):
            hwnd.append(h)
            return False
        return True
    for _ in range(120):
        hwnd.clear()
        u.EnumWindows(collect,0)
        if hwnd: break
        time.sleep(.5)
    if not hwnd: raise RuntimeError("No actual Windows HWND")
    h=hwnd[0]
    u.ShowWindowAsync(h,9)
    u.SetForegroundWindow(h)
    time.sleep(.4)
    if u.GetForegroundWindow()!=h:
        u.keybd_event(18,0,0,0);u.keybd_event(18,0,2,0)
        u.SetForegroundWindow(h);time.sleep(.4)
    if u.GetForegroundWindow()!=h: raise RuntimeError("Cannot focus real game")
    # Ensure client fits standard runner monitor; never click arbitrary outside the game.
    sw,sh=u.GetSystemMetrics(0),u.GetSystemMetrics(1)
    u.SetWindowPos(h,None,4,4,min(1040,sw-8),min(750,sh-8),0x44)
    time.sleep(1)
    u.keybd_event(13,0,0,0);time.sleep(.08);u.keybd_event(13,0,2,0)
    time.sleep(7)
    r=wintypes.RECT();p=wintypes.POINT()
    if not u.GetClientRect(h,ctypes.byref(r)) or not u.ClientToScreen(h,ctypes.byref(p)):
        raise RuntimeError("No game client geometry")
    x=p.x+(r.right-r.left)//2
    y=p.y+int((r.bottom-r.top)*.25375)
    if not (0<=x<sw and 0<=y<sh):raise RuntimeError("Menu click outside monitor")
    u.SetCursorPos(x,y);time.sleep(.3);u.mouse_event(2,0,0,0,0);time.sleep(.1);u.mouse_event(4,0,0,0,0)

def start_linux_input(proc):
    hwnd=None
    for _ in range(120):
        r=subprocess.run(["xdotool","search","--onlyvisible","--pid",str(proc.pid)],capture_output=True,text=True)
        if r.returncode==0 and r.stdout.strip():
            hwnd=r.stdout.splitlines()[0].strip();break
        time.sleep(.5)
    if hwnd is None: raise RuntimeError("No actual X11 window")
    def x(*a):
        return subprocess.check_output(["xdotool",*map(str,a)],text=True)
    x("windowfocus",hwnd);x("windowsize",hwnd,1024,720);time.sleep(1)
    x("key","--window",hwnd,"Return");time.sleep(7)
    rect=dict(q.split("=",1) for q in x("getwindowgeometry","--shell",hwnd).splitlines() if "=" in q)
    x("mousemove","--window",hwnd,int(rect["WIDTH"])//2,int(int(rect["HEIGHT"])*.25375));time.sleep(.3);x("click",1)

def main():
    binary,bat_stage,mite_stage,recovery=map(lambda x:Path(x).resolve(),sys.argv[1:5])
    source=os.environ["GITHUB_SHA"]
    assert len(source)==40 and sha(binary)!=sha(recovery)
    package=Path(tempfile.mkdtemp(prefix="vesper-native-",dir=os.environ.get("RUNNER_TEMP"))).resolve()
    exe=package/binary.name
    shutil.copy2(binary,exe)
    shutil.copy2(recovery,package/("recovery-"+recovery.name))
    jar=package/"authored-qa.jar"
    with zipfile.ZipFile(jar,"w") as z:
        z.writestr("assets/minecraft/textures/entity/bat.png",png(64,64))
        z.writestr("assets/minecraft/textures/entity/endermite.png",png(64,32))
    root=package/"qa-end-nativo"
    mite=package/"mite-stage"
    output([bat_stage,root])
    output([mite_stage,mite])
    shutil.copytree(mite/"mundos"/"qa-endermite-nativo",root/"mundos"/"qa-endermite-nativo")
    shutil.copy2(mite/"qa-endermite-root.txt",root/"qa-endermite-root.txt")
    write(root/"qa-bat-process-copy.txt","TECHCRAFT BAT QA PROCESS COPY 1\n")
    write(root/"atualizador.txt","off")
    # Current real binaries, distinct identities; T cannot open recovery.
    manifest={"tipo":"previa-geral-46","fonte":source,"sha256":sha(exe),"sha256_recovery":sha(recovery),"qa_focus_only":True,"qa_bat_native":True,"qa_endermite_native":True,"qa_focus_llama":False,"atualizador":"off","mundos":3}
    write(package/"previa-manifesto.json",json.dumps(manifest))
    write(root/"techcraft-geral-root.txt",f"TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-46\nsource={source}\nexe_sha256={sha(exe)}\nrelative=qa-end-nativo")
    # The existing menu lists by actual save modification time. In this
    # disposable fixture ensure the actual bat room is the first visible row.
    b=root/"mundos"/"qa-morcego-nativo"/"mundo.dvxl"
    e=root/"mundos"/"qa-endermite-nativo"/"mundo.dvxl"
    now=int(time.time());os.utime(e,(now-20,now-20));os.utime(b,(now,now))
    before={b:sha(b),e:sha(e)}
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_")}
    env.update(TECHCRAFT_UPDATE_URL="off",TECHCRAFT_GERAL_LAUNCH_MODE="T",TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
               TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),TECHCRAFT_QA_PHANTOM_TIMING="1",
               TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1",TECHCRAFT_JAVA_REF=str(jar),
               TEXTURAS_MINECRAFT="off",DADOS_MINECRAFT="off",SONS_MINECRAFT="off",
               JOGO_SEM_PAUSA="1",MINECRAFT_HOME=str(package/"empty-java"),APPDATA=str(package/"empty-appdata"))
    (package/"empty-java").mkdir();(package/"empty-appdata").mkdir()
    output([exe,"--techcraft-launch-root-check"],cwd=root,env=env,timeout=90)
    # No CLI proof flag on this actual interactive launch.
    proc=subprocess.Popen([str(exe)],cwd=root,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        poll(proc,root,"primeiro frame apresentado",180)
        if os.name=="nt":start_windows_input(proc)
        else:start_linux_input(proc)
        poll(proc,root,"VESPER_SIGNED_PRESENT_OK",120)
        print(log_text(root)[-8000:],flush=True)
        print("VESPER_REAL_SIGNED_MENU_GPU_OK noargs=1 actual_visible_first_row=1 present=1 atlas_admission=1 synthetic_local_only=1",flush=True)
    finally:
        proc.kill();proc.wait(timeout=15)
    assert all(sha(k)==v for k,v in before.items()),"Actual graphical test wrote disposable save"
    old=log_text(root)
    # Existing real menu/lifecycle probe, untouched, validates native movement,
    # cold same identity, death/no loot and old generic-reader refusal.
    result=output([exe,"--techcraft-qa-bat-native-probe"],cwd=root,env=env,timeout=240)
    assert "BAT_NATIVE_ACTUAL_PROCESS_OK" in result
    assert sha(e)==before[e],"Unrelated native room was modified"
    print("VESPER_SIGNED_NATIVE_PROCESS_OK graphical_save_bytes_unchanged=2 unrelated_cold_unchanged=1 actual_lifecycle=1",flush=True)
    shutil.rmtree(package)
if __name__=="__main__":
    main()
