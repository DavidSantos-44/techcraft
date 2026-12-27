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


for klass,names in [
    ("net.minecraft.world.entity.animal.PolarBear",("finalizeSpawn","getBreedOffspring","createAttributes","getDefaultDimensions")),
    ("net.minecraft.world.entity.animal.goat.Goat",("finalizeSpawn","getBreedOffspring","ageBoundaryReached","dropHorn","removeHorns","addHorns","createAttributes","getDefaultDimensions","getHorn")),
    ("net.minecraft.world.entity.animal.goat.GoatAi",("initMemories",)),
    ("net.minecraft.world.entity.animal.Cow",("getDefaultDimensions","getDefaultEyeHeight"))]:
    for name,args,alias in methods.get(klass,[]):
        if name not in names:continue
        try:rs=exact(klass,name,args,alias)
        except AssertionError:continue
        refs=[];constants=[]
        for op,t in rs:
            if op in ("sipush","bipush"):constants.append(op+":"+t.strip())
            if op.startswith(("iconst_","fconst_","dconst_")):constants.append(op)
            if op.startswith("ldc") and re.search(r"// (int|double|float|long) ",t):constants.append(t.strip().split("//")[-1].strip())
            if op in ("getstatic","getfield","putfield"):
                m=re.search(r"// Field (?:([\w/$]+)\.)?(\w+):",t)
                if m:
                    owner=rev.get(m.group(1),klass) if m.group(1) else klass;refs.extend(owner.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(owner,[]) if o==m.group(2))
        print("BEAR_GOAT_EGG_FACT",klass.rsplit(".",1)[-1],name,args,json.dumps({"calls":calls_exact(rs,klass),"constants":constants,"fields":refs,"predicate_ops":[op for op,t in rs if op.startswith("if")]}))
etype="net.minecraft.world.entity.EntityType";builder=etype+"$Builder";aliases={o:n for _,n,o in fields[etype] if n in ("POLAR_BEAR","GOAT","MOOSHROOM","COW")}
builder_fields={o:(n,a) for n,a,o in methods[builder] if n in ("sized","eyeHeight")}
window=[];found={}
def number(op,t):
    if op.startswith("fconst_"):return float(op.removeprefix("fconst_"))
    a=re.search(r"// float (-?[0-9.]+)f$",t.strip());return float(a.group(1)) if a else None
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[etype]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-70:]
    if op!="putstatic":continue
    a=re.search(r"// Field (\w+):",t)
    if a and a.group(1) in aliases:
        name=aliases[a.group(1)];val={}
        for i,(op,t) in enumerate(window):
            if not op.startswith("invoke"):continue
            m=re.search(r"// Method "+re.escape(classes[builder].replace(".","/"))+r"\.(\w+):",t)
            if m and m.group(1) in builder_fields:
                n,args=builder_fields[m.group(1)];length=len(args.split(","));val[n]=[number(*window[j]) for j in range(i-length,i)]
        found[name]=val
    window=[]
assert len(found)==4,found
print("BEAR_GOAT_EGG_DIMENSIONS",json.dumps(found,sort_keys=True))
print("BEAR_GOAT_EGG_SOURCE_OK no_media=1")
