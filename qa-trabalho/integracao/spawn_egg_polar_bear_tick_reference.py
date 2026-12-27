"""Source factual tags and reason predicates; no assets or copied implementation."""
import hashlib,json,re,subprocess,sys,zipfile
from pathlib import Path
inner,mapping=map(Path,sys.argv[1:3]);raw=mapping.read_bytes()
assert hashlib.sha1(raw).hexdigest()=="03f8985492bda0afc0898465341eb0acef35f570"
with zipfile.ZipFile(inner) as z:
    assert not any(n.lower().endswith((".ogg",".mp3",".wav",".mid",".midi",".flac",".opus")) for n in z.namelist())
    for name in ("animals_spawnable_on","rabbits_spawnable_on"):
        print("SPAWN_EGG_GROUND_TAG",name,json.dumps(json.loads(z.read("data/minecraft/tags/block/"+name+".json"))["values"]))
classes={};fields={};methods={};active=None
for line in raw.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):
        a=re.match(r"(.+) -> (.+):$",line);active=a.group(1) if a else None
        if a:classes[active]=a.group(2)
    elif active:
        a=re.match(r"    ([\w.$<>\[\]]+) ([\w$]+) -> (\w+)$",line)
        if a:fields.setdefault(active,[]).append(a.groups())
        a=re.search(r"\b([\w$]+)\(([^)]*)\).* -> (\w+)$",line)
        if a:methods.setdefault(active,[]).append(a.groups())
rev={v.replace(".","/"):k for k,v in classes.items()}
ocelot="net.minecraft.world.entity.animal.Ocelot"
def desc(a):
    if a.endswith("[]"):return "["+desc(a[:-2])
    p={"long":"J","int":"I","boolean":"Z","double":"D","float":"F","byte":"B","short":"S","char":"C","void":"V"}
    return p[a] if a in p else "L"+classes.get(a,a).replace(".","/")+";"
def exact(c,n,args,selected_alias=None):
    entries=[o for name,a,o in methods[c] if name==n and a==args and (selected_alias is None or o==selected_alias)];assert len(entries)==1,(c,n,args,entries)
    alias=entries[0];prefix="("+"".join(desc(a) for a in args.split(",") if a)+")"
    body=subprocess.run(["javap","-p","-c","-s","-classpath",str(inner),classes[c]],check=True,capture_output=True,text=True).stdout
    pending=False;active=False;out=[]
    for line in body.splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            if active:break
            pending=bool(re.search(r"\b"+re.escape(alias)+r"\(",line))
        elif pending and line.strip().startswith("descriptor:"):
            active=line.strip().split(" ",1)[1].startswith(prefix);pending=False
        elif active:
            a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
            if a:out.append(a.groups())
    assert out,(c,n,args)
    return out


klass="net.minecraft.world.entity.MobSpawnType"
for n in ("ignoresLightRequirements","isSpawner"):
    for name,args,alias in methods[klass]:
        if name!=n:continue
        rs=exact(klass,name,args,alias)
        refs=[];ops=[]
        for op,t in rs:
            if op=="getstatic":
                m=re.search(r"// Field (\w+):",t)
                if m:refs.extend(n for _,n,o in fields[klass] if o==m.group(1))
            if op.startswith(("if","iconst_")) or op in ("ireturn",):ops.append(op)
        print("SPAWN_EGG_REASON_FACT",n,json.dumps({"constant_references":refs,"predicate_ops":ops}))
print("SPAWN_EGG_REASON_OK no_media=1")
def calls_exact(rs,owner):
    found=[]
    for op,v in rs:
        if not op.startswith("invoke"):continue
        a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):(\([^)]*\).+)$",v.strip())
        if not a:continue
        c=rev.get(a.group(1),owner) if a.group(1) else owner
        names=[(c,n,args) for n,args,o in methods.get(c,[]) if o==a.group(2) and a.group(3).startswith("("+ "".join(desc(x) for x in args.split(",") if x)+")")]
        found.extend(names)
    return found



etype="net.minecraft.world.entity.EntityType";builder=etype+"$Builder";sized=next(o for n,a,o in methods[builder] if n=="sized" and a=="float,float");aliases={o:n for _,n,o in fields[etype] if n in ("POLAR_BEAR","GOAT","MOOSHROOM","COW")}
window=[];found={}
def number(op,t):
    if op.startswith("fconst_"):return float(op.removeprefix("fconst_"))
    a=re.search(r"// float (-?[0-9.]+)f$",t.strip());return float(a.group(1)) if a else None
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[etype]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-80:]
    if op!="putstatic":continue
    a=re.search(r"// Field (\w+):",t)
    if a and a.group(1) in aliases:
        ii=[i for i,(op,t) in enumerate(window) if op.startswith("invoke") and re.search(r"// Method "+re.escape(classes[builder].replace(".","/"))+r"\."+re.escape(sized)+r":\(FF\)",t)]
        assert ii
        i=ii[-1];found[aliases[a.group(1)]]=[number(*window[i-2]),number(*window[i-1])]
    window=[]
assert len(found)==4,found
assert all(all(v is not None for v in a) for a in found.values()),found
print("GOAT_BEAR_EXACT_BODY_DIM",json.dumps(found,sort_keys=True))
ai="net.minecraft.world.entity.animal.goat.GoatAi";aliases={o:n for _,n,o in fields[ai] if n in ("TIME_BETWEEN_LONG_JUMPS","TIME_BETWEEN_RAMS","TIME_BETWEEN_RAMS_SCREAMER")}
window=[];ranges={}
def integer(op,t):
    if op.startswith("iconst_"):return -1 if op=="iconst_m1" else int(op.removeprefix("iconst_"))
    if op in ("bipush","sipush"):return int(t.strip().split()[0])
    if op.startswith("ldc"):
        a=re.search(r"// int (-?\d+)",t);return int(a.group(1)) if a else None
    return None
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[ai]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-20:]
    if op!="putstatic":continue
    a=re.search(r"// Field (\w+):",t)
    if a and a.group(1) in aliases:
        ns=[integer(*v) for v in window[:-1] if integer(*v) is not None];assert len(ns)>=2
        ranges[aliases[a.group(1)]]=ns[-2:]
    window=[]
assert "TIME_BETWEEN_LONG_JUMPS" in ranges and "TIME_BETWEEN_RAMS" in ranges,ranges
print("GOAT_EGG_MEMORY_RANGES",json.dumps(ranges,sort_keys=True))
print("GOAT_BEAR_MEMORY_SOURCE_OK no_media=1")

# Standing hitbox and ageable scaling metadata: record only accessed
# properties, math operators and numerical constants (no method bodies).
polar="net.minecraft.world.entity.animal.PolarBear"
age="net.minecraft.world.entity.AgeableMob"
def summarized(owner,name,args,alias):
    rows=exact(owner,name,args,alias)
    refs=[]
    for op,t in rows:
        if op not in ("getfield","putfield","getstatic","putstatic"):continue
        v=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
        if v:
            c=rev.get(v.group(1),owner) if v.group(1) else owner
            refs.extend((op,c,n) for _,n,o in fields.get(c,[]) if o==v.group(2))
    constants=[(op,number(op,t) if number(op,t) is not None else integer(op,t)) for op,t in rows if number(op,t) is not None or integer(op,t) is not None]
    arithmetic=[op for op,t in rows if op in ("fadd","fsub","fdiv","fmul","iadd","isub","idiv","imul","i2f","f2i")]
    print("POLAR_BEAR_TICK_FACT",owner,name,args,json.dumps({"references":refs,"constants":constants,"arithmetic":arithmetic,"called":calls_exact(rows,owner)},sort_keys=True))
    return rows
for c in (polar,age):
    assert c in classes,c
    names={"tick","getDefaultDimensions","getDimensions","getStandingAnimationScale","isStanding","setStanding","ageBoundaryReached","getAge","setAge","getAgeScale"}
    selected=[(n,a,o) for n,a,o in methods.get(c,[]) if n in names]
    print("POLAR_BEAR_MEMBER_FACTS",c,json.dumps([(n,a) for n,a,o in selected]))
    for n,a,o in selected:
        if n in {"getAge","setAge","tick"} and c==age:continue
        summarized(c,n,a,o)
assert any(n=="tick" for n,a,o in methods[polar])
assert any(n=="getDefaultDimensions" for n,a,o in methods[polar])
print("POLAR_BEAR_TICK_SOURCE_OK no_media=1")

# Ageable scale and default eye-height metadata (not client assets).
for c in ("net.minecraft.world.entity.AgeableMob","net.minecraft.world.entity.LivingEntity","net.minecraft.world.entity.Entity","net.minecraft.world.entity.EntityDimensions","net.minecraft.world.entity.EntityType$Builder","net.minecraft.world.entity.animal.PolarBear"):
    names={"getScale","getAgeScale","getDefaultDimensions","getDimensions","getEyeHeight","scale","fixed","scalable","eyeHeight","sized","getBaseScale"}
    entries=[(n,a,o) for n,a,o in methods.get(c,[]) if n in names]
    print("POLAR_BEAR_SCALE_MEMBER_FACTS",c,json.dumps([(n,a) for n,a,o in entries]))
    for n,a,o in entries:
        if n not in {"scale","fixed","scalable","getScale","getAgeScale","getBaseScale","getDefaultDimensions","getDimensions","eyeHeight","sized"}:continue
        try: summarized(c,n,a,o)
        except AssertionError: print("POLAR_BEAR_SCALE_UNRESOLVED",c,n,a)
print("POLAR_BEAR_SCALE_SOURCE_OK no_media=1")
