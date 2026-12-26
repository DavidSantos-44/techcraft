"""Strict per-pose full RGBA byte equality plus balanced same-device ABBA times."""
import hashlib,re,statistics,sys
from pathlib import Path
prefix=sys.argv[1]
text=Path(prefix+".log").read_text(encoding="utf-8")
rows=re.findall(r"PRISMA_INDIRECT_PAIR lod=(\d+) run=(\d+) indirect=(true|false) ms=([\d.]+)",text)
assert len(rows)==48,rows
for lod in range(3):
    seen={}
    for l,r,mode,ms in rows:
        if int(l)!=lod:continue
        run=int(r);assert run not in seen
        assert (mode=="true")== (run%4 in (1,2))
        seen[run]=(mode,float(ms))
    assert set(seen)==set(range(16))
    baseline=Path(f"{prefix}-pair-lod-{lod}-run-0.rgba").read_bytes()
    assert len(baseline)==768*480*4
    for run in range(16):
        assert Path(f"{prefix}-pair-lod-{lod}-run-{run}.rgba").read_bytes()==baseline,(lod,run)
    direct=[ms for run,(mode,ms) in seen.items() if run>=4 and mode=="false"]
    candidate=[ms for run,(mode,ms) in seen.items() if run>=4 and mode=="true"]
    assert len(direct)==len(candidate)==6
    a,b=statistics.median(direct),statistics.median(candidate)
    print(f"PRISMA_INDIRECT_PAIR_EXACT lod={lod} captures=16 sha={hashlib.sha256(baseline).hexdigest()} direct_ms={a:.5f} indirect_ms={b:.5f} gain_pct={(a-b)/a*100:.2f}")
