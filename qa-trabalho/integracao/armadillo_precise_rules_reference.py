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
timecls="net.minecraft.util.TimeUtil"
# Reflect only the utility constant; no game/world bootstrap, registry,
# or source code is exposed. The exact obfuscated field comes from the
# SHA-verified mappings and is independently checked as 60.
start=next(i for i,l in enumerate(names.decode().splitlines()) if l.startswith(timecls+" -> "))
seconds_field=None
for line in names.decode().splitlines()[start+1:]:
    if line and not line[0].isspace() and not line.startswith("#"):break
    m=re.search(r"\bint SECONDS_PER_MINUTE -> (\w+)$",line)
    if m: seconds_field=m.group(1);break
assert seconds_field
helper=inner.parent/"TimeConstant.java"
helper.write_text("""class TimeConstant {
 public static void main(String[] a) throws Exception {
  var f=Class.forName(a[0]).getDeclaredField(a[1]); f.setAccessible(true);
  System.out.println(f.getInt(null));
 }
}
""",encoding="utf-8")
seconds=int(subprocess.run(["java","--class-path",str(inner),str(helper),classes[timecls],seconds_field],check=True,capture_output=True,text=True).stdout.strip())
assert seconds==60
# Interpret only the integer interval expression. No raw instructions
# are logged. A single bounded draw and interval result are mandatory.
stack=[]; bounds=[]; value=None
for op,d in r:
    if op=="aload_0":stack.append("self")
    elif op=="getfield":
        assert stack.pop()=="self";stack.append("random")
    elif op.startswith("iconst_"):
        n=int(op.removeprefix("iconst_").replace("m","-"));stack.append((n,n))
    elif op in ("bipush","sipush"):
        n=int(d.strip());stack.append((n,n))
    elif op=="getstatic":
        assert classes[timecls] in d and seconds_field in d
        stack.append((seconds,seconds))
    elif op in ("iadd","imul"):
        b0,b1=stack.pop();a0,a1=stack.pop()
        stack.append((a0+b0,a1+b1) if op=="iadd" else (a0*b0,a1*b1))
    elif op=="invokevirtual" and ":()" in d:
        assert stack.pop()=="self";stack.append("random")
    elif op=="invokeinterface" and ":(I)I" in d:
        lo,hi=stack.pop();assert lo==hi and lo>0
        assert stack.pop()=="random"
        bounds.append(lo);stack.append((0,lo-1))
    elif op=="ireturn":
        value=stack.pop();assert not stack
    else: raise AssertionError("unexpected arithmetic operation: "+op)
assert len(bounds)==1 and value is not None
print(f"ARMADILLO_SCUTE_INTERVAL_SOURCE random_bound={bounds[0]} minimum_ticks={value[0]} maximum_ticks={value[1]} seconds_per_minute={seconds}")
assert bounds==[6000] and value==(6000,11999)
animal="net.minecraft.world.entity.animal.Animal"
args=next(a for a,_ in rows[(animal,"isBrightEnoughToSpawn")])
r=method(animal,"isBrightEnoughToSpawn",args,"boolean")
ops=[op for op,_ in r]
assert any(op=="bipush" and d.strip()=="8" for op,d in r)
assert "iconst_0" in ops and any(op in ("if_icmple","if_icmpgt") for op in ops)
print("ARMADILLO_BRIGHTNESS_SOURCE raw_boundary=8 strict_greater=1 sky_darken_arg=0")
print("ARMADILLO_PRECISE_SOURCE_OK rows=6 interval=6000 brightness=1 audio=0")
