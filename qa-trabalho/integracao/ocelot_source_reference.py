"""Ocelot Java 1.21.1 factual data; no media, no source reproduction."""
import hashlib,json,re,subprocess,sys,zipfile
from pathlib import Path
inner,mapping=map(Path,sys.argv[1:3]);raw=mapping.read_bytes()
assert hashlib.sha1(raw).hexdigest()=="03f8985492bda0afc0898465341eb0acef35f570"
with zipfile.ZipFile(inner) as z:
    assert not any(n.lower().endswith((".ogg",".mp3",".wav",".mid",".midi",".flac",".opus")) for n in z.namelist())
    hits=[]
    for n in sorted(z.namelist()):
        if not(n.startswith("data/minecraft/worldgen/biome/") and n.endswith(".json")):continue
        data=json.loads(z.read(n))
        for cat,rows in data["spawners"].items():
            total=sum(row["weight"] for row in rows);start=0
            for row in rows:
                if row["type"]=="minecraft:ocelot":
                    hits.append((n.rsplit("/",1)[-1][:-5],cat,total,start,start+row["weight"],row["minCount"],row["maxCount"]))
                start+=row["weight"]
    assert hits
    print("OCELOT_SPAWN_FACT",json.dumps(hits,separators=(",",":")))
    for n in sorted(z.namelist()):
        if n.startswith("data/minecraft/tags/item/") and ("ocelot" in n or "cat_food" in n) and n.endswith(".json"):
            d=json.loads(z.read(n));print("OCELOT_FOOD_TAG_FACT",n.rsplit("/",1)[-1],json.dumps(d["values"]))
    loot=json.loads(z.read("data/minecraft/loot_table/entities/ocelot.json"))
    print("OCELOT_LOOT_FACT",len(loot.get("pools",[])))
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
def facts(c,n,args,rs):
    calls=set();fs=set();nums=set();new=set();branch=set()
    for op,t in rs:
        if op.startswith("invoke"):
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                calls.update(owner.rsplit(".",1)[-1]+"."+k for k,_,o in methods.get(owner,[]) if o==a.group(2))
        if op in ("getfield","getstatic","putfield","putstatic"):
            a=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                fs.update(owner.rsplit(".",1)[-1]+"."+k for _,k,o in fields.get(owner,[]) if o==a.group(2))
        if op=="new":
            a=re.search(r"// class ([\w/$]+)",t)
            if a and a.group(1) in rev:new.add(rev[a.group(1)].rsplit(".",1)[-1])
        if op in ("bipush","sipush"):nums.add(t.strip())
        if op.startswith("ldc"):
            a=re.search(r"// (?:float|double|int|long) (-?[0-9.]+[dfl]?)$",t.strip())
            if a:nums.add(a.group(1))
        if op.startswith("if"):branch.add(op)
    keep=lambda v:any(z in v.lower() for z in ("trust","tame","food","tempt","avoid","distance","random","spawn","breed","age","grass","leaf","leaves","liquid","sea","target","goal","consume","shrink","player","navigation","sound","hurt"))
    print("OCELOT_SOURCE_METHOD",c.rsplit(".",1)[-1],n,"numbers="+",".join(sorted(nums)),"calls="+",".join(sorted(x for x in calls if keep(x))),"fields="+",".join(sorted(x for x in fs if keep(x))),"new="+",".join(sorted(new)),"branches="+",".join(sorted(branch)))
for c in [ocelot,ocelot+"$OcelotAvoidEntityGoal",ocelot+"$OcelotTemptGoal"]:
    if c not in classes:continue
    for n,args,alias in methods.get(c,[]):
        if n not in ("mobInteract","isFood","isTrusting","setTrusting","reassessTrustingGoals","registerGoals","checkOcelotSpawnRules","checkSpawnObstruction","getBreedOffspring","canUse","canContinueToUse","canScare","removeWhenFarAway","customServerAiStep","calculateFallDamage"):continue
        rs=exact(c,n,args,alias);facts(c,n,args,rs)
attrs="net.minecraft.world.entity.ai.attributes.Attributes"
rows=exact(ocelot,"createAttributes","")
fmap={o:n for _,n,o in fields[attrs]};values={}
for i,(op,t) in enumerate(rows):
    if op!="getstatic":continue
    a=re.search(r"// Field "+re.escape(classes[attrs].replace(".","/"))+r"\.([\w$]+):",t)
    if not a or a.group(1) not in fmap:continue
    name=fmap[a.group(1)]
    for o,v in rows[i+1:i+4]:
        b=re.search(r"// double (-?[0-9.]+)d",v)
        if b:values[name]=float(b.group(1));break
print("OCELOT_ATTRIBUTE_FACT",json.dumps(values,sort_keys=True))
assert values.get("MAX_HEALTH")==10.
# Actual trust chance bound, not the alias of neighbouring methods.
interact=exact(ocelot,"mobInteract","net.minecraft.world.entity.player.Player,net.minecraft.world.InteractionHand")
random="net.minecraft.util.RandomSource";alias=next(o for n,a,o in methods[random] if n=="nextInt" and a=="int")
assert any(op=="iconst_3" and i+1<len(interact) and interact[i+1][0].startswith("invoke") and re.search(r"\."+re.escape(alias)+r":\(I\)I",interact[i+1][1]) for i,(op,t) in enumerate(interact))
print("OCELOT_SOURCE_FACTS_OK actual_trust_bound3=1 no_media=1")

# Source eligibility uses squared distance nine, a running temptation
# goal (when present), not trusting and fish. Check actual mapped calls.
def ref(rs,c,name):
    aliases={o for n,a,o in methods[c] if n==name}
    owner=classes[c].replace(".","/")
    return any(op.startswith("invoke") and any(re.search(r"// (?:InterfaceMethod|Method) (?:"+re.escape(owner)+r"\.)?"+re.escape(o)+r":",t) for o in aliases) for op,t in rs)
assert ref(interact,ocelot,"isTrusting") and ref(interact,ocelot,"setTrusting") and ref(interact,ocelot,"isFood")
assert any(re.search(r"// double 9\.0d$",t.strip()) for op,t in interact)
print("OCELOT_TRUST_ELIGIBILITY_FACT strict_squared9=1 actual_trust_method=1 food_method=1")

# Registry builder exact body size and actual natural spawn random gate.
etype="net.minecraft.world.entity.EntityType";builder=etype+"$Builder"
alias=next(o for _,n,o in fields[etype] if n=="OCELOT")
window=[];rs=[]
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[etype]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-55:]
    if op=="putstatic" and re.search(r"// Field "+re.escape(alias)+r":",t):rs=window.copy();break
    if op=="putstatic":window=[]
assert rs and any("// String ocelot" in t for _,t in rs)
sized=next(o for n,a,o in methods[builder] if n=="sized" and a=="float,float")
i=next(i for i,(op,t) in reversed(list(enumerate(rs))) if op.startswith("invoke") and re.search(r"// Method "+re.escape(classes[builder].replace(".","/"))+r"\."+re.escape(sized)+r":\(FF\)",t))
def number(op,t):
    if op.startswith("fconst_"):return float(op.removeprefix("fconst_"))
    a=re.search(r"// float (-?[0-9.]+)f$",t.strip());return float(a.group(1)) if a else None
width=number(*rs[i-2]);height=number(*rs[i-1]);assert width is not None and height is not None
print("OCELOT_ENTITY_SIZE_FACT",width,height)
spawn_args=next(a for n,a,_ in methods[ocelot] if n=="checkOcelotSpawnRules")
sp=exact(ocelot,"checkOcelotSpawnRules",spawn_args)
assert any(op=="iconst_3" and i+1<len(sp) and sp[i+1][0].startswith("invoke") and re.search(r"\."+re.escape(next(o for n,a,o in methods[random] if n=="nextInt" and a=="int"))+r":\(I\)I",sp[i+1][1]) for i,(op,t) in enumerate(sp))
for i,(op,t) in enumerate(sp):
    if op in ("ifeq","ifne"):
        print("OCELOT_SPAWN_RANDOM_POLARITY_FACT",op,"fallthrough="+sp[i+1][0])
# For actual trust conditional, inherited TemptGoal.isRunning is a
# separate mapped goal method. Confirm non-null goal and squared range.
goal="net.minecraft.world.entity.ai.goal.Goal"
tempt="net.minecraft.world.entity.ai.goal.TemptGoal"
print("OCELOT_TEMPTATION_FACT goal_field="+str(any("temptGoal" in name for _,name,_ in fields[ocelot])),"running_method="+str(ref(interact,tempt,"isRunning") if any(n=="isRunning" for n,_,_ in methods.get(tempt,[])) else ref(interact,goal,"isRunning")))
print("OCELOT_BODY_SPAWN_SOURCE_OK media=0")

# Factual save contract and actual counter used by the despawn predicate.
# Emit only mapped symbols and data key names, not instruction listings.
def member_fact(rs,c):
    result={"calls":set(),"fields":set(),"keys":set()}
    for op,v in rs:
        if op.startswith("invoke"):
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",v)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                for x in [owner,"net.minecraft.world.entity.Entity","net.minecraft.world.entity.Mob","net.minecraft.world.entity.LivingEntity","net.minecraft.world.entity.ai.goal.TemptGoal","net.minecraft.world.entity.ai.goal.Goal"]:
                    result["calls"].update(x.rsplit(".",1)[-1]+"."+n for n,args,o in methods.get(x,[]) if o==a.group(2) and v.strip().split(":")[-1].startswith("("+ "".join(desc(a) for a in args.split(",") if a)+")"))
        if op in ("getfield","getstatic","putfield","putstatic"):
            a=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",v)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                for x in [owner,"net.minecraft.world.entity.Entity","net.minecraft.world.entity.Mob","net.minecraft.world.entity.LivingEntity"]:
                    result["fields"].update(x.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(x,[]) if o==a.group(2))
        if op.startswith("ldc") and "// String " in v:result["keys"].add(v.split("// String ",1)[1].strip())
    return {k:sorted(v) for k,v in result.items()}
for n,args,_ in methods[ocelot]:
    if n not in ("addAdditionalSaveData","readAdditionalSaveData","removeWhenFarAway","checkSpawnObstruction","mobInteract"):continue
    found=member_fact(exact(ocelot,n,args),ocelot)
    print("OCELOT_LIFECYCLE_SOURCE_FACT",n,json.dumps(found,sort_keys=True))
    if n in ("addAdditionalSaveData","readAdditionalSaveData"):assert "Trusting" in found["keys"]
print("OCELOT_LIFECYCLE_SOURCE_OK no_media=1")

# Temptation and avoidance goal facts. No pathfinder source copied.
for c in ["net.minecraft.world.entity.ai.goal.TemptGoal","net.minecraft.world.entity.ai.goal.AvoidEntityGoal",ocelot+"$OcelotTemptGoal",ocelot+"$OcelotAvoidEntityGoal"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("<init>","canUse","canContinueToUse","start","stop","tick","isRunning","canScare"):continue
        rs=exact(c,n,args,alias)
        members=member_fact(rs,c)
        constants=set()
        for op,v in rs:
            if op in ("bipush","sipush"):constants.add(v.strip())
            if op.startswith("ldc"):
                a=re.search(r"// (?:float|double|int|long) (-?[0-9.]+[dfl]?)$",v.strip())
                if a:constants.add(a.group(1))
        relevant=lambda k:any(s in k.lower() for s in ("distance","running","calm","scare","tempt","food","cooldown","target","navigation","move","stop","start","rot","xyz","player","delay","look","speed"))
        print("OCELOT_GOAL_FACT",c.rsplit(".",1)[-1],n,"constants="+",".join(sorted(constants)),json.dumps({k:[x for x in v if relevant(x)] for k,v in members.items()},sort_keys=True))
print("OCELOT_GOAL_SOURCE_OK no_media=1")

# Goal clock and strict comparison boundary provenance. Facts only.
for c,n,args in [("net.minecraft.world.entity.ai.goal.Goal","reducedTickDelay","int"),("net.minecraft.world.entity.ai.goal.Goal","adjustedTickDelay","int"),("net.minecraft.world.entity.ai.goal.TemptGoal","canContinueToUse",""),("net.minecraft.world.entity.ai.goal.TemptGoal","tick",""),("net.minecraft.world.entity.ai.goal.AvoidEntityGoal","tick","")]:
    if not any(k==n and a==args for k,a,_ in methods.get(c,[])):continue
    rs=exact(c,n,args)
    facts=member_fact(rs,c)
    comparisons=[]
    for i,(op,v) in enumerate(rs):
        if op in ("dcmpl","dcmpg","fcmpl","fcmpg") and i+1<len(rs):
            number=next((q.strip().split("// ",1)[-1] for p,q in reversed(rs[max(0,i-4):i]) if p.startswith("ldc")),None)
            comparisons.append((number,op,rs[i+1][0]))
    print("OCELOT_GOAL_BOUNDARY_FACT",c.rsplit(".",1)[-1],n,json.dumps(comparisons),json.dumps(facts,sort_keys=True))
print("OCELOT_GOAL_BOUNDARY_SOURCE_OK no_media=1")

goal="net.minecraft.world.entity.ai.goal.Goal";mob="net.minecraft.world.entity.Mob";selector="net.minecraft.world.entity.ai.goal.GoalSelector"
for c,n,args in [(goal,"reducedTickDelay","int"),(mob,"serverAiStep",""),(selector,"tick",""),(selector,"tickRunningGoals","boolean")]:
    if not any(k==n and a==args for k,a,_ in methods.get(c,[])):continue
    rs=exact(c,n,args);facts=member_fact(rs,c)
    constants=[op for op,v in rs if op.startswith("iconst_")]
    ops=sorted(set(op for op,v in rs if op in ("irem","iadd","isub","idiv","if_icmple","if_icmpgt","ifeq","ifne")))
    print("OCELOT_GOAL_EVALUATION_CADENCE_FACT",c.rsplit(".",1)[-1],n,json.dumps(constants),json.dumps(ops),json.dumps({k:[x for x in v if any(t in x.lower() for t in ["tick","goal","id","ceil","running","control","selector"])] for k,v in facts.items()},sort_keys=True))
print("OCELOT_GOAL_EVALUATION_CADENCE_OK no_media=1")

# Exact Ocelot spawn registration rather than inheriting cat or parrot.
spawn="net.minecraft.world.entity.SpawnPlacements"
etype="net.minecraft.world.entity.EntityType"
alias=next(o for _,n,o in fields[etype] if n=="OCELOT")
ops=[]
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[spawn]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if a:ops.append(a.groups())
start=next(i for i,(op,t) in enumerate(ops) if op=="getstatic" and re.search(r"// Field "+re.escape(classes[etype].replace(".","/"))+r"\."+re.escape(alias)+r":",t))
found=[]
for op,t in ops[start:start+12]:
    if op!="getstatic":continue
    a=re.search(r"// Field ([\w/$]+)\.([\w$]+):",t)
    if a:
        own=rev.get(a.group(1))
        if own:found.extend(own.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(own,[]) if o==a.group(2))
print("OCELOT_SPAWN_PLACEMENT_FACT",",".join(found))
assert any("OCELOT" in x for x in found)
rs=exact(ocelot,"checkSpawnObstruction",next(a for n,a,_ in methods[ocelot] if n=="checkSpawnObstruction"))
print("OCELOT_OBSTRUCTION_FACT",json.dumps(member_fact(rs,ocelot),sort_keys=True),"branches="+",".join(op for op,v in rs if op.startswith("if")))
with zipfile.ZipFile(inner) as z:
    leaves=json.loads(z.read("data/minecraft/tags/block/leaves.json"))
    print("OCELOT_LEAVES_TAG_FACT",json.dumps(leaves["values"]))
print("OCELOT_SPAWN_PLACEMENT_SOURCE_OK no_media=1")

# Generic Animal breeding and AgeableMob lifecycle used by Ocelot; factual
# methods, fields, NBT keys, time constants and branches only.
animal="net.minecraft.world.entity.animal.Animal";ageable="net.minecraft.world.entity.AgeableMob";breed="net.minecraft.world.entity.ai.goal.BreedGoal"
for c,names in [(animal,["mobInteract","setInLove","canFallInLove","canMate","spawnChildFromBreeding","finalizeSpawnChildFromBreeding","resetLove","aiStep","addAdditionalSaveData","readAdditionalSaveData"]),(ageable,["ageUp","getAge","setAge","aiStep","addAdditionalSaveData","readAdditionalSaveData"]),(breed,["canUse","canContinueToUse","tick","breed","stop"]),(ocelot,["getBreedOffspring"])]:
    for n,args,alias in methods.get(c,[]):
        if n not in names:continue
        rs=exact(c,n,args,alias);fact=member_fact(rs,c);nums=set();branches=[]
        for i,(op,v) in enumerate(rs):
            if op in ("bipush","sipush"):nums.add(v.strip())
            if op.startswith("ldc"):
                x=re.search(r"// (?:float|double|int|long) (-?[0-9.]+[dfl]?)$",v.strip())
                if x:nums.add(x.group(1))
            if op.startswith("if"):branches.append(op)
        keep=lambda x:any(t in x.lower() for t in ["love","age","baby","breed","food","useplayer","distance","particle","offspring","cooldown","create","addfresh","xp","award","experience","trust"])
        print("OCELOT_BREED_SOURCE_FACT",c.rsplit(".",1)[-1],n,"numbers="+",".join(sorted(nums)),"branches="+",".join(branches),json.dumps({k:([x for x in v if keep(x)] if k!="keys" else v) for k,v in fact.items()},sort_keys=True))
print("OCELOT_BREED_SOURCE_OK no_media=1")

# Resolve growth calculation, child age and actual adjusted courtship
# evaluation, plus trust initialization (not a cat owner field).
for c,names in [(ageable,["getSpeedUpSecondsWhenFeeding","setBaby","ageUp"]),(breed,["canContinueToUse","tick","requiresUpdateEveryTick"]),(ocelot,["getBreedOffspring","defineSynchedData"]),(animal,["mobInteract","finalizeSpawnChildFromBreeding"])]:
    for n,args,alias in methods.get(c,[]):
        if n not in names:continue
        rs=exact(c,n,args,alias);facts=member_fact(rs,c);nums=[];arith=[]
        for op,v in rs:
            if op in ("bipush","sipush"):nums.append(v.strip())
            if op.startswith("ldc"):
                a=re.search(r"// (?:double|float|int|long) (-?[0-9.]+[dfl]?)$",v.strip())
                if a:nums.append(a.group(1))
            if op in ("idiv","imul","fmul","f2i","iadd","isub","ineg","iconst_0","iconst_1","ifge","ifgt","ifne","ifeq"):arith.append(op)
        print("OCELOT_GROWTH_DETAIL_FACT",c.rsplit(".",1)[-1],n,args,"numbers="+",".join(nums),"arith="+",".join(arith),json.dumps(facts,sort_keys=True))
print("OCELOT_GROWTH_DETAIL_SOURCE_OK no_media=1")

# Native baby dimensions and age-boundary timing, factual shape only.
for c in [ocelot,animal,ageable,"net.minecraft.world.entity.Mob","net.minecraft.world.entity.LivingEntity"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("getDefaultDimensions","getDimensions","getAgeScale","ageBoundaryReached"):continue
        rs=exact(c,n,args,alias);numbers=[]
        for op,v in rs:
            if op.startswith("ldc"):
                a=re.search(r"// (?:float|double|int) (-?[0-9.]+[dfl]?)$",v.strip())
                if a:numbers.append(a.group(1))
        print("OCELOT_BABY_DIMENSION_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(numbers),json.dumps(member_fact(rs,c),sort_keys=True))
print("OCELOT_BABY_DIMENSION_SOURCE_OK no_media=1")

# Actual source category accounting after spawn: list category and entity
# type category are deliberately separate for the Ocelot anomaly.
for c in ["net.minecraft.world.level.NaturalSpawner","net.minecraft.world.level.NaturalSpawner$SpawnState","net.minecraft.world.level.LocalMobCapCalculator"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("createState","canSpawnForCategory","canSpawn","afterSpawn","addMob","spawnCategoryForPosition","spawnCategoryForChunk"):continue
        rs=exact(c,n,args,alias);facts=member_fact(rs,c)
        keep=lambda x:any(k in x.lower() for k in ["category","count","mobcap","spawn","chunk","gettype","put","add","biome","weight"])
        print("OCELOT_CROSS_CATEGORY_FACT",c.rsplit(".",1)[-1],n,args,json.dumps({k:[x for x in v if keep(x)] for k,v in facts.items()},sort_keys=True))
print("OCELOT_CROSS_CATEGORY_SOURCE_OK no_media=1")

for c in [ocelot,animal,ageable,"net.minecraft.world.entity.Mob"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("getMaxSpawnClusterSize","isMaxGroupSizeReached"):continue
        rs=exact(c,n,args,alias)
        constants=[op+":"+v.strip() for op,v in rs if op.startswith("iconst_") or op in ("bipush","sipush")]
        print("OCELOT_CLUSTER_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(constants),json.dumps(member_fact(rs,c),sort_keys=True))
print("OCELOT_CLUSTER_SOURCE_OK no_media=1")

# Ocelot registerGoals actual BreedGoal speed and priority. Emit only
# factual constructor constants and call identities.
rs=exact(ocelot,"registerGoals","")
target=classes["net.minecraft.world.entity.ai.goal.BreedGoal"].replace(".","/")
for i,(op,v) in enumerate(rs):
    if op=="new" and re.search(r"// class "+re.escape(target)+r"$",v.strip()):
        before=rs[max(0,i-6):i];after=rs[i:i+14];nums=[]
        for op2,v2 in after:
            if op2.startswith("ldc"):
                m=re.search(r"// (?:double|float|int) (-?[0-9.]+[dfl]?)$",v2.strip())
                if m:nums.append(m.group(1))
            if op2.startswith("dconst_"):nums.append(op2)
            if op2=="invokespecial":break
        print("OCELOT_BREED_GOAL_REGISTRATION_FACT constants="+",".join(nums),"priority="+",".join(op2+":"+v2.strip() for op2,v2 in before if op2.startswith("iconst_") or op2=="bipush"))
print("OCELOT_BREED_GOAL_REGISTRATION_OK no_media=1")
