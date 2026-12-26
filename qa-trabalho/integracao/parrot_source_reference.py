"""Factual parrot Java 1.21.1 metadata; no assets or audio."""
import hashlib,json,re,subprocess,sys,zipfile
from pathlib import Path
inner,mapping=map(Path,sys.argv[1:3])
raw=mapping.read_bytes()
assert hashlib.sha1(raw).hexdigest()=="03f8985492bda0afc0898465341eb0acef35f570"
with zipfile.ZipFile(inner) as z:
    assert not any(n.lower().endswith((".ogg",".mp3",".wav",".mid",".midi",".flac",".opus")) for n in z.namelist())
    hits=0
    for n in sorted(z.namelist()):
        if not(n.startswith("data/minecraft/worldgen/biome/") and n.endswith(".json")):continue
        rows=json.loads(z.read(n))["spawners"].get("creature",[])
        total=sum(row["weight"] for row in rows);before=0
        for row in rows:
            weight=row["weight"]
            if row["type"]=="minecraft:parrot":
                print("PARROT_SPAWN_FACT",n.rsplit("/",1)[-1][:-5],total,before,before+weight,row["minCount"],row["maxCount"]);hits+=1
            before+=weight
    assert hits
    for n in sorted(z.namelist()):
        if n.startswith("data/minecraft/tags/item/") and "parrot" in n and n.endswith(".json"):
            vals=json.loads(z.read(n))["values"];assert all(isinstance(v,str) for v in vals)
            print("PARROT_ITEM_TAG_FACT",n.rsplit("/",1)[-1][:-5],",".join(vals))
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
parrot="net.minecraft.world.entity.animal.Parrot"
shoulder="net.minecraft.world.entity.animal.ShoulderRidingEntity"
goal="net.minecraft.world.entity.ai.goal.LandOnOwnersShoulderGoal"
def dump(c,cmd):
    return subprocess.run(["javap","-p",cmd,"-classpath",str(inner),classes[c]],check=True,capture_output=True,text=True).stdout
for c in [parrot,shoulder,goal]:
    d=dump(c,"-constants")
    for typ,name,obf in fields.get(c,[]):
        a=re.search(r"\b"+re.escape(obf)+r"\s*=\s*(-?[0-9.]+[fFdDlL]?)\s*;",d)
        if a:print("PARROT_CONST",c.rsplit(".",1)[-1],name,a.group(1))
def desc(a):
    if a.endswith("[]"):return "["+desc(a[:-2])
    p={"long":"J","int":"I","boolean":"Z","double":"D","float":"F","byte":"B","short":"S","char":"C"}
    return p[a] if a in p else "L"+classes.get(a,a).replace(".","/")+";"
rev={v.replace(".","/"):k for k,v in classes.items()}
wanted={parrot:{"mobInteract","checkParrotSpawnRules","createAttributes","finalizeSpawn","isFood","canMate","registerGoals","aiStep","setRecordPlayingNearby"},shoulder:{"canSitOnShoulder","setEntityOnShoulder","tick"},goal:{"canUse","canContinueToUse","start","tick"}}
for c,names in wanted.items():
    dumpall=subprocess.run(["javap","-p","-c","-s","-classpath",str(inner),classes[c]],check=True,capture_output=True,text=True).stdout
    for name,args,alias in methods[c]:
        if name not in names:continue
        prefix="("+"".join(desc(a) for a in args.split(",") if a)+")"
        pending=False;active=False;nums=set();calls=set();fs=set()
        for line in dumpall.splitlines():
            if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
                if active:break
                pending=bool(re.search(r"\b"+re.escape(alias)+r"\(",line))
            elif pending and line.strip().startswith("descriptor:"):
                active=line.strip().split(" ",1)[1].startswith(prefix);pending=False
            elif active:
                x=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
                if not x:continue
                op,t=x.groups()
                if op in ("bipush","sipush"):nums.add(t.strip())
                elif op.startswith("ldc") and re.search(r"// (?:int|float|double|long) [-0-9.]+[dfl]?$",t.strip()):nums.add(t.strip().split()[-1])
                elif op.startswith("invoke"):
                    a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
                    if a:
                        owner=rev.get(a.group(1),c) if a.group(1) else c
                        calls.update(owner.rsplit(".",1)[-1]+"."+n for n,_,o in methods.get(owner,[]) if o==a.group(2))
                elif op in ("getfield","getstatic","putfield","putstatic"):
                    a=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
                    if a:
                        owner=rev.get(a.group(1),c) if a.group(1) else c
                        fs.update(owner.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(owner,[]) if o==a.group(2))
        filt=lambda v:any(k in v.lower() for k in ("parrot","tame","random","health","speed","variant","food","poison","hurt","shoulder","sit","light","block","spawn","owner","fly","goal","alive","water","sleep","effect"))
        print("PARROT_METHOD_FACT",c.rsplit(".",1)[-1],name,"numbers="+",".join(sorted(nums)),"calls="+",".join(sorted(v for v in calls if filt(v))),"fields="+",".join(sorted(v for v in fs if filt(v))))
print("PARROT_SOURCE_FACTS_OK audio=0 assets=0")
