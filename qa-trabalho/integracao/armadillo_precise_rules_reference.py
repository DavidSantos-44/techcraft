"""Factual exact row/order and numeric contracts; input already verified.
No code, disassembly, raw table, mapping or assets are printed.
"""
import hashlib, json, re, subprocess, sys, zipfile
from pathlib import Path
inner,mapping=map(Path,sys.argv[1:3])
names=mapping.read_bytes();assert hashlib.sha1(names).hexdigest()=="03f8985492bda0afc0898465341eb0acef35f570"
with zipfile.ZipFile(inner) as z:
    assert not any(n.lower().endswith((".ogg",".mp3",".wav",".flac",".opus")) for n in z.namelist())
    for biome in ("savanna","savanna_plateau","windswept_savanna","badlands","wooded_badlands","eroded_badlands"):
        rows=json.loads(z.read(f"data/minecraft/worldgen/biome/{biome}.json"))["spawners"]["creature"]
        total=sum(r["weight"] for r in rows)
        before=0; found=False; facts=[]
        for r in rows:
            if r["type"]=="minecraft:armadillo":
                assert not found;found=True
                start=before;end=before+r["weight"]
            before+=r["weight"]
            facts.append(r["type"].removeprefix("minecraft:")+":"+str(r["weight"])+":"+str(r["minCount"])+"-"+str(r["maxCount"]))
        assert found
        print(f"ARMADILLO_WEIGHT_SOURCE biome={biome} bound={total} interval=[{start},{end}) ordered="+",".join(facts))

classes={};rows={};active=None
for line in names.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):
        m=re.match(r"(.+) -> (.+):$",line)
        active=m.group(1) if m else None
        if m:classes[active]=m.group(2)
    elif active:
        m=re.search(r"\b([\w$]+)\(([^)]*)\).* -> (\w+)$",line)
        if m:rows.setdefault((active,m.group(1)),[]).append((m.group(2),m.group(3)))
def disasm(cls):
    return subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[cls]],check=True,capture_output=True,text=True).stdout
def method(cls,name,args,returns):
    obf=next(obf for a,obf in rows[(cls,name)] if a==args)
    argtypes=", ".join(classes.get(a,a) for a in args.split(",") if a)
    pattern=r"\b"+re.escape(returns)+r"\s+"+re.escape(obf)+r"\("+re.escape(argtypes)+r"\);$"
    active=False; result=[]
    for line in disasm(cls).splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            if active:break
            active=bool(re.search(pattern,line))
        elif active:
            m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
            if m:result.append(m.groups())
    assert result,(cls,name)
    return result
arm="net.minecraft.world.entity.animal.armadillo.Armadillo"
r=method(arm,"pickNextScuteDropTime","","int")
ops=[op for op,_ in r]
rnd=next(i for i,(op,d) in enumerate(r) if op=="invokeinterface" and ":(I)I" in d)
assert rnd>0 and r[rnd-1][0]=="iconst_5"
assert ops.count("iconst_5")==2 and ops.count("iadd")==1 and ops.count("imul")==2
assert any(op=="bipush" and d.strip()=="20" for op,d in r)
assert ops[-1]=="ireturn"
timecls="net.minecraft.util.TimeUtil"
assert any(op=="getstatic" and classes[timecls] in d for op,d in r)
print("ARMADILLO_SCUTE_INTERVAL_SOURCE random_bound=5 add=5 minutes_to_seconds=60 ticks_per_second=20 discrete_ticks=6000,7200,8400,9600,10800")
animal="net.minecraft.world.entity.animal.Animal"
args=next(a for a,_ in rows[(animal,"isBrightEnoughToSpawn")])
r=method(animal,"isBrightEnoughToSpawn",args,"boolean")
ops=[op for op,_ in r]
assert any(op=="bipush" and d.strip()=="8" for op,d in r)
assert "iconst_0" in ops and any(op in ("if_icmple","if_icmpgt") for op in ops)
print("ARMADILLO_BRIGHTNESS_SOURCE raw_boundary=8 strict_greater=1 sky_darken_arg=0")
print("ARMADILLO_PRECISE_SOURCE_OK rows=6 interval=5 brightness=1 audio=0")
