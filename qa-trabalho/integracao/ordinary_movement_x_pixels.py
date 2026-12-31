"""Strict pure displayed-X prefix adapter for ordinary Pacífico/Nado QA.

Live admission requires a static size->SHA pin from reviewed Linux AND
Windows exact native current+c1 artifacts. No game/input/save API.
This decoder never claims Y, Z, chunk, float precision, movement or physics.
"""
from __future__ import annotations
import hashlib
import math
import re
import sys
from dataclasses import dataclass
from pathlib import Path
import ordinary_magma_physical_pixels as p

SIZES=((800,600),(1024,768),(1000,700),(1016,731),(1920,1080),(1000,711))
# Exact dual-native prior 6d0f5a9e run 52894620396; no generated or guessed pins.
LIVE_X_PINS={
    (800,600):"807cb4314bb63ed6d9938634c3a8d6b5773228a18362e25009e4b516f47c9ff4",
    (1024,768):"7ea12e453d33091e4b034602b5ef6ca3756ba3b2b08895ba070fe38d2a3d23a6",
    (1000,700):"75ebb3c8892e8b0c0fe18bd997ef58ceb90830384edf3eb1a1f8ec3804a68bf5",
    (1016,731):"908e102fb3847bb10d850aeb27cf94044f30f319dab37a6488f810205abe974c",
    (1920,1080):"6bda59e11503463a12afb5cc11fa35ba4a538d8fec736995c831aef5b0439949",
    (1000,711):"ac24fd0fc3722682b269483e51f58795c1c90c9b0f498d1c7253fd20cabf9753",
}
VALID=140
NONNEG=1000
TOKENS=("-0.0","-0.1","-1.0","-4.5","-8.5","-9.9","-10.0","-13.9","-99.9",
        "100.0","109.9","110.1","130.0","139.9","999.9","1000.0","1234.5","123456.7",
        "NaN","inf","-inf")
ROWS=NONNEG+len(TOKENS)+1
WORDS=(ROWS+63)//64
ALL=(1<<ROWS)-1
ADMITTED=(1<<VALID)-1
ABSENT=ROWS-1
assert ROWS==1022 and WORDS==16
Refusal=p.Refusal
require=p.require


def expected_prefix(n):
    if n==ABSENT:return "absent"
    token=f"{n//10}.{n%10}" if n<NONNEG else TOKENS[n-NONNEG]
    return ("POS X "+token+" Y ")[:12].encode("ascii").hex()


@dataclass(frozen=True)
class Geometry:
    size: tuple[int,int]
    digest: str
    points: tuple
    pads: tuple
    common: int
    min_pair: int
    numeric_min_pair: int


def _parse_proof_payload(payload: bytes,size: tuple[int,int])->Geometry:
    # Read-only pure proof path, not a live pin. Both artifact copies are
    # compared by the CI test below before these bytes can be inspected.
    require(size in SIZES,"unsupported native X dimensions")
    w,h=size
    rows=[];points=[];pads=[];cells={};seen=set();summary=None
    try:
        lines=payload.decode("ascii").splitlines()
    except UnicodeDecodeError as exc:
        raise Refusal("non-ASCII native X payload") from exc
    stage=0
    for line in lines:
        fields=line.split()
        if len(fields)==4 and fields[0]=="ROW":
            require(stage==0,"row after mask")
            n=len(rows)
            require(n<ROWS and fields==["ROW",str(n),"V" if n<VALID else "N",expected_prefix(n)],"wrong native X template")
            rows.append(fields[3])
        elif len(fields)==4 and fields[0]=="CELL":
            require(stage==0 and len(rows)==ROWS and all(v.isdigit() for v in fields[1:]),"invalid native numeric cell")
            k,lo,hi=map(int,fields[1:])
            require(k==6+len(cells) and k<=8 and 0<=lo<=hi<w and (not cells or cells[k-1][1]<lo),"overlapping/out-of-order cell")
            cells[k]=(lo,hi)
        elif len(fields)==3 and fields[0]=="PAD":
            require(stage<=1 and len(rows)==ROWS and set(cells)=={6,7,8},"pad before native rows/cells")
            stage=1
            require(all(v.isdigit() for v in fields[1:]),"invalid pad coordinates")
            xy=tuple(map(int,fields[1:]))
            require(0<=xy[0]<w and 0<=xy[1]<h and xy not in seen,"invalid pad")
            seen.add(xy);pads.append(xy)
        elif len(fields)==4 and fields[0]=="MASK":
            require(stage in (1,2) and len(pads)>=4,"mask before native pads")
            stage=2
            require(fields[1].isdigit() and fields[2].isdigit(),"invalid mask coordinates")
            x,y=int(fields[1]),int(fields[2])
            require(0<=x<w and 0<=y<h and (x,y) not in seen and bool(re.fullmatch(r"[0-9a-f]{256}",fields[3])),"invalid X mask")
            require(not points or (y,x)>(points[-1][1],points[-1][0]),"nondeterministic X mask order")
            bits=int(fields[3],16)
            require(0<=bits<=ALL and bits>>ABSENT==0,"invalid X mask bits")
            seen.add((x,y));points.append((x,y,bits))
        elif line.startswith("MOVEMENT_X_GEOMETRY_OK "):
            require(stage==2 and summary is None,"invalid native X summary order")
            stage=3;summary=line
        else:
            raise Refusal("unknown native prefix payload record")
    common=sum(m&ADMITTED==ADMITTED for _,_,m in points)
    require(len(rows)==ROWS and len(pads)>=4 and len(points)>0 and common>=4,"incomplete native X proof")
    # Independent pure pair verification. One byte per coordinate does
    # not change Hamming count and avoids shift-accumulating huge ints.
    signatures=tuple(int.from_bytes(bytes((m>>n)&1 for _,_,m in points),"little") for n in range(ROWS))
    require(signatures[ABSENT]==0 and all(s.bit_count()>=4 for s in signatures[:VALID]),"missing native prefix foreground")
    min_pair=min((signatures[a]^signatures[b]).bit_count() for a in range(VALID) for b in range(a+1,ROWS))
    require(min_pair>=2,"native X template pair ambiguity")
    cell_masks={k:int.from_bytes(bytes(int(lo<=x<=hi) for x,_,_ in points),"little") for k,(lo,hi) in cells.items()}
    guards=[]
    for a in range(VALID):
        guards.extend(((signatures[a]^signatures[b])&cell_masks[6]).bit_count() for b in (NONNEG,NONNEG+18,NONNEG+19))
        for d in range(10):
            k,b=(7,100+10*d) if a<100 else (8,d)
            guards.append(((signatures[a]^signatures[b])&cell_masks[k]).bit_count())
    numeric_min=min(guards)
    require(numeric_min>=2,"native numeric width/sign mask guard ambiguity")
    expected=(f"MOVEMENT_X_GEOMETRY_OK width={w} height={h} valid={VALID} negatives={ROWS-VALID} "
              f"suffix_variants={4*(VALID+len(TOKENS)+4)} points={len(points)} pads={len(pads)} common={common} min_pair={min_pair} numeric_min_pair={numeric_min} "
              f"words={WORDS} rows={ROWS} prefix_chars=12 native_only=1 no_screen=1")
    require(summary==expected,"native X summary does not match explicit geometry")
    return Geometry(size,hashlib.sha256(payload).hexdigest(),tuple(points),tuple(pads),common,min_pair,numeric_min)


def parse_live_geometry(payload:bytes,size:tuple[int,int])->Geometry:
    require(size in LIVE_X_PINS and hashlib.sha256(payload).hexdigest()==LIVE_X_PINS[size],"unreviewed native X payload")
    return _parse_proof_payload(payload,size)


def bounds(transfer):
    panel=p.bounds_of(p.PANEL_LINEAR,transfer)
    # Cached shadow pass is black; it can only reduce underlying panel RGB.
    # A strong foreground glyph then alpha-composites over that shadow or
    # panel. Enclose both, with outward byte quantization like prior F3.
    bg=tuple((0,hi) for _,hi in panel)
    a=p.f32(p.F3_TEXT[3])
    fg=p.bounds_of(tuple((p.f32(v)*a,p.f32(v)*a+p.inverse_byte(hi,transfer)*(1-a))
                         for v,(_,hi) in zip(p.F3_TEXT[:3],panel)),transfer)
    require(any(hi<lo_fg for (_,hi),(lo_fg,_) in zip(bg,fg)),"overlap prefix FG/BG")
    return panel,bg,fg


@dataclass(frozen=True)
class DisplayedX:
    tenths: int
    transfer: str
    samples: int

    @property
    def label(self):
        return f"{self.tenths//10}.{self.tenths%10}"


def _decode(g:Geometry,sample)->DisplayedX:
    # Pure path used by tests; callers of a live capture use observe_x.
    points=[(m,p.read_sample(sample,x,y)) for x,y,m in g.points]
    pads=[p.read_sample(sample,x,y) for x,y in g.pads]
    out=[]
    for transfer in p.TRANSFERS:
        panel,bg,fg=bounds(transfer)
        if not all(p.fit(c,panel) and not p.fit(c,fg) for c in pads):continue
        if not all(p.fit(c,fg) and not p.fit(c,bg) for m,c in points if m&ADMITTED==ADMITTED):continue
        mask=ALL
        for m,c in points:
            b,f=p.fit(c,bg),p.fit(c,fg)
            if b==f:mask=0;break
            mask&= m if f else ALL^m
            if not mask:break
        # Keep all native negatives in bitset. Out-of-domain, absent,
        # unknown and ambiguous prefix matches never round to a valid X.
        if p.one_bit(mask) and mask&ADMITTED:
            out.append(DisplayedX(mask.bit_length()-1,transfer,len(points)+len(pads)))
    require(len(out)==1,"native X prefix unknown/ambiguous/outside bounded domain")
    return out[0]


def observe_x(g:Geometry,frame)->DisplayedX:
    require(g.size in LIVE_X_PINS and LIVE_X_PINS[g.size]==g.digest,"unreviewed native X geometry")
    require(isinstance(frame,p.CapturedFrame) and frame.size==g.size,"one matching immutable foreground frame required")
    return _decode(g,frame.pixel)


def refuse(fn):
    try:
        fn()
    except Refusal:return
    raise AssertionError("negative native X control admitted")


def _synthetic(g,n,transfer):
    # Completely synthetic pixels solely to exercise the native masks.
    panel,bg,fg=bounds(transfer)
    # Vary arbitrary scene/shadow extrema. Both endpoint enclosure and
    # quantization are explicitly tested, not guessed nearest RGB.
    def choose(intervals,mode):
        return tuple(lo if mode==0 else hi if mode==1 else (lo+hi)//2 for lo,hi in intervals)
    pixels={(x,y):choose(fg if m>>n&1 else bg,(i+n)%3)
            for i,(x,y,m) in enumerate(g.points)}
    for i,(x,y) in enumerate(g.pads):pixels[x,y]=choose(panel,(i+n)%3)
    return pixels


def test_pair(a,b,size,swapped):
    require(a==b,"current/c1 native prefix payload mismatch")
    g=_parse_proof_payload(a,size)
    # Exact bytes are now admitted, but no unreviewed payload/size is.
    assert parse_live_geometry(a,size)==g and parse_live_geometry(b,size)==g
    refuse(lambda:parse_live_geometry(swapped,size))
    refuse(lambda:parse_live_geometry(a[:-1],size))
    refuse(lambda:parse_live_geometry(a+b"unknown\n",size))
    refuse(lambda:parse_live_geometry(a,(640,480)))
    refuse(lambda:observe_x(g,None))
    refuse(lambda:observe_x(g,p.CapturedFrame(1,1,(0,0,1,1),b"\x00"*4)))
    refuse(lambda:observe_x(g,p.CapturedFrame(1,1,(0,0,*size),b"")))
    # Parser still refuses incomplete/mutated records independently.
    refuse(lambda:_parse_proof_payload(a+b"unknown\n",size))
    refuse(lambda:_parse_proof_payload(a.replace(b"ROW 0 V ",b"ROW 0 N ",1),size))
    count=flips=neg=0
    for transfer in p.TRANSFERS:
        for n in range(VALID):
            px=_synthetic(g,n,transfer)
            d=_decode(g,lambda x,y:px[x,y])
            assert (d.tenths,d.transfer,d.label)==(n,transfer,f"{n//10}.{n%10}")
            count+=1
            # One binary foreground/background coordinate flip. Native
            # min_pair>=2 proves it cannot become any other admitted row.
            x,y,m=next(r for r in g.points if r[2]&ADMITTED!=ADMITTED)
            _,bg,fg=bounds(transfer)
            old=px[x,y]
            box=bg if m>>n&1 else fg
            px[x,y]=tuple((lo+hi)//2 for lo,hi in box)
            refuse(lambda:_decode(g,lambda x,y:px[x,y]))
            px[x,y]=old
            flips+=1
        # Native min_pair above checked all 882 negatives exactly. Pure
        # decode every 17th exhaustive out-of-range tenth and EVERY
        # explicit sign/wider/nonfinite/absent control as well.
        for n in (*range(VALID,NONNEG,17),NONNEG-1,*range(NONNEG,ROWS)):
            px=_synthetic(g,n,transfer)
            refuse(lambda:_decode(g,lambda x,y:px[x,y]))
            neg+=1
        # Pure synthetic frame exercises the actual public pinned observer,
        # not a screenshot; frame identity is intentionally fictional here.
        for n in (0,85,110,139):
            px=_synthetic(g,n,transfer)
            w,h=size
            bgra=bytearray(w*h*4)
            for (x,y),(r,gc,b) in px.items():
                i=(y*w+x)*4
                bgra[i:i+4]=bytes((b,gc,r,255))
            frame=p.CapturedFrame(1,1,(0,0,w,h),bytes(bgra))
            d=observe_x(g,frame)
            assert (d.tenths,d.transfer)==(n,transfer)
        px=_synthetic(g,85,transfer)
        del px[g.pads[0]]
        refuse(lambda:_decode(g,lambda x,y:px[x,y]))
        px=_synthetic(g,110,transfer)
        x,y,_=g.points[0]
        px[x,y]=(180,0,180)
        refuse(lambda:_decode(g,lambda x,y:px[x,y]))
    assert count==280 and flips==280 and neg==148
    print(f"MOVEMENT_X_PURE_OK width={size[0]} height={size[1]} sha256={g.digest} bytes={len(a)} "
          f"positive={count} flipped_refused={flips} negative_refused={neg} missing_pad_refused=2 unknown_rgb_refused=2 "
          f"all_native_negative_pairs={ROWS-VALID} pinned=2 pin_refusals=7 pinned_synthetic_frames=8 no_screen=1")
    return g.digest


def main():
    assert len(sys.argv)==3 and sys.argv[1]=="proof"
    root=Path(sys.argv[2])
    assert set(LIVE_X_PINS)==set(SIZES) and len(set(LIVE_X_PINS.values()))==6
    for idx,size in enumerate(SIZES):
        wh=f"{size[0]}x{size[1]}"
        swap=SIZES[(idx+1)%len(SIZES)]
        sw=f"{swap[0]}x{swap[1]}"
        test_pair((root/f"current-{wh}.txt").read_bytes(),(root/f"c1-{wh}.txt").read_bytes(),size,(root/f"current-{sw}.txt").read_bytes())
    print("MOVEMENT_X_ALL_PURE_OK current_c1=6 positives=1680 flips_refused=1680 negatives_refused=888 missing_pad_refused=12 unknown_rgb_refused=12 pinned=12 pin_refusals=42 pinned_synthetic_frames=48 no_screen=1")


if __name__=="__main__":
    main()
