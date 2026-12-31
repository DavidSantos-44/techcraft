"""Certified top-band seven-world name masks from the existing immutable
native full-mask pins and a second independent current/c1 native witness.

The only excluded coordinates are below a mathematical source bound for
later detail (including accents/shadow). No screen-derived thresholds,
no tolerated unknown samples, no dynamically enrolled live SHA.
"""
from dataclasses import dataclass
from hashlib import sha256
import struct,sys,zipfile
from pathlib import Path
import ordinary_seven_world_menu as old

# Expected digests computed offline from the immutable six original pins
# and the bounded source projection; not new actual native proof claims.
# Live still requires both independent native witnesses byte-for-byte.
EXPECTED_PROJECTION_SHA={
    (800,600):"8bf3ea70992637d6df85a8be750e5cb3d1587e0a70d08d0e040be440b755454a",
    (1024,768):"75ca864d9f1979f68ff3388e6ae58b667eef372e87185fde46aa1baf1d898596",
    (1000,700):"94955c802eef1f918348982f89d12dd018b9afba4fe128579f2df9781b98f5cf",
    (1016,731):"adf7657fa75dd3a3e9a31a73bfdc7227161fb905917424e09e350f8963c01c97",
    (1920,1080):"bf0253025aa37b92772c1661853b409225f1fefa48be11cc3e11fc012ead2dc3",
    (1000,711):"d417bdf7c695da57add67c66112b1524da166730c8f3e1eac540adce33d73b54",
}

def f32(v):
    return struct.unpack("<f",struct.pack("<f",v))[0]
def fbits(v):
    return struct.unpack("<I",struct.pack("<f",v))[0]
def add(a,b):
    return f32(f32(a)+f32(b))
def sub(a,b):
    return f32(f32(a)-f32(b))
def mul(a,b):
    return f32(f32(a)*f32(b))
def div(a,b):
    return f32(f32(a)/f32(b))
def detail_bound(h,row):
    # shell::world_row_rects f32 sequence, shell::build_worlds_screen
    # detail top rect.y0+.050 and max px=.0095, plus conservative two
    # max ULPs for fit_px_h's positive-normal mul/div rounding; HUD
    # font_pixel_h=5*px/7, highest accent/glyph row0, shadow moves down.
    y1=sub(.56,mul(row,add(.135,.020)))
    y0=sub(y1,.135)
    cap=struct.unpack("<f",struct.pack("<I",fbits(.0095)+2))[0]
    ndc=add(add(y0,.050),mul(2,div(mul(5,cap),7)))
    top=div(mul(sub(1,ndc),h),2)
    # Strict pixel center + one full pixel guard before this bound.
    cutoff=max(y for y in range(h) if f32(y+.5+1.)<top)
    old.require(cutoff<h-1 and f32(cutoff+1+.5+1.)>=top,"invalid source band")
    return cutoff,fbits(top)

@dataclass(frozen=True)
class SafeGeometry:
    original: old.Geometry
    bounded: old.Geometry
    proof_digest: str
    @property
    def width(self):return self.original.width
    @property
    def height(self):return self.original.height
    @property
    def digest(self):return self.original.digest
    def row(self,row,active):return self.bounded.row(row,active)

def derive(original):
    old.require(original.digest==old.PINS[(original.width,original.height)],"unreviewed original native geometry")
    w,h=original.width,original.height
    lines=[f"SEVEN_SAFE_NATIVE_START width={w} height={h}"]
    masks=[]
    for row in range(6):
        cutoff,bits=detail_bound(h,row)
        lines.append(f"SAFE_ROW row={row} cutoff={cutoff} detail_top_bits={bits:08x}")
        for active in (False,True):
            tag=f"ROW{row}-A{int(active)}"
            for i,name in enumerate(old.NAMES):
                lines.append(f"SAFE_TEMPLATE {tag} {i} name={name}")
            lines.append(f"SAFE_NEGATIVE {tag} 7 absent-label")
            mask=original.row(row,active)
            points=tuple((x,y,b) for x,y,b in mask.points if y<=cutoff)
            old.require(points and len(points)<len(mask.points),"source band must be a strict native mask subset")
            common=tuple((x,y) for x,y,b in points if b==old.ALL)
            minpair=min(sum(((b>>i)^(b>>j))&1 for _,_,b in points) for i in range(7) for j in range(i+1,8))
            old.require(len(common)>=4 and minpair>=2 and all(sum((b>>i)&1 for _,_,b in points)>=4 for i in range(7)),
                        "safe native name pair or calibration ambiguity")
            masks.append(old.Mask(points,common))
            lines.extend(f"SAFE_MASK {tag} {x} {y} {b:032x}" for x,y,b in points)
            lines.append(f"SAFE_GLYPH tag={tag} valid=7 negatives=1 points={len(points)} masks={len({b for _,_,b in points})} common={len(common)} min_pair={minpair}")
    lines.append(f"SEVEN_SAFE_NATIVE_OK width={w} height={h} rows=6 active_states=2 names=7 detail_variants=4 hover_variants=3 later_vertices_clear=1 source_top_bound=1 guard_px=1 no_screen=1")
    payload=("\n".join(lines)+"\n").encode("ascii")
    return old.Geometry(w,h,original.digest,tuple(masks)),payload

def parse_safe(original_current,original_prior,safe_current,safe_prior,w,h):
    # Old full-mask pin is static/reviewed. The new proof cannot dynamically
    # enroll arbitrary coordinates: it must byte-equal our deterministic
    # strict subset of that old pin and its source-bound cutoff metadata.
    full=old.parse_geometry(original_current,original_prior,w,h)
    bounded,expected=derive(full)
    old.require(type(safe_current) is bytes and type(safe_prior) is bytes and safe_current==safe_prior==expected,
                "independent native safe witness differs from source-bounded pinned subset")
    digest=sha256(expected).hexdigest()
    old.require(digest==EXPECTED_PROJECTION_SHA[(w,h)],"source projection drift")
    return SafeGeometry(full,bounded,digest)

def observe(frame,geometry,order):
    old.require(isinstance(geometry,SafeGeometry),"independent safe native geometry required")
    # Identical full-color strict decoder/card/diamond, zero unknown
    # admitted *within* the proven safe sample set. No fallback to a
    # guessed label or classifier on the omitted detail-contaminated band.
    return old.observe(frame,geometry.bounded,order)

def _rejected(fn):
    try:fn()
    except old.Refused:return
    raise AssertionError("unsafe native observation admitted")

def self_test(root):
    native=synthetic=negative=old_refusal=0
    for w,h in old.PINS:
        a=(root/f"current-{w}x{h}.txt").read_bytes()
        b=(root/f"c1-{w}x{h}.txt").read_bytes()
        c=(root/f"safe-current-{w}x{h}.txt").read_bytes()
        d=(root/f"safe-c1-{w}x{h}.txt").read_bytes()
        g=parse_safe(a,b,c,d,w,h);native+=2
        other=next((x,y) for x,y in old.PINS if (x,y)!=(w,h))
        swapped=(root/f"safe-current-{other[0]}x{other[1]}.txt").read_bytes()
        for bad in (c[:-1],c+b"unexpected\n",swapped,c.replace(b"guard_px=1",b"guard_px=0")):
            _rejected(lambda bad=bad:parse_safe(a,b,bad,bad,w,h));negative+=1
        _rejected(lambda:parse_safe(a,b,c,c[:-1],w,h));negative+=1
        # A primitive independent native proof is required even if a
        # synthetic frame could match the old full geometry.
        _rejected(lambda:observe(old._synthetic(g.original,old.NAMES,0,0,old.direct,0),g.original,old.NAMES));negative+=1
        for order in (old.NAMES,tuple(reversed(old.NAMES))):
            for transfer in (old.direct,old.srgb):
                for off in (0,1):
                    for selected in range(6):
                        frame=old._synthetic(g.original,order,off,selected,transfer,1)
                        data=bytearray(frame.data)
                        # Deliberate unknown detail-color corruption only
                        # where the independent source derivation excluded
                        # old coordinates; old full classifier must refuse.
                        full_mask=g.original.row(0,selected==0)
                        retained={(x,y) for x,y,_ in g.row(0,selected==0).points}
                        dropped=next((x,y) for x,y,_ in full_mask.points if (x,y) not in retained)
                        fg=tuple(round(transfer(v)*255) for v in (.98,.97,.92))
                        unknown=(230,100,50) if transfer==old.direct else (245,100,50)
                        old._set(data,w,dropped,unknown)
                        f=old.Frame(w,h,bytes(data),2)
                        _rejected(lambda:old.observe(f,g.original,order));old_refusal+=1
                        o=observe(f,g,order)
                        assert (o.offset,o.selected_rank,o.labels)==(off,off+selected,order[off:off+6]);synthetic+=1
                        # The SAME unknown in any retained discriminative
                        # point still fails. A missing whole label and
                        # swapped native order still fail strictly.
                        m=g.row(selected,True)
                        x,y,bits=next(p for p in m.points if p[2]!=old.ALL)
                        altered=bytearray(f.data);old._set(altered,w,(x,y),unknown)
                        _rejected(lambda:observe(old.Frame(w,h,bytes(altered),3),g,order));negative+=1
                        altered=bytearray(f.data);old._set(altered,w,(x,y),fg if f.pixel(x,y)!=fg else (40,60,80))
                        _rejected(lambda:observe(old.Frame(w,h,bytes(altered),3),g,order));negative+=1
                        absent=bytearray(f.data)
                        for ax,ay,_ in m.points:old._set(absent,w,(ax,ay),(40,60,80))
                        _rejected(lambda:observe(old.Frame(w,h,bytes(absent),4),g,order));negative+=1
                        _rejected(lambda:observe(f,g,tuple(reversed(order))));negative+=1
        print(f"SEVEN_SAFE_PURE_SIZE_OK width={w} height={h} safe_sha={g.proof_digest} old_pin={g.digest} exact_native_pairs=1")
    assert (native,synthetic,old_refusal,negative)==(12,288,288,1188),(native,synthetic,old_refusal,negative)
    print("SEVEN_SAFE_PURE_OK current_c1=12 inherited_old_refusal=288 safe_synthetic=288 safe_refused=1188 no_screen=1")

if __name__=="__main__":
    assert len(sys.argv)==3 and sys.argv[1]=="proof"
    self_test(Path(sys.argv[2]))
