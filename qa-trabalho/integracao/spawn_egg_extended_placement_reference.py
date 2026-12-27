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
        if line.startswith("  ") and not line.startswith("    ") and ("(" in line or line.strip()=="static {};") and line.rstrip().endswith(";"):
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

# Factual native animal placement tags, method references and constants.
# No decompiled bodies or assets are retained.
with zipfile.ZipFile(inner) as z:
    for n in z.namelist():
        if (n.startswith("data/minecraft/tags/block/") or n.startswith("data/minecraft/tags/worldgen/biome/")) and any(k in n for k in ("goats_spawnable","polar_bears_spawn","mooshrooms_spawn","mushroom_cows_spawn")):
            print("EXTENDED_EGG_PLACEMENT_TAG",n,json.dumps(json.loads(z.read(n))["values"]))
objects=["net.minecraft.world.entity.animal.Animal","net.minecraft.world.entity.animal.PolarBear","net.minecraft.world.entity.animal.MushroomCow","net.minecraft.world.entity.animal.goat.Goat"]
for c in objects:
    assert c in classes,c
    selected=[(n,a,o) for n,a,o in methods.get(c,[]) if n in ("checkAnimalSpawnRules","checkPolarBearSpawnRules","checkMushroomSpawnRules","checkGoatSpawnRules","checkSpawnRules","checkSpawnObstruction","isBrightEnoughToSpawn")]
    print("EXTENDED_EGG_PLACEMENT_MEMBERS",c,json.dumps([(n,a) for n,a,o in selected]))
    for n,a,o in selected:
        try:r=exact(c,n,a,o)
        except AssertionError:continue
        refs=[]
        for op,t in r:
            if op!="getstatic":continue
            v=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
            if v:
                owner=rev.get(v.group(1),c) if v.group(1) else c
                refs.extend((owner,k) for _,k,x in fields.get(owner,[]) if x==v.group(2))
        ns=[integer(op,t) for op,t in r if integer(op,t) is not None]
        print("EXTENDED_EGG_PLACEMENT_FACT",c,n,a,json.dumps({"refs":refs,"called":calls_exact(r,c),"integer_facts":ns,"predicate_ops":[op for op,t in r if op.startswith("if") or op=="ireturn"]},sort_keys=True))
print("EXTENDED_EGG_PLACEMENT_SOURCE_OK no_media=1")

# javap may use a subclass methodref for inherited static methods.
# Resolve those references along the known animal hierarchy and print
# only verified method names and descriptors, not implementation.
animal="net.minecraft.world.entity.animal.Animal"
cow="net.minecraft.world.entity.animal.Cow"
for c in ("net.minecraft.world.entity.animal.PolarBear","net.minecraft.world.entity.animal.MushroomCow","net.minecraft.world.entity.animal.goat.Goat"):
    for n,a,o in methods[c]:
        if n not in ("checkPolarBearSpawnRules","checkMushroomSpawnRules","checkGoatSpawnRules"):continue
        r=exact(c,n,a,o);found=[]
        for op,t in r:
            if not op.startswith("invoke"):continue
            v=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):(\([^)]*\).+)$",t.strip())
            if not v:continue
            owner=rev.get(v.group(1),c) if v.group(1) else c
            for k in (owner,cow,animal):
                if k!=owner and owner not in (c,cow,animal):continue
                for name,args,o in methods.get(k,[]):
                    if o==v.group(2) and v.group(3).startswith("("+"".join(desc(x) for x in args.split(",") if x)+")"):
                        found.append((k,name,args))
        print("EXTENDED_EGG_RESOLVED_PLACEMENT",c,n,json.dumps(list(dict.fromkeys(found))))
print("EXTENDED_EGG_RESOLVED_SOURCE_OK no_media=1")
