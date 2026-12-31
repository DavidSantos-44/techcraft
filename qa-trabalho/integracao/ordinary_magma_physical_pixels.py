"""Read-only physical Magma position/normal-heart pixel observer (QA only).

No input, game state mutation, screenshots sent, or proof of live gameplay.
The exact old geometry payload is a native renderer witness, not a picture.
All successful decodes are conditional on the caller's verified normal
Survival HUD/scene and on foreground ownership. Creative is not detectable
from absence of status pixels, fractional/exotic hearts are out of scope.
"""
from __future__ import annotations

import ctypes
import hashlib
import math
import re
import struct
import sys
from dataclasses import dataclass
from functools import lru_cache
from typing import Callable

# R3 and the independently dual-validated 1000x711 continuation emitted
# these exact current/c1 payload bytes on Windows and Linux.
PIN = {
    (800, 600): ("d48f339d21436f28136c37407eacfe35cd8d9b7857608da2200f6f3c237787e4", 2090, 835),
    (1000, 700): ("cb38fce82851c599d26422dccacbfd4a8bae9d4fa28c83c57f213a949440ee09", 2953,1185),
    (1000, 711): ("2e525e91ab5928d951b6018e675a79f39206ce7d3d597b1a961ec742fa2cb846",3100,1261),
    (1016, 731): ("52ce8ec581c8606dd69a73e9f3f1062eaebd7764a5bf2267d800682b704d8032",3433,1333),
    (1024, 768): ("01ee928c9d0acfb7e650172fad30d9d9a67f09e636c08dba4283785e6a9f857a",4755,1892),
    (1920,1080): ("c498cf62027071ab0d538284f88ef7d10bb7f15ebeae952a3ef6bd4dc145a59e",8749,3777),
}
TRANSFERS = ("linear", "srgb")
RGB = tuple[int, int, int]
RGBA = tuple[float, float, float, float]
Sample = Callable[[int, int], RGB]
ALL_F3 = (1 << 109) - 1
ALL_HP = (1 << 21) - 1
VALID_F3 = (1 << 100) - 1
MARGIN = .32
F3_PANEL = (.02,.02,.04,.72) # hud.rs push_debug_background
F3_TEXT = (.92,.96,1.,.95)  # hud.rs push_debug_line_cached


class Refusal(ValueError):
    """No trustworthy exact physical observation."""


def require(ok, reason):
    if not ok:
        raise Refusal(reason)


def f32(x):
    return struct.unpack(">f",struct.pack(">f",x))[0]


def rgba(text: str) -> RGBA:
    require(bool(re.fullmatch(r"[0-9a-f]{8}(,[0-9a-f]{8}){3}",text)), "invalid RGBA bits")
    c = tuple(struct.unpack(">f",bytes.fromhex(v))[0] for v in text.split(","))
    require(all(math.isfinite(v) and 0 <= v <= 1 for v in c) and c[3] > 0, "invalid RGBA values")
    return c


def encode(v, transfer):
    require(transfer in TRANSFERS and -1e-12 <= v <= 1+1e-12, "invalid transfer or channel")
    v=max(0.,min(1.,v))
    if transfer == "srgb":
        v = 12.92*v if v <= .0031308 else 1.055*v**(1/2.4)-.055
    return max(0.,min(255.,v*255))


def bounds_of(linear, transfer):
    # Outward integer enclosure: no learned tolerance, never nearest
    # guessed RGB. Include both floor/ceil endpoints of 8-bit quantization.
    return tuple((math.floor(encode(lo,transfer)),math.ceil(encode(hi,transfer))) for lo,hi in linear)


def solid_over_scene(c):
    return tuple((v*c[3],v*c[3]+1-c[3]) for v in c[:3])


PANEL_LINEAR=solid_over_scene(tuple(map(f32,F3_PANEL)))
FG_LINEAR=tuple((f32(v)*f32(F3_TEXT[3])+lo*(1-f32(F3_TEXT[3])),
                 f32(v)*f32(F3_TEXT[3])+hi*(1-f32(F3_TEXT[3])))
                for v,(lo,hi) in zip(F3_TEXT[:3],PANEL_LINEAR))


def inverse_byte(v,transfer):
    q=v/255
    return q if transfer=="linear" else q/12.92 if q<=.04045 else ((q+.055)/1.055)**2.4


def f3_foreground_bounds(transfer):
    # Panel and glyph can be rasterized into an 8-bit target in sequence.
    # Enclose the decoded outward-quantized panel endpoints before the
    # glyph, rather than assume the intermediate blend is unquantized.
    panel=bounds_of(PANEL_LINEAR,transfer)
    a=f32(F3_TEXT[3])
    channels=tuple((f32(v)*a+inverse_byte(lo,transfer)*(1-a),
                    f32(v)*a+inverse_byte(hi,transfer)*(1-a))
                   for v,(lo,hi) in zip(F3_TEXT[:3],panel))
    return bounds_of(channels,transfer)


def fit(px, box):
    require(isinstance(px,tuple) and len(px)==3 and all(type(v) is int and 0<=v<=255 for v in px), "invalid/missing sample")
    return all(lo<=v<=hi for v,(lo,hi) in zip(px,box))


@dataclass(frozen=True)
class Geometry:
    size: tuple[int,int]
    f3: tuple
    heart: tuple
    cross: tuple
    panel: tuple


def parse_geometry(payload: bytes, size: tuple[int,int]) -> Geometry:
    require(size in PIN,"unsupported native geometry size")
    digest,nf,nh=PIN[size]
    require(hashlib.sha256(payload).hexdigest()==digest,"unrecognized native geometry bytes")
    w,h=size
    f3=[];hp=[];cross=[];valid={};neg={}
    seen=set()
    for line in payload.decode("ascii").splitlines():
        p=line.split()
        if line.startswith("TEMPLATE F3 "):
            i=int(p[2])
            require(i not in valid and 0<=i<100 and line==f"TEMPLATE F3 {i} POS X {i/10:.1f} Y 177.0 Z 8.5  CHUNK 0 0","invalid F3 template")
            valid[i]=line
        elif line.startswith("NEGATIVE F3 "):
            i=int(p[2])
            require(i not in neg and 100<=i<109,"invalid F3 negative")
            neg[i]=line
        elif line.startswith("MASK F3 "):
            require(len(p)==5 and bool(re.fullmatch(r"[0-9a-f]{32}",p[4])),"invalid F3 mask")
            x,y,m=int(p[2]),int(p[3]),int(p[4],16)
            require((x,y) not in seen and 0<=x<w and 0<=y<h and 0<m<=ALL_F3,"invalid/duplicate F3 sample")
            seen.add((x,y));f3.append((x,y,m))
        elif line.startswith("HEART "):
            require(len(p)==5 and p[4]=="creative=scene_unknown","invalid heart sample")
            x,y=int(p[1]),int(p[2])
            require((x,y) not in seen and 0<=x<w and 0<=y<h,"invalid/duplicate heart coordinate")
            seen.add((x,y))
            cs=tuple(rgba(c) for c in p[3].split(";"))
            require(len(cs)==21,"invalid heart state count")
            groups={}
            for i,c in enumerate(cs):
                groups[c]=groups.get(c,0)|(1<<i)
            hp.append((x,y,tuple(groups.items())))
        elif line.startswith("CROSS "):
            require(len(p)==3,"invalid cross coordinate")
            x,y=int(p[1]),int(p[2])
            require((x,y) not in seen and 0<=x<w and 0<=y<h,"invalid/duplicate cross sample")
            seen.add((x,y));cross.append((x,y))
    require(set(valid)==set(range(100)) and set(neg)==set(range(100,109)) and len(f3)==nf and len(hp)==nh and len(cross)>=4,"incomplete native geometry")
    require(sum(m&VALID_F3==VALID_F3 for _,_,m in f3)>=4,"missing F3 common glyphs")
    # Native panel x0=-.99, text x0+ .015/aspect. Both are in
    # NDC. Guaranteed padding is strictly inside panel and before any
    # glyph (cached font never begins left of its text origin).
    panel_left=.005*w
    text_left=panel_left+.015*h/2
    ys=sorted(set(y for _,y,_ in f3))
    xs=[x for x in range(w) if panel_left+MARGIN < x+.5 < text_left-MARGIN]
    panel=tuple((x,ys[(len(ys)-1)*k//4]) for x in xs for k in range(5))
    require(len(panel)>=4 and len(set(panel))==len(panel) and not(set(panel)&seen),"ambiguous panel samples")
    return Geometry(size,tuple(f3),tuple(hp),tuple(cross),panel)


def read_sample(sample, x, y):
    try:
        p=sample(x,y)
    except (KeyError,IndexError) as e:
        raise Refusal("missing required sample") from e
    require(isinstance(p,tuple) and len(p)==3 and all(type(v) is int and 0<=v<=255 for v in p), "invalid sample")
    return p


def one_bit(mask):
    return bool(mask and not mask&(mask-1))


@dataclass(frozen=True)
class Position:
    x_tenths: int
    transfer: str
    samples: int
    # Rendered label only; its rounding cell is not an exact float pose.
    @property
    def label(self):
        return f"POS X {self.x_tenths/10:.1f} Y 177.0 Z 8.5  CHUNK 0 0"


def decode_f3(g: Geometry, sample: Sample) -> Position:
    points=[(m,read_sample(sample,x,y)) for x,y,m in g.f3]
    pads=[read_sample(sample,x,y) for x,y in g.panel]
    candidates=[]
    for t in TRANSFERS:
        bg=bounds_of(PANEL_LINEAR,t);fg=f3_foreground_bounds(t)
        require(any(b[1]<f[0] or f[1]<b[0] for b,f in zip(bg,fg)),"overlapping foreground/background bounds")
        if not all(fit(p,bg) and not fit(p,fg) for p in pads):
            continue
        if not all(fit(p,fg) and not fit(p,bg) for m,p in points if m&VALID_F3==VALID_F3):
            continue
        mask=ALL_F3
        for m,p in points:
            b,f=fit(p,bg),fit(p,fg)
            if b==f:
                mask=0;break
            mask &= m if f else ALL_F3^m
            if not mask:
                break
        # Keep the negative cohort throughout the match. Ambiguous or
        # explicit controls cannot be accepted as a valid position.
        if one_bit(mask) and mask&VALID_F3:
            candidates.append(Position(mask.bit_length()-1,t,len(points)+len(pads)))
    require(len(candidates)==1,"F3 native glyph/panel or transfer ambiguous/refused")
    return candidates[0]


@lru_cache(maxsize=1024)
def color_bounds(c,transfer):
    return bounds_of(solid_over_scene(c),transfer)


def pixel_health_mask(groups, pixel, transfer):
    result=0
    for c,bits in groups:
        if fit(pixel,color_bounds(c,transfer)):
            result|=bits
    return result


@dataclass(frozen=True)
class Health:
    hp: int
    transfer: str
    samples: int
    opaque_common: int


def decode_health(g: Geometry,sample: Sample, *, same_frame_f3: bool=False) -> Health:
    # If F3 is visible, calibrate on its common foreground/panel samples
    # with this same frame. Otherwise positive normal HP calibrates via
    # common opaque heart pixels; zero lacks such a positive witness and
    # is deliberately not inferred with the overlay off.
    calibrated=decode_f3(g,sample).transfer if same_frame_f3 else None
    points=[(groups,read_sample(sample,x,y)) for x,y,groups in g.heart]
    cross=[read_sample(sample,x,y) for x,y in g.cross] if calibrated is None else []
    candidates=[]
    for t in TRANSFERS:
        if calibrated is not None and t!=calibrated:
            continue
        # Overlay-off observation additionally requires all native crosshair
        # samples, whose white .95 alpha may blend over any scene.
        if cross and not all(fit(p,color_bounds((1.,1.,1.,f32(.95)),t)) for p in cross):
            continue
        common=[(c,p) for groups,p in points for c,bits in groups if c[3]==1 and bits&(ALL_HP^1)==ALL_HP^1]
        require(len(common)>=4,"missing common opaque positive heart pixels")
        positive_calibrated=all(fit(p,color_bounds(c,t)) for c,p in common)
        mask=ALL_HP
        # Full source-alpha bound for every native strong point, allowing
        # arbitrary underlying scene RGB. Do not assume stone/sunlight.
        for groups,p in points:
            mask &= pixel_health_mask(groups,p,t)
            if not mask:
                break
        if one_bit(mask):
            state=mask.bit_length()-1
            if (state>0 and positive_calibrated) or (state==0 and calibrated is not None):
                candidates.append(Health(state,t,len(points),len(common) if positive_calibrated else 0))
    require(len(candidates)==1,"normal heart states/transfer ambiguous or refused")
    return candidates[0]


@dataclass(frozen=True)
class CapturedFrame:
    hwnd:int
    pid:int
    rect:tuple[int,int,int,int]
    bgra:bytes
    @property
    def size(self):
        x,y,r,b=self.rect
        return (r-x,b-y)
    @property
    def digest(self):
        return hashlib.sha256(self.bgra).hexdigest()
    def pixel(self,x,y):
        w,h=self.size
        require(0<=x<w and 0<=y<h and len(self.bgra)==w*h*4,"incomplete foreground frame")
        i=(y*w+x)*4
        b,g,r=self.bgra[i:i+3]
        return (r,g,b)


def capture_foreground(hwnd:int,pid:int) -> CapturedFrame:
    """Actual desktop pixels of one verified foreground client, no resize.
    
    GDI BitBlt of the desktop rectangle into a top-down DIBSection
    (equivalent to GetDIBits without a second extraction/copy API).
    Check client, process and z-order before and after. Refuse foreign
    visible top-level overlap rather than use PrintWindow/offscreen data.
    Use only on a dedicated disposable Windows QA session.
    """
    require(sys.platform=="win32","physical GDI capture requires Windows")
    from ctypes import wintypes as wt
    u=ctypes.WinDLL("user32",use_last_error=True)
    g=ctypes.WinDLL("gdi32",use_last_error=True)
    def sig(lib,n,rest,args):
        f=getattr(lib,n);f.restype=rest;f.argtypes=args;return f
    H=wt.HANDLE;B=wt.BOOL;I=ctypes.c_int
    fg=sig(u,"GetForegroundWindow",H,[])
    ancestor=sig(u,"GetAncestor",H,[H,wt.UINT])
    visible=sig(u,"IsWindowVisible",B,[H])
    iconic=sig(u,"IsIconic",B,[H])
    proc=sig(u,"GetWindowThreadProcessId",wt.DWORD,[H,ctypes.POINTER(wt.DWORD)])
    client=sig(u,"GetClientRect",B,[H,ctypes.POINTER(wt.RECT)])
    toscreen=sig(u,"ClientToScreen",B,[H,ctypes.POINTER(wt.POINT)])
    windowrect=sig(u,"GetWindowRect",B,[H,ctypes.POINTER(wt.RECT)])
    getwindow=sig(u,"GetWindow",H,[H,wt.UINT])
    metric=sig(u,"GetSystemMetrics",I,[I])
    dpiwindow=sig(u,"GetDpiForWindow",wt.UINT,[H])
    dpisystem=sig(u,"GetDpiForSystem",wt.UINT,[])
    dpictx=sig(u,"GetThreadDpiAwarenessContext",H,[])
    dpiaware=sig(u,"GetAwarenessFromDpiAwarenessContext",I,[H])
    getdc=sig(u,"GetDC",H,[H]);releasedc=sig(u,"ReleaseDC",I,[H,H])
    memdc=sig(g,"CreateCompatibleDC",H,[H]);deletedc=sig(g,"DeleteDC",B,[H])
    select=sig(g,"SelectObject",H,[H,H]);delete=sig(g,"DeleteObject",B,[H])
    blt=sig(g,"BitBlt",B,[H,I,I,I,I,H,I,I,wt.DWORD])
    class BIH(ctypes.Structure):
        _fields_=[("biSize",wt.DWORD),("biWidth",wt.LONG),("biHeight",wt.LONG),("biPlanes",wt.WORD),("biBitCount",wt.WORD),
                  ("biCompression",wt.DWORD),("biSizeImage",wt.DWORD),("biXPelsPerMeter",wt.LONG),("biYPelsPerMeter",wt.LONG),
                  ("biClrUsed",wt.DWORD),("biClrImportant",wt.DWORD)]
    class BI(ctypes.Structure):
        _fields_=[("header",BIH),("colors",wt.DWORD*1)]
    dib=sig(g,"CreateDIBSection",H,[H,ctypes.POINTER(BI),wt.UINT,ctypes.POINTER(ctypes.c_void_p),H,wt.DWORD])
    flush=sig(g,"GdiFlush",B,[])
    def verified_rect():
        require(dpiaware(dpictx())>=1 and dpisystem()==96 and dpiwindow(hwnd)==96,"unproven physical DPI state")
        require(hwnd and pid and fg()==hwnd and ancestor(hwnd,2)==hwnd and visible(hwnd) and not iconic(hwnd),"unexpected foreground window")
        own=wt.DWORD()
        require(proc(hwnd,ctypes.byref(own)) and own.value==pid,"foreground process changed")
        r=wt.RECT()
        require(client(hwnd,ctypes.byref(r)) and r.left==0 and r.top==0,"invalid client rect")
        w,h=r.right,r.bottom
        require((w,h) in PIN,"unsupported physical client dimensions")
        a=wt.POINT(0,0);b=wt.POINT(w,h)
        require(toscreen(hwnd,ctypes.byref(a)) and toscreen(hwnd,ctypes.byref(b)) and (b.x-a.x,b.y-a.y)==(w,h),"client scaling/geometry changed")
        l,t,r,b=a.x,a.y,b.x,b.y
        vx,vy=metric(76),metric(77)
        require(vx<=l<r<=vx+metric(78) and vy<=t<b<=vy+metric(79),"client clipped by desktop")
        # Top-level visible windows above HWND can occlude even when the
        # game is still foreground (e.g., always-on-top overlays).
        above=getwindow(hwnd,3);seen=set()
        while above:
            require(above not in seen and len(seen)<4096,"invalid z-order")
            seen.add(above)
            if visible(above) and not iconic(above):
                q=wt.RECT()
                require(windowrect(above,ctypes.byref(q)),"unknown overlapping-window rect")
                require(q.right<=l or q.left>=r or q.bottom<=t or q.top>=b,"potential foreground-client occlusion")
            above=getwindow(above,3)
        return (l,t,r,b)
    rect=verified_rect();l,t,r,b=rect;w,h=r-l,b-t
    dc=mem=bitmap=old=None
    try:
        dc=getdc(None);require(dc,"desktop DC unavailable")
        mem=memdc(dc);require(mem,"memory DC unavailable")
        info=BI();info.header=BIH(ctypes.sizeof(BIH),w,-h,1,32,0,w*h*4,0,0,0,0)
        ptr=ctypes.c_void_p()
        bitmap=dib(dc,ctypes.byref(info),0,ctypes.byref(ptr),None,0)
        require(bitmap and ptr.value,"top-down DIB unavailable")
        old=select(mem,bitmap);require(old and old!=ctypes.c_void_p(-1).value,"DIB selection failed")
        require(blt(mem,0,0,w,h,dc,l,t,0x00CC0020|0x40000000) and flush(),"actual desktop BitBlt failed")
        data=ctypes.string_at(ptr.value,w*h*4)
    finally:
        if mem and old and old!=ctypes.c_void_p(-1).value:select(mem,old)
        if bitmap:delete(bitmap)
        if mem:deletedc(mem)
        if dc:releasedc(None,dc)
    require(verified_rect()==rect and len(data)==w*h*4,"foreground changed during capture")
    return CapturedFrame(hwnd,pid,rect,data)


def observe_position(g:Geometry,frame:CapturedFrame)->Position:
    require(frame.size==g.size,"geometry does not match capture")
    return decode_f3(g,frame.pixel)


def observe_normal_health(g:Geometry,frame:CapturedFrame,*,same_frame_f3=False)->Health:
    require(frame.size==g.size,"geometry does not match capture")
    return decode_health(g,frame.pixel,same_frame_f3=same_frame_f3)
