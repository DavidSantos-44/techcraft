"""Strict pure seven-room world menu adapter, no Windows/OS input or live-screen claim.

The caller must supply one immutable RGB frame captured from the foreground
client, exact native current and c1 geometry bytes, and the live read-only
native list order. No screenshot assembly from separate observations.
"""
from dataclasses import dataclass
from hashlib import sha256
from math import ceil
from pathlib import Path
import re
import sys
import zipfile

NAMES = ("01 Fome", "02 Pacifico", "03 Nado", "04 Toque suave",
         "05 Prata tijolos", "06 Prata musgo", "07 Magma")
# Actual complete geometry payloads, BOTH current/c1 matched in eb89e44d,
# run 52861311297, exact Windows artifact 18285768324.
PINS = {
    (800, 600): "d48f339d21436f28136c37407eacfe35cd8d9b7857608da2200f6f3c237787e4",
    (1024, 768): "01ee928c9d0acfb7e650172fad30d9d9a67f09e636c08dba4283785e6a9f857a",
    (1000, 700): "cb38fce82851c599d26422dccacbfd4a8bae9d4fa28c83c57f213a949440ee09",
    (1016, 731): "52ce8ec581c8606dd69a73e9f3f1062eaebd7764a5bf2267d800682b704d8032",
    (1920, 1080): "c498cf62027071ab0d538284f88ef7d10bb7f15ebeae952a3ef6bd4dc145a59e",
    (1000, 711): "2e525e91ab5928d951b6018e675a79f39206ce7d3d597b1a961ec742fa2cb846",
}
ALL = (1 << len(NAMES)) - 1
TAGS = tuple(f"ROW{row}-A{active}" for row in range(6) for active in range(2))
MENU_MARKER = "MAGMA_GEOMETRY_MENU_OK visible_rows=6 names=7 active_states=2 scroll_0_1_possible=1 order_read_live_later=1 native_only=1"


class Refused(ValueError):
    """An observation is absent, ambiguous or outside proven geometry."""


def require(condition, reason):
    if not condition:
        raise Refused(reason)


@dataclass(frozen=True)
class Mask:
    points: tuple  # ordered (x,y,bits) from actual native witness
    common: tuple  # every point set in ALL seven templates


@dataclass(frozen=True)
class Geometry:
    width: int
    height: int
    digest: str
    # fixed order TAGS, immutable; no caller-provided labels or point edits
    masks: tuple

    def row(self, row, active):
        return self.masks[2 * row + int(active)]


def parse_geometry(current, prior, width, height):
    """Admit exact known native payloads only; a new size needs fresh proof."""
    require(type(current) is bytes and type(prior) is bytes, "native bytes required")
    require((width, height) in PINS, "unproven client size")
    digest = sha256(current).hexdigest()
    require(current == prior and digest == PINS[(width, height)], "changed native geometry")
    try:
        lines = current.decode("utf-8", "strict").splitlines()
    except UnicodeError as exc:
        raise Refused("native geometry UTF8") from exc
    labels = {tag: {} for tag in TAGS}
    points = {tag: [] for tag in TAGS}
    negatives = set()
    stats = {}
    for line in lines:
        if line.startswith("TEMPLATE ROW"):
            m = re.fullmatch(r"TEMPLATE (ROW[0-5]-A[01]) ([0-6]) name=(.+)", line)
            require(m is not None, "bad native row template")
            tag, n, name = m.group(1), int(m.group(2)), m.group(3)
            require(n not in labels[tag] and name == NAMES[n], "bad/duplicate name")
            labels[tag][n] = name
        elif line.startswith("NEGATIVE ROW"):
            m = re.fullmatch(r"NEGATIVE (ROW[0-5]-A[01]) 7 absent-label", line)
            require(m is not None and m.group(1) not in negatives, "bad negative")
            negatives.add(m.group(1))
        elif line.startswith("MASK ROW"):
            m = re.fullmatch(r"MASK (ROW[0-5]-A[01]) ([0-9]+) ([0-9]+) ([0-9a-f]{32})", line)
            require(m is not None, "bad native mask")
            tag, x, y, bits = m.group(1), int(m.group(2)), int(m.group(3)), int(m.group(4), 16)
            require(0 <= x < width and 0 <= y < height and 0 < bits <= ALL, "mask extent/negative bit")
            pp = points[tag]
            require(not pp or (pp[-1][1], pp[-1][0]) < (y, x), "duplicate/out of order mask point")
            pp.append((x, y, bits))
        elif line.startswith("MAGMA_GEOMETRY_GLYPH_OK tag=ROW"):
            m = re.fullmatch(r"MAGMA_GEOMETRY_GLYPH_OK tag=(ROW[0-5]-A[01]) width=([0-9]+) height=([0-9]+) valid=7 negatives=1 points=([0-9]+) masks=([0-9]+) common=([0-9]+) min_pair=([0-9]+) native_only=1", line)
            require(m is not None and m.group(1) not in stats, "bad/duplicate native statistics")
            tag, *values = m.groups()
            stats[tag] = tuple(map(int, values))
    require(lines.count(MENU_MARKER) == 1, "native menu proof absent")
    require(lines.count(f"MAGMA_PHYSICAL_GEOMETRY_OK width={width} height={height} no_screen_or_app=1") == 1,
            "native complete geometry proof absent")
    require(negatives == set(TAGS) and set(stats) == set(TAGS), "missing row states")
    output = []
    for tag in TAGS:
        pp = tuple(points[tag])
        require(labels[tag] == dict(enumerate(NAMES)), "incomplete name table")
        common = tuple((x, y) for x, y, m in pp if m == ALL)
        # Explicit negative 7 has no pixels. Recompute every pair including it.
        pair_min = min(sum(((m >> a) ^ (m >> b)) & 1 for _, _, m in pp)
                       for a in range(7) for b in range(a + 1, 8))
        computed = (width, height, len(pp), len({m for _, _, m in pp}), len(common), pair_min)
        require(computed == stats[tag] and len(common) >= 4 and pair_min >= 2, "native mask ambiguity/stat mismatch")
        output.append(Mask(pp, common))
    return Geometry(width, height, digest, tuple(output))


@dataclass(frozen=True)
class Frame:
    width: int
    height: int
    # Single immutable RGB8 capture, row-major, top-left origin.
    data: bytes
    sequence: int  # strictly increasing token from actual foreground caller

    def __post_init__(self):
        require(type(self.width) is int and type(self.height) is int
                and (self.width, self.height) in PINS, "unproven RGB frame extent")
        require(type(self.data) is bytes and len(self.data) == self.width * self.height * 3,
                "incomplete/nonimmutable RGB frame")
        require(type(self.sequence) is int and self.sequence >= 0, "capture token required")

    def pixel(self, x, y):
        require(0 <= x < self.width and 0 <= y < self.height, "pixel outside client")
        i = 3 * (y * self.width + x)
        return tuple(self.data[i:i + 3])

    @property
    def digest(self):
        return sha256(self.data).hexdigest()


def card_points(width, height):
    # Identical R8 world-card body and readiness diamond pixel coordinates.
    aspect = width / height
    w = max(.66, min(1.84, 1.62 / aspect))
    x = int(width * (1 + w / 2) / 2 - .007 * height)
    diamond = round(width * (1 - w / 2 + .030 / aspect) / 2)
    require(height * .014 / 2 > 3., "diamond too small")
    body = tuple(tuple((x + dx, int(height * (.25375 + .0775 * i)) + dy)
                       for dx in (-2, 0, 2) for dy in (-3, 0, 3)) for i in range(6))
    gold = tuple(tuple((diamond + dx, round(height * (.25375 + .0775 * i)) + dy)
                       for dx in (-1, 0, 1) for dy in (-1, 0, 1)) for i in range(6))
    return body, gold


def category(rgb):
    r, g, b = rgb
    if g - r >= 20 and g - b >= 20:
        return "active"
    if b - g >= 12 and g - r >= 12:
        return "blue"
    return "ambiguous"


def native_gold(pixels):
    return all(r >= 200 and g >= 160 and b <= 180 and r > g and g-b >= 25
               for r, g, b in pixels)


def selected_card(frame):
    body, diamonds = card_points(frame.width, frame.height)
    rows = [{category(frame.pixel(x, y)) for x, y in rr} for rr in body]
    golds = [native_gold(frame.pixel(x, y) for x, y in rr) for rr in diamonds]
    require(rows.count({"active"}) == 1 and rows.count({"blue"}) == 5, "world cards ambiguous")
    selected = rows.index({"active"})
    require(golds.count(True) == 1 and golds[selected], "world diamond ambiguous")
    return selected


# Source shell.rs row text opaque [0.98,0.97,0.92,1.0].
# Label starts .014 below bevel (.007). ASCII uppercase height is
# 7*5*.013/7=.065, so label bottom y0+.056 is above detail top y0+.050.
# Neither selected diamond nor card border reaches mask text x extent.
# The card fill maximum is .58, min alpha .92. Even a white underlying
# scene gives <= .58 + .08 = .66 in linear space; label shadow darkens.
# Admit only a measured uniform common-pixel color consistent with exactly
# one of direct UNORM or SRGB transfer and conservatively reject all pixels
# between that calibrated exact color and the source-derived background cap.
def srgb(x):
    return 12.92 * x if x <= .0031308 else 1.055 * x ** (1 / 2.4) - .055


def direct(x):
    return x


def calibrate(common_pixels):
    require(len(common_pixels) >= 4 and len(set(common_pixels)) == 1, "absent/unstable opaque common glyph")
    fg = common_pixels[0]
    transfers = [t for t in (direct, srgb) if all(abs(c - t(v) * 255) <= 1
                 for c, v in zip(fg, (.98, .97, .92)))]
    require(len(transfers) == 1, "opaque common glyph transfer unknown/ambiguous")
    t = transfers[0]
    bg_max = ceil(t(.66) * 255) + 1  # conservative quantization envelope, not learned threshold
    require(min(fg) > bg_max, "foreground/background bounds overlap")
    return fg, bg_max


def classify_bit(rgb, fg, bg_max):
    if rgb == fg:
        return 1
    if max(rgb) <= bg_max:
        return 0
    raise Refused("unknown label pixel")


def decode_row(mask, frame, fg, bg_max):
    possible = ALL
    for x, y, bits in mask.points:
        bit = classify_bit(frame.pixel(x, y), fg, bg_max)
        possible &= bits if bit else (ALL ^ bits)
    require(possible != 0 and possible & (possible - 1) == 0, "absent/changed/ambiguous label")
    return NAMES[possible.bit_length() - 1]


@dataclass(frozen=True)
class Observation:
    order: tuple
    labels: tuple
    offset: int
    selected_row: int
    selected_rank: int
    sequence: int
    digest: str


def observe(frame, geometry, order):
    require((frame.width, frame.height) == (geometry.width, geometry.height)
            and geometry.digest == PINS[(frame.width, frame.height)], "frame/witness dimensions")
    require(type(order) is tuple and len(order) == 7 and set(order) == set(NAMES), "native order not exact seven-room permutation")
    selected = selected_card(frame)
    masks = tuple(geometry.row(i, i == selected) for i in range(6))
    fg, bg_max = calibrate([frame.pixel(x,y) for mask in masks for x,y in mask.common])
    labels = tuple(decode_row(mask, frame, fg, bg_max) for mask in masks)
    offsets = [i for i in (0, 1) if labels == order[i:i+6]]
    require(len(offsets) == 1, "visible six labels not unique native order slice")
    off = offsets[0]
    return Observation(order, labels, off, selected, off + selected, frame.sequence, frame.digest)


@dataclass(frozen=True)
class Step:
    vk: int
    expected_rank: int
    order: tuple
    earlier_sequence: int
    earlier_digest: str


def next_step(before, target_name):
    require(target_name in NAMES, "unknown world")
    target = before.order.index(target_name)
    if target == before.selected_rank:
        return None
    direction = 1 if target > before.selected_rank else -1
    # Caller must invoke existing R8 dedicated key(h,40/38) exactly once.
    return Step(40 if direction == 1 else 38, before.selected_rank + direction,
                before.order, before.sequence, before.digest)


def verify_arrival(step, after):
    # Passive observation only. No repeat key, no fallback selection.
    require(after.sequence > step.earlier_sequence and after.digest != step.earlier_digest,
            "stale capture")
    require(after.order == step.order and after.selected_rank == step.expected_rank,
            "wrong/ambiguous native menu arrival")
    return after


def _refuses(fn):
    try:
        fn()
    except Refused:
        return
    raise AssertionError("unexpectedly admitted invalid observation")


def _set(data, w, xy, rgb):
    x,y = xy
    i = 3 * (y*w+x)
    data[i:i+3] = bytes(rgb)


def _synthetic(geom, order, offset, selected, transfer, seq):
    # Explicitly a mask-derived synthetic RGB test, never a physical frame.
    w,h = geom.width,geom.height
    data = bytearray(bytes((40,60,80)) * (w*h))
    fg = tuple(round(transfer(v)*255) for v in (.98,.97,.92))
    body,gold = card_points(w,h)
    occupied = {p for rr in body+gold for p in rr}
    for row in range(6):
        mask = geom.row(row,row==selected)
        label = NAMES.index(order[offset+row])
        for x,y,bits in mask.points:
            assert (x,y) not in occupied  # witness name and classifier sample isolation
            if bits >> label & 1:
                _set(data,w,(x,y),fg)
        for point in body[row]:
            _set(data,w,point,(80,140,90) if row==selected else (50,90,130))
        if row==selected:
            for point in gold[row]:
                _set(data,w,point,(255,225,130))
    return Frame(w,h,bytes(data),seq)


def self_test(archive):
    """Read authorized native geometry logs only, not exes/screens/saves."""
    nframes = nrefused = ntrans = nrows = 0
    with zipfile.ZipFile(archive) as z:
        for w,h in PINS:
            a=z.read(f"current-{w}x{h}.txt")
            b=z.read(f"c1-{w}x{h}.txt")
            g=parse_geometry(a,b,w,h)
            _refuses(lambda:parse_geometry(a+b"x",b,w,h))
            _refuses(lambda:parse_geometry(a+b"x",a+b"x",w,h))
            _refuses(lambda:parse_geometry(a,b,640,480))
            nrefused+=3
            # Test each individual native row/active/name template, plus the
            # explicit absent negative, through the actual RGB decoder.
            class RowFixture:
                def __init__(self, mask, index):
                    self.samples={(x,y):fg if bits >> index & 1 else bg for x,y,bits in mask.points}
                def pixel(self,x,y):
                    return self.samples[(x,y)]
            fg=tuple(round(direct(v)*255) for v in (.98,.97,.92))
            bg=(40,60,80)
            _, cap=calibrate([fg]*4)
            for mask in g.masks:
                for index in range(7):
                    fixture=RowFixture(mask,index)
                    assert decode_row(mask,fixture,fg,cap)==NAMES[index]
                    x,y,_=next(p for p in mask.points if p[2]!=ALL)
                    fixture.samples[x,y]=bg if fixture.samples[x,y]==fg else fg
                    _refuses(lambda:decode_row(mask,fixture,fg,cap))
                    nrows+=1;nrefused+=1
                absent=RowFixture(mask,7)
                _refuses(lambda:decode_row(mask,absent,fg,cap))
                nrefused+=1
            for order in (NAMES,tuple(reversed(NAMES))):
                for transfer in (direct,srgb):
                    for offset in (0,1):
                        for selected in range(6):
                            f=_synthetic(g,order,offset,selected,transfer,1)
                            o=observe(f,g,order)
                            assert (o.labels,o.offset,o.selected_rank)==(order[offset:offset+6],offset,offset+selected)
                            nframes+=1
                            # One point flipped among discriminative (non-common)
                            # mask samples; unknown color separately refused.
                            row=g.row(selected,True)
                            x,y,bits=next(p for p in row.points if p[2]!=ALL)
                            data=bytearray(f.data)
                            fg=tuple(round(transfer(v)*255) for v in (.98,.97,.92))
                            rgb=(40,60,80) if f.pixel(x,y)==fg else fg
                            _set(data,w,(x,y),rgb)
                            _refuses(lambda:observe(Frame(w,h,bytes(data),2),g,order))
                            _set(data,w,(x,y),(230,100,50) if transfer==direct else (245,100,50))
                            _refuses(lambda:observe(Frame(w,h,bytes(data),2),g,order))
                            nrefused+=2
                    # Actual native scroll-boundary pattern modeled by pure frames.
                    # Rank5 row5 offset0 -> rank6 row5 offset1 and back; note
                    # returning to rank5 from bottom may keep offset1 row4.
                    old=observe(_synthetic(g,order,0,5,transfer,10),g,order)
                    step=next_step(old,order[6]);assert step.vk==40
                    bottom=observe(_synthetic(g,order,1,5,transfer,11),g,order)
                    assert verify_arrival(step,bottom)==bottom
                    _refuses(lambda:verify_arrival(step,old))
                    wrong=observe(_synthetic(g,order,1,4,transfer,12),g,order)
                    _refuses(lambda:verify_arrival(step,wrong))
                    step=next_step(bottom,order[5]);assert step.vk==38
                    assert verify_arrival(step,wrong)==wrong
                    assert next_step(wrong,order[5]) is None
                    ntrans+=2;nrefused+=2
                    # Whole-label order and missing gold checks.
                    _refuses(lambda:observe(_synthetic(g,order,0,0,transfer,1),g,tuple(reversed(order))))
                    f=_synthetic(g,order,0,0,transfer,1);data=bytearray(f.data)
                    for xy in card_points(w,h)[1][0]:_set(data,w,xy,(40,60,80))
                    _refuses(lambda:observe(Frame(w,h,bytes(data),2),g,order))
                    # Absent common glyph and nonuniform common glyph.
                    data=bytearray(f.data)
                    row=g.row(0,True)
                    for xy in row.common:_set(data,w,xy,(40,60,80))
                    _refuses(lambda:observe(Frame(w,h,bytes(data),2),g,order))
                    data=bytearray(f.data);_set(data,w,row.common[0],(40,60,80))
                    _refuses(lambda:observe(Frame(w,h,bytes(data),2),g,order))
                    nrefused+=4
    assert (nframes,ntrans,nrows,nrefused)==(288,48,504,1314),(nframes,ntrans,nrows,nrefused)
    print(f"SEVEN_MENU_PURE_OK sizes=6 synthetic_frames={nframes} one_step_arrivals={ntrans} row_templates={nrows} refused={nrefused} actual_screen=0")


if __name__ == "__main__":
    if len(sys.argv)!=3 or sys.argv[1]!="self-test":
        raise SystemExit("explicit self-test and previously authorized geometry artifact zip required")
    self_test(Path(sys.argv[2]))
