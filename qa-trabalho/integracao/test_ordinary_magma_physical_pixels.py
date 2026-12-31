"""Pure synthetic sample tests using exact previously emitted native geometry ZIP.
Run with one explicit ZIP containing both current and c1 payloads.
Never captures/claims a physical screen and never extracts the archive.
"""
from ordinary_magma_physical_pixels import *
import zipfile,time
assert len(sys.argv)==2, "explicit exact six-size geometry ZIP"
z=zipfile.ZipFile(sys.argv[1])
def refuse(f):
    try:f()
    except Refusal:return
    raise AssertionError("unexpected acceptance")
def pixel_at(bounds,t,f):
    return tuple(round(encode(lo+(hi-lo)*f,t)) for lo,hi in bounds)
def mk_f3(g,index,t,f):
    bg=pixel_at(PANEL_LINEAR,t,f); fg=pixel_at(FG_LINEAR,t,f)
    return {(x,y):fg if m>>index&1 else bg for x,y,m in g.f3}|{p:bg for p in g.panel}
def mk_hp(g,index,t,f):
    return {(x,y):pixel_at(solid_over_scene(next(c for c,bits in groups if bits>>index&1)),t,f) for x,y,groups in g.heart}|{p:pixel_at(solid_over_scene((1.,1.,1.,f32(.95))),t,f) for p in g.cross}
def sampler(d):
    return lambda x,y:d[x,y]
t0=time.monotonic(); counts=[0]*5
for size in PIN:
    w,h=size
    b=z.read(f'current-{w}x{h}.txt'); assert b==z.read(f'c1-{w}x{h}.txt'); g=parse_geometry(b,size)
    refuse(lambda:parse_geometry(b+b'\n',size))
    for t in TRANSFERS:
        for index in range(109):
            d=mk_f3(g,index,t,.5)
            if index<100:
                assert decode_f3(g,sampler(d)).x_tenths==index;counts[0]+=1
                x,y,m=next((x,y,m) for x,y,m in g.f3 if m&VALID_F3!=VALID_F3 and m&VALID_F3)
                d[x,y]=pixel_at(PANEL_LINEAR if m>>index&1 else FG_LINEAR,t,.5)
                refuse(lambda:decode_f3(g,sampler(d)));counts[1]+=1
            else:
                refuse(lambda:decode_f3(g,sampler(d)));counts[2]+=1
        for f in (0.,1.):
            for index in (0,49,83,85,87,99):
                d=mk_f3(g,index,t,f)
                assert decode_f3(g,sampler(d)).x_tenths==index
        for f in (0.,.5,1.):
            for hp in range(21):
                d=mk_hp(g,hp,t,f)
                if hp==0:
                    refuse(lambda:decode_health(g,sampler(d)))
                    d|=mk_f3(g,85,t,f)
                hobs=decode_health(g,sampler(d),same_frame_f3=hp==0)
                assert hobs.hp==hp and hobs.transfer==t,(size,t,f,hp,hobs)
                counts[3]+=1
                # Unknown color out of all source-alpha intervals at a
                # required heart point. Not every 1-bit RGB change is
                # distinguishable, and the proof makes no such claim.
                x,y,groups=g.heart[0];d[x,y]=(0,255,255)
                assert all(pixel_health_mask(groups,d[x,y],tt)==0 for tt in TRANSFERS)
                refuse(lambda:decode_health(g,sampler(d),same_frame_f3=hp==0))
                counts[4]+=1
    d=mk_hp(g,20,"srgb",.5);d[g.cross[0]]=(0,0,0)
    refuse(lambda:decode_health(g,sampler(d)))
    d=mk_f3(g,85,"srgb",.5);del d[g.panel[0]]
    refuse(lambda:decode_f3(g,sampler(d)))
    print('size',size,'PASS',counts,'elapsed',time.monotonic()-t0)
assert counts==[1200,1200,108,756,756]
f=CapturedFrame(7,9,(10,20,12,21),bytes([1,2,3,0,4,5,6,0]))
assert f.pixel(0,0)==(3,2,1) and f.pixel(1,0)==(6,5,4)
refuse(lambda:f.pixel(2,0))
refuse(lambda:CapturedFrame(7,9,f.rect,b'').pixel(0,0))
refuse(lambda:observe_position(g,f))
if sys.platform!="win32":refuse(lambda:capture_foreground(0,0))
print('MAGMA_PIXELS_PURE_OK f3_exact=1200 f3_flips_refused=1200 f3_explicit_negative=108 f3_boundary=144 hp_exact=756 hp_unknown_refused=756 mask_pin=6 missing_panel=6 invalid_cross=6 bgra_layout=1 no_screen_proof=1')
