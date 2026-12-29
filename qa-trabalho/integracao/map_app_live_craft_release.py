#!/usr/bin/env python3
"""Release-only Windows disposable package and foreground-screen validation for MLC."""
import ctypes as C
from ctypes import wintypes as W
import hashlib, os, pathlib, subprocess, sys, zipfile

SOURCE="e2022ffca274b524b06b966d45488147a28e7c06"
INITIAL_SHA="8e3a1b1d94451957b7cf65c59684bf5b595edbaf54b862f98105c4ce78ac6d4f"
LEAF="qa-map-app-live-craft"
PACKAGE="Mapa-MLC"
LAUNCHER="Jogar-Mapa.cmd"
sha=lambda b:hashlib.sha256(b).hexdigest()

def package_bytes(exe,initial):
    assert sha(initial)==INITIAL_SHA and initial[:4]==b"MCQ2"
    binary=exe.read_bytes();assert binary[:2]==b"MZ"
    digest=sha(binary)
    manifest=f"TECHCRAFT MAP APP LIVE CRAFT MANIFEST 1\nsource={SOURCE}\nexe_sha256={digest}\ninitial_sha256={INITIAL_SHA}\nseed=815431\nupdater=off\n".encode()
    root=f"TECHCRAFT MAP APP LIVE CRAFT ROOT 1\nmode=MLC\nsource={SOURCE}\nexe_sha256={digest}\ninitial_sha256={INITIAL_SHA}\nseed=815431\nrelative={LEAF}\n".encode()
    room=b"TECHCRAFT MAP APP LIVE CRAFT ROOM 1\nseed=815431\nscoped native live craft corridor\n"
    launcher=pathlib.Path(__file__).with_name("mlc-launcher.cmd").read_bytes().replace(b"\r\n",b"\n").replace(b"\n",b"\r\n")
    return {"TechCraft.exe":binary,"atualizador.txt":b"off\n","map-app-live-craft-manifest.txt":manifest,LAUNCHER:launcher,
            f"{LEAF}/{LEAF}-root.txt":root,f"{LEAF}/mundos/{LEAF}/mundo.dvxl":initial,f"{LEAF}/mundos/{LEAF}/{LEAF}-room.txt":room}

def expected_tree(exe,initial):
    return {str(pathlib.Path(k)):sha(v) for k,v in package_bytes(exe,initial).items()}

def make_archive(dest,exe,initial):
    expected=package_bytes(exe,initial)
    with zipfile.ZipFile(dest,"x",compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
        for name,b in sorted(expected.items()):
            info=zipfile.ZipInfo(PACKAGE+"/"+name,date_time=(2026,12,29,0,0,0))
            info.compress_type=zipfile.ZIP_DEFLATED
            info.external_attr=0o100644<<16
            z.writestr(info,b)
    print(f"MLC_RELEASE_ARCHIVE_OK files={len(expected)} pristine={INITIAL_SHA} exe_sha={sha(expected['TechCraft.exe'])} source={SOURCE} no_assets=1 updater_off=1",flush=True)

def extract_exact(archive,dest,exe,initial):
    expected=package_bytes(exe,initial);dest.mkdir()
    with zipfile.ZipFile(archive,"r") as z:
        infos=z.infolist()
        assert len(infos)==len(expected)
        assert set(i.filename for i in infos)=={PACKAGE+"/"+n for n in expected}
        assert z.testzip() is None
        for info in infos:
            assert not info.is_dir() and not info.flag_bits&1 and info.external_attr>>16==0o100644
            name=info.filename.removeprefix(PACKAGE+"/")
            data=z.read(info)
            assert data==expected[name] and info.file_size==len(expected[name])
            p=dest/PACKAGE/pathlib.Path(name);p.parent.mkdir(parents=True,exist_ok=True)
            with p.open("xb") as stream:stream.write(data)
    root=dest/PACKAGE
    assert {str(p.relative_to(root)):sha(p.read_bytes()) for p in root.rglob("*") if p.is_file()}==expected_tree(exe,initial)
    print("MLC_RELEASE_EXTRACT_OK fresh_spaced_path=1 exact_archive=1 pristine_root=1",flush=True)
    return root

class LauncherProcess:
    """Only the exact disposable child produced by this launcher is ever bound."""
    def __init__(self,package,base,log):
        assert os.name=="nt" and package.is_dir()
        launcher=package/LAUNCHER;assert launcher.is_file()
        command=os.environ["COMSPEC"]
        env=dict(base,TECHCRAFT_QA_MAP_APP_LIVE="1",TECHCRAFT_ECOSSISTEMA="1",TEXTURAS_MINECRAFT="on",
                 DADOS_MINECRAFT="on",SONS_MINECRAFT="on",MINECRAFT_HOME=str(package/"missing-java"),
                 TECHCRAFT_UPDATE_URL="unexpected",TECHCRAFT_MAP_LIVE_CRAFT_CAPTURE="1",ERRORLEVEL="0")
        self.parent=subprocess.Popen(f'"{command}" /d /s /c ""{launcher}""',executable=command,cwd=package,env=env,stdout=log,stderr=subprocess.STDOUT)
        self.handle=None;self.log_path=pathlib.Path(log.name)
    def child_pid(self,rows):
        found=[line.split("=",1)[1] for line in rows if line.startswith("MLC_LAUNCHER_CHILD_PID=")]
        if not found:return None
        assert len(found)==1 and found[0].isdigit() and int(found[0])>0
        return int(found[0])
    def bind_verified_window(self,ui,pid):
        owner=W.DWORD()
        assert ui.u.GetWindowThreadProcessId(ui.h,C.byref(owner)) and owner.value==pid
        self.k=C.windll.kernel32
        k=self.k
        k.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD];k.OpenProcess.restype=W.HANDLE
        k.TerminateProcess.argtypes=[W.HANDLE,W.UINT];k.TerminateProcess.restype=W.BOOL
        k.WaitForSingleObject.argtypes=[W.HANDLE,W.DWORD];k.WaitForSingleObject.restype=W.DWORD
        k.CloseHandle.argtypes=[W.HANDLE];k.CloseHandle.restype=W.BOOL
        # Only terminate/synchronize permissions on the child we just authored
        # and owned; no process inspection or unrelated PID operations.
        self.handle=k.OpenProcess(0x0001|0x00100000,False,pid)
        assert self.handle and k.WaitForSingleObject(self.handle,0)==258
        print("MLC_RELEASE_LAUNCHER_OK exact_child_window_owner=1 polluted_env_clean=1 external_cmd=1",flush=True)
    def poll(self):return self.parent.poll()
    def wait(self,timeout=None):
        rc=self.parent.wait(timeout=timeout)
        rows=self.log_path.read_text(errors="replace").splitlines()
        codes=[x.split("=",1)[1] for x in rows if x.startswith("MLC_LAUNCHER_CHILD_EXIT_CODE=")]
        assert len(codes)==1 and codes[0].lstrip("-").isdigit(),("missing actual launcher child exit code",rc,codes)
        own=int(codes[0])
        assert own==rc,("actual child exit code differs from launcher",own,rc)
        print(f"MLC_RELEASE_CHILD_EXIT_OK child={own} parent={rc} exact=1",flush=True)
        return rc
    def terminate(self):
        if self.handle:
            rc=self.k.WaitForSingleObject(self.handle,0)
            if rc==258:assert self.k.TerminateProcess(self.handle,1)
            assert self.k.WaitForSingleObject(self.handle,10000)==0
        elif self.parent.poll() is None:self.parent.terminate()
    def kill(self):
        self.terminate()
        if self.parent.poll() is None:self.parent.kill()
    def close(self):
        if self.handle:
            assert self.k.CloseHandle(self.handle);self.handle=None

class BITMAPINFOHEADER(C.Structure):
    _fields_=[("biSize",W.DWORD),("biWidth",W.LONG),("biHeight",W.LONG),("biPlanes",W.WORD),("biBitCount",W.WORD),
              ("biCompression",W.DWORD),("biSizeImage",W.DWORD),("biXPelsPerMeter",W.LONG),("biYPelsPerMeter",W.LONG),
              ("biClrUsed",W.DWORD),("biClrImportant",W.DWORD)]
class BITMAPINFO(C.Structure):
    _fields_=[("header",BITMAPINFOHEADER),("rgb",W.DWORD)]

def screen_map_roi(ui,expected_gfx,label):
    """Independent OS display pixels, only inside foreground client map ROI."""
    ui.focus()
    w=W.RECT();origin=W.POINT(0,0)
    assert ui.u.GetClientRect(ui.h,C.byref(w)) and ui.u.ClientToScreen(ui.h,C.byref(origin))
    width=w.right-w.left;height=w.bottom-w.top
    assert width>=640 and height>=480 and (width,height)==expected_gfx,('physical client/Gfx mismatch',(width,height),expected_gfx)
    # Gfx size came from actual B UI surface logs on this same launcher
    # mode; confirm native client endpoints in physical screen pixels.
    end=W.POINT(width,height)
    assert ui.u.ClientToScreen(ui.h,C.byref(end))
    assert (end.x-origin.x,end.y-origin.y)==(width,height),('client endpoint mismatch',(end.x-origin.x,end.y-origin.y),(width,height))
    u=ui.u
    u.GetDpiForWindow.argtypes=[W.HWND];u.GetDpiForWindow.restype=W.UINT
    u.GetThreadDpiAwarenessContext.restype=W.HANDLE
    u.GetAwarenessFromDpiAwarenessContext.argtypes=[W.HANDLE];u.GetAwarenessFromDpiAwarenessContext.restype=C.c_int
    dpi=u.GetDpiForWindow(ui.h);awareness=u.GetAwarenessFromDpiAwarenessContext(u.GetThreadDpiAwarenessContext())
    assert dpi>0 and awareness in (1,2),('DPI awareness unavailable',dpi,awareness)
    x=origin.x+width-284;y=origin.y+height-334;n=256
    assert ui.bounds[0]<=x and ui.bounds[1]<=y and x+n<=ui.bounds[2] and y+n<=ui.bounds[3]
    assert ui.u.GetForegroundWindow()==ui.h
    for px,py in [(x,y),(x+n-1,y),(x,y+n-1),(x+n-1,y+n-1)]:
        target=ui.u.WindowFromPoint(W.POINT(px,py))
        assert target and ui.u.GetAncestor(target,2)==ui.h
    # Synchronize current DWM composition once, not retry/poll until
    # pixels happen to pass. Still read exactly the owned foreground ROI.
    dwm=C.windll.dwmapi
    dwm.DwmIsCompositionEnabled.argtypes=[C.POINTER(W.BOOL)];dwm.DwmIsCompositionEnabled.restype=C.c_long
    dwm.DwmFlush.argtypes=[];dwm.DwmFlush.restype=C.c_long
    composed=W.BOOL();status=dwm.DwmIsCompositionEnabled(C.byref(composed))
    assert status==0 and composed.value,"actual DWM composition unavailable"
    assert dwm.DwmFlush()==0,"DwmFlush failed"
    assert u.GetForegroundWindow()==ui.h
    print(f"MLC_RELEASE_OS_GEOMETRY label={label} gfx={expected_gfx[0]}x{expected_gfx[1]} client={width}x{height} origin={origin.x},{origin.y} end={end.x},{end.y} roi={x},{y},{n},{n} dpi={dpi} awareness={awareness} physical=1 dwm_flush=1",flush=True)
    g=C.windll.gdi32
    H=W.HANDLE
    u.GetDC.argtypes=[W.HWND];u.GetDC.restype=H
    u.ReleaseDC.argtypes=[W.HWND,H];u.ReleaseDC.restype=C.c_int
    g.CreateCompatibleDC.argtypes=[H];g.CreateCompatibleDC.restype=H
    g.CreateCompatibleBitmap.argtypes=[H,C.c_int,C.c_int];g.CreateCompatibleBitmap.restype=H
    g.SelectObject.argtypes=[H,H];g.SelectObject.restype=H
    g.BitBlt.argtypes=[H,C.c_int,C.c_int,C.c_int,C.c_int,H,C.c_int,C.c_int,W.DWORD];g.BitBlt.restype=W.BOOL
    g.GetDIBits.argtypes=[H,H,W.UINT,W.UINT,C.c_void_p,C.POINTER(BITMAPINFO),W.UINT];g.GetDIBits.restype=C.c_int
    g.DeleteObject.argtypes=[H];g.DeleteObject.restype=W.BOOL
    g.DeleteDC.argtypes=[H];g.DeleteDC.restype=W.BOOL
    screen=u.GetDC(None);assert screen
    mem=None;bmp=None;previous=None
    try:
        mem=g.CreateCompatibleDC(screen);assert mem
        bmp=g.CreateCompatibleBitmap(screen,n,n);assert bmp
        previous=g.SelectObject(mem,bmp);assert previous
        assert g.BitBlt(mem,0,0,n,n,screen,x,y,0x00CC0020|0x40000000)
        assert g.SelectObject(mem,previous)==bmp;previous=None
        info=BITMAPINFO(BITMAPINFOHEADER(C.sizeof(BITMAPINFOHEADER),n,-n,1,32,0,n*n*4,0,0,0,0),0)
        buf=(C.c_ubyte*(n*n*4))()
        assert g.GetDIBits(mem,bmp,0,n,C.cast(buf,C.c_void_p),C.byref(info),0)==n
        raw=bytes(buf)
        rgb=bytearray(n*n*3);rgb[::3]=raw[2::4];rgb[1::3]=raw[1::4];rgb[2::3]=raw[0::4]
        assert ui.u.GetForegroundWindow()==ui.h
        result=bytes(rgb)
        unique=len(set(zip(result[0::3],result[1::3],result[2::3])))
        sample=",".join(result[(sy*n+sx)*3:(sy*n+sx)*3+3].hex() for sx,sy in [(0,0),(n-1,0),(0,n-1),(n-1,n-1),(n//2,n//2)])
        print(f"MLC_RELEASE_OS_ROI label={label} bytes={len(result)} sha256={sha(result)} unique={unique} corner_center_rgb={sample} foreground=1",flush=True)
        return result
    finally:
        if previous:g.SelectObject(mem,previous)
        if bmp:assert g.DeleteObject(bmp)
        if mem:assert g.DeleteDC(mem)
        assert u.ReleaseDC(None,screen)==1

if __name__=="__main__":
    assert len(sys.argv)==4
    make_archive(pathlib.Path(sys.argv[1]),pathlib.Path(sys.argv[2]),pathlib.Path(sys.argv[3]).read_bytes())
