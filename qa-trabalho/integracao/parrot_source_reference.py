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

# Source intervals and eligibility tags, only factual numeric summaries.
with zipfile.ZipFile(inner) as z:
    def blocktag(name,active=()):
        assert name not in active
        d=json.loads(z.read(f"data/minecraft/tags/block/{name}.json"))
        out=set()
        for val in d["values"]:
            if isinstance(val,dict):assert val.get("required",True);val=val["id"]
            if val.startswith("#minecraft:"):out.update(blocktag(val.removeprefix("#minecraft:"),active+(name,)))
            else:assert val.startswith("minecraft:");out.add(val.removeprefix("minecraft:"))
        return out
    blocks=blocktag("parrots_spawnable_on")
    print("PARROT_SPAWN_BLOCK_TAG_FACT",len(blocks),",".join(sorted(blocks)))
    loot=json.loads(z.read("data/minecraft/loot_table/entities/parrot.json"))
    feather=[e for pool in loot["pools"] for e in pool["entries"] if e.get("name")=="minecraft:feather"]
    assert len(feather)==1
    for fn in feather[0].get("functions",[]):
        if fn["function"]=="minecraft:set_count":
            count=fn["count"];print("PARROT_FEATHER_COUNT_FACT",count["min"],count["max"])
        if "looting" in fn.get("function","") or "enchanted" in fn.get("function",""):
            count=fn["count"];print("PARROT_FEATHER_ENCHANT_FACT",count)
variant=parrot+"$Variant"
print("PARROT_VARIANT_FIELDS_FACT",",".join(n for typ,n,_ in fields[variant] if typ==variant and not n.startswith("$")))
# Identify actual source body by erased descriptor.
def exact(c,n,predicate=lambda a:True):
    entries=[(a,o) for name,a,o in methods[c] if name==n and predicate(a)]
    assert len(entries)==1,(n,entries)
    args,alias=entries[0];prefix="("+"".join(desc(a) for a in args.split(",") if a)+")"
    dumpall=subprocess.run(["javap","-p","-c","-s","-classpath",str(inner),classes[c]],check=True,capture_output=True,text=True).stdout
    pending=False;active=False;out=[]
    for line in dumpall.splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            if active:break
            pending=bool(re.search(r"\b"+re.escape(alias)+r"\(",line))
        elif pending and line.strip().startswith("descriptor:"):
            active=line.strip().split(" ",1)[1].startswith(prefix);pending=False
        elif active:
            a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
            if a:out.append(a.groups())
    assert out
    return out
def field(rs,c,n):
    alias=next(o for _,name,o in fields[c] if name==n);owner=classes[c].replace(".","/")
    return any(op in ("getfield","getstatic","putfield","putstatic") and re.search(r"// Field (?:"+re.escape(owner)+r"\.)?"+re.escape(alias)+r":",v) for op,v in rs)
def call(rs,c,n,override=()):
    aliases={o for name,a,o in methods.get(c,[]) if name==n}
    owners=[classes[x].replace(".","/") for x in (c,*override) if x in classes]
    return any(op.startswith("invoke") and any(re.search(r"// (?:InterfaceMethod|Method) (?:(?:"+"|".join(map(re.escape,owners))+r")\.)?"+re.escape(o)+r":",v) for o in aliases) for op,v in rs)
rs=exact(parrot,"mobInteract")
assert field(rs,"net.minecraft.tags.ItemTags","PARROT_FOOD") and field(rs,"net.minecraft.tags.ItemTags","PARROT_POISONOUS_FOOD")
random="net.minecraft.util.RandomSource"
next_alias=next(o for n,a,o in methods[random] if n=="nextInt" and a=="int")
assert any(op=="bipush" and v.strip()=="10" and i+1<len(rs) and rs[i+1][0].startswith("invoke") and re.search(r"\."+re.escape(next_alias)+r":\(I\)I",rs[i+1][1]) for i,(op,v) in enumerate(rs))
assert any(op=="sipush" and v.strip()=="900" for op,v in rs)
print("PARROT_INTERACTION_EXACT_OK food_tag=1 poison_tag=1 bound10=1 poison900=1")
# Exact attribute field/constant association in builder call sequence.
rs=exact(parrot,"createAttributes")
attrs="net.minecraft.world.entity.ai.attributes.Attributes"
fmap={o:n for _,n,o in fields[attrs]};facts={}
for i,(op,v) in enumerate(rs):
    if op!="getstatic":continue
    a=re.search(r"// Field "+re.escape(classes[attrs].replace(".","/"))+r"\.([\w$]+):",v)
    if not a or a.group(1) not in fmap:continue
    for o,t in rs[i+1:i+4]:
        a=re.search(r"// double (-?[0-9.]+)d",t)
        if a:facts[fmap[re.search(r"\.([\w$]+):",v).group(1)]]=float(a.group(1));break
print("PARROT_ATTRIBUTE_FACT",json.dumps(facts,sort_keys=True,separators=(",",":")))
assert facts.get("MAX_HEALTH")==6.0
print("PARROT_EXACT_FACTS_OK audio=0 assets=0")

# Check specific gameplay branches rather than broad semantic call-name
# summaries. No sound is accessed; sound references are not printed.
stack="net.minecraft.world.item.ItemStack"
mob_effects="net.minecraft.world.effect.MobEffects"
player="net.minecraft.world.entity.player.Player"
entity="net.minecraft.world.entity.Entity"
tameable="net.minecraft.world.entity.TamableAnimal"
rs=exact(parrot,"mobInteract")
assert field(rs,mob_effects,"POISON")
# The item consumption helper takes the actor (creative exemption).
assert call(rs,stack,"consume") or call(rs,stack,"shrink")
assert any(re.search(r"// float 3\.4028235E38f",v) for op,v in rs)
assert call(rs,player,"isCreative")
assert call(rs,entity,"isInvulnerable",(parrot,tameable)) or call(rs,entity,"isInvulnerableTo",(parrot,tameable))
assert call(rs,tameable,"tame",(parrot,))
assert call(rs,tameable,"setOrderedToSit",(parrot,))
for name in ("isFood","canMate"):
    ret=exact(parrot,name)
    assert len(ret)==2 and ret[0][0]=="iconst_0" and ret[1][0]=="ireturn",name
cool=exact(shoulder,"canSitOnShoulder")
assert any(op=="bipush" and v.strip()=="100" for op,v in cool)
assert any(op in ("if_icmple","if_icmpgt") for op,_ in cool)
# Return polarity determined from the actual branch and the constants
# at its two successor paths; do not infer >= from the numeric constant.
body_c=[op for op,_ in cool]
idx=next(i for i,op in enumerate(body_c) if op in ("if_icmple","if_icmpgt"))
assert body_c[idx+1] in ("iconst_0","iconst_1")
assert ((body_c[idx]=="if_icmple" and body_c[idx+1]=="iconst_1") or (body_c[idx]=="if_icmpgt" and body_c[idx+1]=="iconst_0"))
print("PARROT_BRANCH_FACTS_OK tame10=1 no_breed=1 cookie_poison900=1 lethal_request=1 creative_or_not_invulnerable_call=1 shoulder_strict_gt100=1 owner_sit_call=1")

# Entity registry builder source facts for the actual parrot body.
etype="net.minecraft.world.entity.EntityType"
builder=etype+"$Builder"
parrot_field=next(o for _,n,o in fields[etype] if n=="PARROT")
rs=[];window=[]
for line in dump(etype,"-c").splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-55:]
    if op=="putstatic" and re.search(r"// Field "+re.escape(parrot_field)+r":",t):
        rs=window.copy();break
    if op=="putstatic":window=[]
assert rs and any("// String parrot" in t for _,t in rs)
sized=next(o for n,a,o in methods[builder] if n=="sized" and a=="float,float")
sized_index=next(i for i,(op,t) in reversed(list(enumerate(rs))) if op.startswith("invoke") and re.search(r"// Method "+re.escape(classes[builder].replace(".","/"))+r"\."+re.escape(sized)+r":\(FF\)",t))
def number(op,t):
    if op.startswith("fconst_"):return float(op.removeprefix("fconst_"))
    a=re.search(r"// float (-?[0-9.]+)f$",t.strip())
    return float(a.group(1)) if a else None
width=number(*rs[sized_index-2]);height=number(*rs[sized_index-1])
assert width is not None and height is not None
print("PARROT_ENTITY_SIZE_FACT width",width,"height",height)
assert width==0.5 and abs(height-0.9)<1e-5
print("PARROT_BODY_FACTS_OK audio=0 assets=0")

# Actual shoulder entry calls. Confirm source gate types and physical
# overlap; player dismount event details remain a separate behavioral slice.
can=exact(goal,"canUse")
assert field(can,"net.minecraft.world.entity.player.Abilities","flying")
assert call(can,shoulder,"canSitOnShoulder")
assert call(can,tameable,"isOrderedToSit",(shoulder,))
assert call(can,entity,"isInWater",(player,"net.minecraft.server.level.ServerPlayer"))
assert call(can,entity,"isSpectator",(player,"net.minecraft.server.level.ServerPlayer"))
tick=exact(goal,"tick")
assert call(tick,"net.minecraft.world.phys.AABB","intersects")
assert call(tick,shoulder,"setEntityOnShoulder")
mount=exact(shoulder,"setEntityOnShoulder")
assert call(mount,player,"setEntityOnShoulder",("net.minecraft.server.level.ServerPlayer",))
assert call(mount,entity,"discard",(shoulder,))
print("PARROT_SHOULDER_ENTRY_FACTS_OK real_overlap=1 owner_not_water_flying_spectator=1 not_ordered_sit=1 delay_gt100=1 successful_transfer_then_discard=1")

# Exact source follow-owner constructor facts and goal gates.
follow="net.minecraft.world.entity.ai.goal.FollowOwnerGoal"
rs=exact(parrot,"registerGoals")
constructor=next(i for i,(op,t) in enumerate(rs) if op=="invokespecial" and re.search(r"// Method "+re.escape(classes[follow].replace(".","/"))+r'\."<init>":',t))
window=rs[max(0,constructor-10):constructor]
nums=[]
for op,t in window:
    if op.startswith(("fconst_","dconst_","iconst_")):nums.append(op)
    elif op in ("bipush","sipush"):nums.append(t.strip())
    elif op.startswith("ldc") and re.search(r"// (?:float|double) [-0-9.]+[fd]$",t.strip()):nums.append(t.strip().split()[-1])
print("PARROT_FOLLOW_ARGUMENT_FACT",",".join(nums))
assert "dconst_1" in nums and "5.0f" in nums and "fconst_1" in nums
start=exact(follow,"canUse");cont=exact(follow,"canContinueToUse")
print("PARROT_FOLLOW_FIELD_FACT", "start="+str(field(start,follow,"startDistance")),"continue_stop="+str(field(cont,follow,"stopDistance")))
# Identify the actual methods which own the thresholds, even if the
# current version delegates one check to its helper.
thresholds={}
for name,args,_ in methods[follow]:
    if name in ("<init>","<clinit>"):continue
    try:body=exact(follow,name,lambda a:a==args)
    except (AssertionError,StopIteration):continue
    for f in ("startDistance","stopDistance"):
        if field(body,follow,f):thresholds.setdefault(f,set()).add(name)
print("PARROT_FOLLOW_THRESHOLD_FACT",json.dumps({f:sorted(v) for f,v in thresholds.items()},sort_keys=True))
assert thresholds.get("startDistance") and thresholds.get("stopDistance")
print("PARROT_FOLLOW_FACTS_OK start5_stop1_multiplier1=1 exact_threshold_owners=1 no_media=1")

# Actual spawn registration and Animal brightness predicate.
animal="net.minecraft.world.entity.animal.Animal"
spawn="net.minecraft.world.entity.SpawnPlacements"
bright=exact(animal,"isBrightEnoughToSpawn")
assert any(op=="bipush" and t.strip()=="8" for op,t in bright)
assert any(op.startswith("if_icmp") for op,_ in bright)
assert call(bright,"net.minecraft.world.level.LevelReader","getRawBrightness") or call(bright,"net.minecraft.world.level.Level","getRawBrightness") or any(":(L" in t and ";I)I" in t for op,t in bright if op.startswith("invoke"))
print("PARROT_BRIGHTNESS_FACT threshold8 comparator_gt_candidate=1")
# Find the exact PARROT static field and following registration operands.
etype="net.minecraft.world.entity.EntityType"
alias=next(o for _,n,o in fields[etype] if n=="PARROT")
lines=dump(spawn,"-c").splitlines();ops=[]
for line in lines:
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if a:ops.append(a.groups())
start=next(i for i,(op,t) in enumerate(ops) if op=="getstatic" and re.search(r"// Field "+re.escape(classes[etype].replace(".","/"))+r"\."+re.escape(alias)+r":",t))
segment=ops[start:start+12]
found=[]
for op,t in segment:
    if op!="getstatic":continue
    a=re.search(r"// Field ([\w/$]+)\.([\w$]+):",t)
    if not a:continue
    own=rev.get(a.group(1))
    if own:found.extend(own.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(own,[]) if o==a.group(2))
assert any("PARROT" in x for x in found)
print("PARROT_SPAWN_PLACEMENT_FACT",",".join(found))
print("PARROT_SPAWN_SOURCE_FACTS_OK no_media=1")

# Player-level shoulder release: print only factual mapped names/constant
# comparisons, not source bytecode or assets. Identify exact gate owner.
def bounded_facts(c,n,args):
    rs=exact(c,n,lambda a:a==args)
    calls=set();fs=set();nums=set();branches=set()
    for op,t in rs:
        if op.startswith("invoke"):
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                calls.update(owner.rsplit(".",1)[-1]+"."+m for m,_,o in methods.get(owner,[]) if o==a.group(2))
        if op in ("getfield","getstatic","putfield","putstatic"):
            a=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                fs.update(owner.rsplit(".",1)[-1]+"."+m for _,m,o in fields.get(owner,[]) if o==a.group(2))
        if op.startswith("ldc"):
            v=re.search(r"// (?:int|long|float|double) (-?[0-9.]+[dfl]?)$",t.strip())
            if v:nums.add(v.group(1))
        if op in ("bipush","sipush"):nums.add(t.strip())
        if op.startswith("if") or op in ("fcmpg","fcmpl","lcmp"):branches.add(op)
    keep=lambda value:any(z in value.lower() for z in ("shoulder","fall","water","fly","flying","sleep","snow","abilities","gametime","level","addfresh","entity","left","right","hurt","position","pos","invulnerable"))
    print("PARROT_PLAYER_SHOULDER_FACT",n,"nums="+",".join(sorted(nums)),"calls="+",".join(sorted(x for x in calls if keep(x))),"fields="+",".join(sorted(x for x in fs if keep(x))),"comparators="+",".join(sorted(branches)))
    return rs
dismount=[]
for n,args,_ in methods[player]:
    if n in ("aiStep","hurt","removeEntitiesOnShoulder","removeEntityOnShoulder","setEntityOnShoulder","tryToStartFallFlying","rideTick"):
        rs=bounded_facts(player,n,args);dismount.append((n,rs))
assert any(n=="removeEntitiesOnShoulder" for n,_ in dismount)
assert any(n=="aiStep" for n,_ in dismount)
assert any(call(rs,player,"removeEntitiesOnShoulder") for _,rs in dismount)
print("PARROT_SHOULDER_RELEASE_SOURCE_FACTS_OK identified_actual_player_methods=1 no_media=1")

# Resolve inherited symbol names with descriptor, not just alias.
living="net.minecraft.world.entity.LivingEntity"
def actual_call(rs,owners,name,args):
    aliases={o for c in owners for n,a,o in methods.get(c,[]) if n==name and a==args}
    os={classes[c].replace(".","/") for c in owners}
    d="("+"".join(desc(a) for a in args.split(",") if a)+")"
    out=[]
    for i,(op,t) in enumerate(rs):
        if not op.startswith("invoke"):continue
        m=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):(.+)$",t)
        if m and (m.group(1) is None or m.group(1) in os) and m.group(2) in aliases and m.group(3).startswith(d):out.append(i)
    return out
ai=exact(player,"aiStep")
owners=[player,living,entity]
facts={}
for name,args in [("isInWater",""),("isInWaterOrBubble",""),("isSleeping",""),("isInPowderSnow",""),("isSpectator",""),("canFallAtLeast","float"),("removeEntitiesOnShoulder","")]:
    facts[name]=bool(actual_call(ai,owners,name,args))
for n in ("fallDistance","isInPowderSnow","wasInPowderSnow"):
    for c in owners:
        if any(name==n for _,name,_ in fields.get(c,[])):facts[c.rsplit(".",1)[-1]+"."+n]=field(ai,c,n)
facts["flying"]=field(ai,"net.minecraft.world.entity.player.Abilities","flying")
facts["fall_threshold_half"]=any(op.startswith("ldc") and re.search(r"// float 0\.5f$",t.strip()) for op,t in ai)
print("PARROT_RELEASE_AI_FACTS",json.dumps(facts,sort_keys=True))
assert facts["removeEntitiesOnShoulder"] and facts["flying"] and facts["fall_threshold_half"]
release=exact(player,"removeEntitiesOnShoulder")
assert field(release,player,"timeEntitySatOnShoulder")
assert any(op.startswith("ldc") and re.search(r"// long 20l$",t.strip()) for op,t in release)
assert any(op=="lcmp" for op,_ in release)
print("PARROT_RELEASE_LOCK_FACT delay20=1 clock_compared=1")
# The player shoulder NBT tags are factual field names; verify whether
# the shared time is read/written, without copying serialized content.
for name in ["addAdditionalSaveData","readAdditionalSaveData"]:
    rs=exact(player,name)
    print("PARROT_SHOULDER_PERSIST_FACT",name,"shared_time_field="+str(field(rs,player,"timeEntitySatOnShoulder")),"left="+str(bool(actual_call(rs,owners,"getShoulderEntityLeft","") or actual_call(rs,owners,"setShoulderEntityLeft","net.minecraft.nbt.CompoundTag"))),"right="+str(bool(actual_call(rs,owners,"getShoulderEntityRight","") or actual_call(rs,owners,"setShoulderEntityRight","net.minecraft.nbt.CompoundTag"))))
    assert not field(rs,player,"timeEntitySatOnShoulder")
print("PARROT_RELEASE_PERSIST_SOURCE_OK no_media=1")

# Verify strict release after the twenty-tick threshold from operand
# order and branch opcode, rather than inferring from BIPUSH alone.
tm=next(o for _,n,o in fields[player] if n=="timeEntitySatOnShoulder")
ti=next(i for i,(op,t) in enumerate(release) if op=="getfield" and re.search(r"// Field (?:[\w/$]+\.)?"+re.escape(tm)+r":J",t))
add=next(i for i in range(ti+1,len(release)) if release[i][0]=="ladd")
compare=next(i for i in range(add+1,len(release)) if release[i][0]=="lcmp")
assert any(re.search(r"// long 20l",t) for op,t in release[ti:add])
assert release[compare+1][0]=="ifge"
print("PARROT_RELEASE_STRICT_FACT stored_plus20_ge_now_skips=1 strict_after20=1")

# Creature category and natural cadence (facts only, no decompiled code
# retained). Shared passive cap is not a parrot-only cap.
category="net.minecraft.world.entity.MobCategory"
d=dump(category,"-c").splitlines();ops=[]
for line in d:
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if a:ops.append(a.groups())
alias=next(o for _,n,o in fields[category] if n=="CREATURE")
i=next(i for i,(op,t) in enumerate(ops) if op=="putstatic" and re.search(r"// Field (?:[\w/$]+\.)?"+re.escape(alias)+r":",t))
constructor=ops[max(0,i-18):i]
numbers=[]
for op,t in constructor:
    if op.startswith("iconst_"):numbers.append(op[-1])
    if op in ("bipush","sipush"):numbers.append(t.strip())
    if op.startswith("ldc"):
        a=re.search(r"// (?:int|long|float|double) (-?[0-9.]+[dfl]?)$",t.strip())
        if a:numbers.append(a.group(1))
print("PARROT_NATURAL_CREATURE_CATEGORY_FACT constructor_numbers="+",".join(numbers))
assert "10" in numbers
chunk_cache="net.minecraft.server.level.ServerChunkCache"
cadence=[]
for n,args,_ in methods[chunk_cache]:
    if "tickChunks" not in n:continue
    try:rs=exact(chunk_cache,n,lambda a:a==args)
    except AssertionError:continue
    has400=any((op in ("bipush","sipush") and t.strip()=="400") or (op.startswith("ldc") and re.search(r"// (?:int|long) 400l?$",t.strip())) for op,t in rs)
    if has400:
        mods=[op for op,_ in rs if op in ("lrem","irem")]
        print("PARROT_NATURAL_CREATURE_CADENCE_FACT",n,"modulo400="+str(bool(mods)),"game_clock="+str(any(actual_call(rs,[c for c in classes if c in ("net.minecraft.server.level.ServerLevel","net.minecraft.world.level.Level","net.minecraft.world.level.storage.ServerLevelData","net.minecraft.world.level.storage.LevelData")],"getGameTime",""))))
        cadence.append(bool(mods))
assert any(cadence)
print("PARROT_NATURAL_CADENCE_SOURCE_OK shared_creature_cap10=1 modulo400=1 no_media=1")

# Source destination scalar and real shared category cap formula.
for n,args,_ in methods[player]:
    if n!="respawnEntityOnShoulder":continue
    rs=bounded_facts(player,n,args)
    values=set()
    for op,t in rs:
        if op.startswith("ldc"):
            a=re.search(r"// (?:float|double) (-?[0-9.]+[df])$",t.strip())
            if a:values.add(a.group(1))
    print("PARROT_RELEASE_POSITION_FACT constants="+",".join(sorted(values)),"setPos="+str(bool(actual_call(rs,[entity,living,player],"setPos","double,double,double"))))
spawner="net.minecraft.world.level.NaturalSpawner"
state=spawner+"$SpawnState"
for n,args,_ in methods[state]:
    if n!="canSpawnForCategory":continue
    rs=exact(state,n,lambda a:a==args)
    facts={"multiplication":any(op=="imul" for op,t in rs),"division":any(op=="idiv" for op,t in rs),"category_limit":call(rs,category,"getMaxInstancesPerChunk")}
    consts=[t.strip() for op,t in rs if op in ("bipush","sipush")]
    print("PARROT_NATURAL_SHARED_CAP_FACT",json.dumps(facts,sort_keys=True),"constants="+",".join(consts))
    assert facts["multiplication"] and facts["division"] and facts["category_limit"]
print("PARROT_RELEASE_POSITION_CAP_SOURCE_OK no_media=1")

# Respawn delegates to a lambda. Resolve those bodies and true scalar
# coordinates rather than assuming a literal in the outer method.
hit=0
for n,args,_ in methods[player]:
    if "respawnEntityOnShoulder" not in n:continue
    rs=bounded_facts(player,n,args)
    nums=set()
    for op,t in rs:
        q=re.search(r"// (?:float|double) (-?[0-9.]+[df])$",t.strip()) if op.startswith("ldc") else None
        if q:nums.add(q.group(1))
    facts={k:bool(actual_call(rs,[entity,living,player],k,a)) for k,a in [("setPos","double,double,double"),("moveTo","double,double,double"),("moveTo","double,double,double,float,float"),("getX",""),("getY",""),("getZ","")]}
    print("PARROT_RELEASE_LAMBDA_FACT",n,"coordinate_calls="+json.dumps(facts,sort_keys=True),"scalars="+",".join(sorted(nums)))
    if any(facts[k] for k in ("setPos","moveTo")):hit+=1
assert hit>0
print("PARROT_RELEASE_LAMBDA_SOURCE_OK actual_placement_identified=1 no_media=1")

# Factual category mapping for real runtime bodies. Use field ownership,
# not the order of the other entity builders.
etype="net.minecraft.world.entity.EntityType"
fieldnames={o:n for _,n,o in fields[etype]}
catfields={o:n for _,n,o in fields[category]}
owner=classes[category].replace(".","/")
entowner=classes[etype].replace(".","/")
known={}
category_seen=None
for line in dump(etype,"-c").splitlines():
    x=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not x:continue
    op,t=x.groups()
    if op=="getstatic":
        f=re.search(r"// Field "+re.escape(owner)+r"\.([\w$]+):",t)
        if f:category_seen=catfields.get(f.group(1))
    if op=="putstatic":
        f=re.search(r"// Field (?:"+re.escape(entowner)+r"\.)?([\w$]+):",t)
        if f and f.group(1) in fieldnames:
            if category_seen:known[fieldnames[f.group(1)]]=category_seen
            category_seen=None
print("PARROT_CREATURE_CATEGORY_MEMBERS_FACT",",".join(sorted(n for n,c in known.items() if c=="CREATURE")))
assert known.get("PARROT")=="CREATURE" and known.get("COW")=="CREATURE" and known.get("ZOMBIE")=="MONSTER"
for n,args,_ in methods[spawner]:
    if n not in ("createState","getRandomPosWithin","isRightDistanceToPlayerAndSpawnPoint","isValidPositionForMob"):
        continue
    rs=exact(spawner,n,lambda a:a==args)
    facts={}
    for c,k,a in [("net.minecraft.world.entity.Mob","isPersistenceRequired",""),("net.minecraft.world.entity.Mob","requiresCustomPersistence",""),("net.minecraft.world.entity.Entity","distanceToSqr","double,double,double"),("net.minecraft.world.level.chunk.ChunkAccess","getHeight","net.minecraft.world.level.levelgen.Heightmap$Types,int,int")]:
        facts[k]=bool(actual_call(rs,[c,entity,player,living],k,a))
    nums=[]
    for op,t in rs:
        if op in ("bipush","sipush"):nums.append(t.strip())
        if op.startswith("ldc"):
            x=re.search(r"// (?:int|double|float|long) (-?[0-9.]+[dfl]?)$",t.strip())
            if x:nums.append(x.group(1))
    heightmap="net.minecraft.world.level.levelgen.Heightmap$Types"
    facts["world_surface"]=field(rs,heightmap,"WORLD_SURFACE")
    facts["motion_blocking"]=field(rs,heightmap,"MOTION_BLOCKING")
    print("PARROT_NATURAL_METHOD_FACT",n,json.dumps(facts,sort_keys=True),"constants="+",".join(nums))
print("PARROT_CREATURE_CENSUS_SOURCE_OK category_mapping=1 no_media=1")

# Exact source persistence predicates for tameable creature carriers.
for c in ["net.minecraft.world.entity.TamableAnimal","net.minecraft.world.entity.animal.horse.AbstractHorse","net.minecraft.world.entity.animal.horse.Llama","net.minecraft.world.entity.animal.horse.TraderLlama","net.minecraft.world.entity.animal.Parrot","net.minecraft.world.entity.Mob","net.minecraft.world.entity.animal.Animal","net.minecraft.world.entity.animal.Bee","net.minecraft.world.entity.npc.WanderingTrader"]:
    for n,args,_ in methods.get(c,[]):
        if n not in ("requiresCustomPersistence","isPersistenceRequired","removeWhenFarAway"):continue
        rs=exact(c,n,lambda a:a==args)
        facts={k:bool(actual_call(rs,[c,tameable,entity,living,"net.minecraft.world.entity.Mob","net.minecraft.world.entity.animal.horse.AbstractHorse"],k,"")) for k in ["isTame","requiresCustomPersistence","isPersistenceRequired","isPassenger","isVehicle","isLeashed"]}
        print("PARROT_CREATURE_PERSISTENCE_FACT",c.rsplit(".",1)[-1],n,json.dumps(facts,sort_keys=True),"const_false="+str(len(rs)==2 and rs[0][0]=="iconst_0"),"const_true="+str(len(rs)==2 and rs[0][0]=="iconst_1"))
print("PARROT_CREATURE_PERSISTENCE_SOURCE_OK no_media=1")

# Exact factual ambient behavior: registered goal types, wild perch
# selection and source record-distance condition. No sound data read.
goals=exact(parrot,"registerGoals")
names=[]
for op,t in goals:
    if op=="new":
        a=re.search(r"// class ([\w/$]+)",t)
        if a and a.group(1) in rev:names.append(rev[a.group(1)].rsplit(".",1)[-1])
print("PARROT_REGISTERED_GOAL_FACT",",".join(names))
assert any("ParrotWanderGoal" in n for n in names)
for cls in [parrot+"$ParrotWanderGoal","net.minecraft.world.entity.ai.goal.WaterAvoidingRandomFlyingGoal","net.minecraft.world.entity.ai.goal.RandomStrollGoal"]:
    if cls not in classes:continue
    for n,args,_ in methods.get(cls,[]):
        if n not in ("getPosition","getTreePos","canUse","canContinueToUse","trigger","start","setInterval"):continue
        rs=exact(cls,n,lambda a:a==args)
        facts=set();nums=set()
        for op,t in rs:
            if op.startswith("invoke"):
                a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
                if a:
                    owner=rev.get(a.group(1),cls) if a.group(1) else cls
                    facts.update(owner.rsplit(".",1)[-1]+"."+k for k,_,o in methods.get(owner,[]) if o==a.group(2))
            if op in ("bipush","sipush"):nums.add(t.strip())
            if op.startswith("ldc"):
                a=re.search(r"// (?:float|double|int|long) (-?[0-9.]+[dfl]?)$",t.strip())
                if a:nums.add(a.group(1))
        keep=lambda v:any(z in v.lower() for z in ("water","fly","stroll","random","getpos","tree","leav","log","isair","navigation","canmove","vehicle","passenger","nextint","nextfloat","land","hover","position","walk"))
        print("PARROT_WILD_GOAL_FACT",cls.rsplit(".",1)[-1],n,"nums="+",".join(sorted(nums)),"calls="+",".join(sorted(v for v in facts if keep(v))))
step=exact(parrot,"aiStep")
print("PARROT_PARTY_DISTANCE_FACT", "distance3.46="+str(any(re.search(r"// double 3\.46d$",v.strip()) for op,v in step)), "jukebox_field="+str(field(step,parrot,"jukebox")))
print("PARROT_WILD_GOAL_SOURCE_OK no_audio=1 no_media=1")

# Source tree-perch support and physical search extent; don't infer
# from the generic flying destination heightmap.
wander=parrot+"$ParrotWanderGoal"
tree=exact(wander,"getTreePos",lambda a:a=="")
block="net.minecraft.world.level.block.Blocks"
tags="net.minecraft.tags.BlockTags"
tree_facts={}
for c,name in [(tags,"LOGS"),(tags,"LEAVES"),(block,"OAK_LEAVES")]:
    if any(n==name for _,n,_ in fields.get(c,[])):tree_facts[name]=field(tree,c,name)
leaves=classes.get("net.minecraft.world.level.block.LeavesBlock","").replace(".","/")
tree_facts["leaves_class"]=any(op=="instanceof" and leaves in v for op,v in tree)
print("PARROT_TREE_SUPPORT_FACT",json.dumps(tree_facts,sort_keys=True))
for op,v in tree:
    if op.startswith("invoke") and "DDD)" in v:
        a=re.search(r"// (?:InterfaceMethod|Method) ([\w/$]+)\.([\w$]+):",v)
        if a:
            owner=rev.get(a.group(1));names=[n for n,_,o in methods.get(owner,[]) if o==a.group(2)]
            if "inflate" in names:print("PARROT_TREE_SEARCH_FACT inflate=1")
stroll="net.minecraft.world.entity.ai.goal.RandomStrollGoal"
d=dump(stroll,"-c")
print("PARROT_STROLL_INTERVAL_FACT constructor120="+str(bool(re.search(r"sipush\s+120|bipush\s+120",d))))
water="net.minecraft.world.entity.ai.goal.WaterAvoidingRandomStrollGoal"
if water in classes:
    d=dump(water,"-c")
    print("PARROT_TREE_PROBABILITY_FACT default001="+str("0.001f" in d))
print("PARROT_TREE_PERCH_SOURCE_OK no_media=1")

# Factual party geometry and event provenance, without reading any song audio.
blockpos="net.minecraft.core.BlockPos"
vec3i="net.minecraft.core.Vec3i"
pos="net.minecraft.world.phys.Vec3"
level="net.minecraft.world.level.Level"
block="net.minecraft.world.level.block.Blocks"
step=exact(parrot,"aiStep")
print("PARROT_PARTY_GEOMETRY_FACT",json.dumps({
    "closerToCenterThan": any(call(step,c,"closerToCenterThan") for c in [blockpos,vec3i] if c in classes),
    "jukebox_block":field(step,block,"JUKEBOX"),
    "jukebox_position":field(step,parrot,"jukebox"),
    "getBlockState":call(step,level,"getBlockState"),
    "radius_346":any(re.search(r"// double 3\.46d$",v.strip()) for op,v in step)
},sort_keys=True))
for c in [parrot,player,level,"net.minecraft.world.level.block.entity.JukeboxBlockEntity","net.minecraft.world.item.JukeboxSongPlayer","net.minecraft.world.level.block.JukeboxBlock"]:
    for n,args,_ in methods.get(c,[]):
        if n not in ("setRecordPlayingNearby","getRecordPlayingNearby","tick","play","stop","notifyNearbyEntities","setSong","setSongWithoutPlaying","spawnMusicParticles","isPlaying","onSongChanged"):continue
        rs=exact(c,n,lambda a:a==args)
        names=set()
        for op,v in rs:
            if not op.startswith("invoke"):continue
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",v)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                names.update(owner.rsplit(".",1)[-1]+"."+k for k,_,o in methods.get(owner,[]) if o==a.group(2))
        print("PARROT_PARTY_EVENT_FACT",c.rsplit(".",1)[-1],n,",".join(sorted(v for v in names if any(k in v.lower() for k in ["record","song","play","stop","entit","event","box","particle","nearby"]))))
print("PARROT_PARTY_EVENT_SOURCE_OK no_audio=1 no_media=1")

# Resolve specific mapped geometry calls for candidate validation. Emit facts only.
for c,n,args in [(parrot+"$ParrotWanderGoal","getTreePos",""),(parrot+"$ParrotWanderGoal","getPosition",""),("net.minecraft.world.entity.ai.goal.RandomStrollGoal","canUse",""),("net.minecraft.world.entity.ai.goal.Goal","adjustedTickDelay","int")]:
    if not any(m==n and a==args for m,a,_ in methods.get(c,[])):continue
    rs=exact(c,n,lambda a:a==args)
    facts=set();numbers=set()
    for op,v in rs:
        if op.startswith("invoke"):
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):(.+)$",v)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                for x in [owner,"net.minecraft.core.BlockPos","net.minecraft.core.Vec3i","net.minecraft.world.entity.Mob","net.minecraft.world.entity.Entity","net.minecraft.world.level.Level","net.minecraft.world.entity.ai.goal.Goal"]:
                    facts.update(x.rsplit(".",1)[-1]+"."+k for k,args,o in methods.get(x,[]) if o==a.group(2) and a.group(3).startswith("("+ "".join(desc(t) for t in args.split(",") if t)+")"))
        if op in ("bipush","sipush","dconst_0","dconst_1","iconst_0","iconst_1","iconst_2","iconst_3","iconst_4","iconst_5"):numbers.add(op+":"+v.strip())
        if op.startswith("ldc"):
            a=re.search(r"// (?:double|float|int) (-?[0-9.]+[dfl]?)$",v.strip())
            if a:numbers.add(a.group(1))
    print("PARROT_PERCH_DETAIL_FACT",c.rsplit(".",1)[-1],n,"constants="+",".join(sorted(numbers)),"calls="+",".join(sorted(facts)))
print("PARROT_PERCH_DETAIL_SOURCE_OK media=0")

# Candidate branch probability polarity and evaluation interval ownership.
for c,n,args in [(parrot+"$ParrotWanderGoal","getPosition",""),("net.minecraft.world.entity.ai.goal.RandomStrollGoal","canUse",""),("net.minecraft.world.entity.ai.goal.Goal","reducedTickDelay","int")]:
    rs=exact(c,n,lambda a:a==args)
    comparisons=[]
    for i,(op,v) in enumerate(rs):
        if op in ("dcmpg","dcmpl","fcmpg","fcmpl") and i+1<len(rs):
            comparisons.append((op,rs[i+1][0]))
    props={}
    for cls in [c,"net.minecraft.world.entity.ai.goal.WaterAvoidingRandomStrollGoal","net.minecraft.world.entity.ai.goal.RandomStrollGoal"]:
        for k in ("probability","interval","forceTrigger","checkNoActionTime"):
            if any(name==k for _,name,_ in fields.get(cls,[])):props[cls.rsplit(".",1)[-1]+"."+k]=field(rs,cls,k)
    print("PARROT_WANDER_BRANCH_FACT",c.rsplit(".",1)[-1],n,json.dumps(comparisons),json.dumps(props,sort_keys=True),"divisor2="+str(any(op=="iconst_2" for op,v in rs)))
print("PARROT_WANDER_BRANCH_SOURCE_OK media=0")

# Source pointer for the selected wander's no-action gate. Facts only,
# no pathfinding or asset content.
mob="net.minecraft.world.entity.Mob"
stroll="net.minecraft.world.entity.ai.goal.RandomStrollGoal"
for c,n,args in [(mob,"serverAiStep",""),(mob,"checkDespawn",""),(stroll,"canUse",""),(parrot,"registerGoals","")]:
    if not any(k==n and a==args for k,a,_ in methods.get(c,[])):continue
    rs=exact(c,n,lambda a:a==args);numbers=[];mapped=[]
    for op,v in rs:
        if op in ("bipush","sipush"):numbers.append(v.strip())
        if op.startswith("ldc"):
            a=re.search(r"// (?:double|float|int) (-?[0-9.]+[dfl]?)$",v.strip())
            if a:numbers.append(a.group(1))
        if op.startswith("invoke"):
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):(.+)$",v)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                mapped.extend(owner.rsplit(".",1)[-1]+"."+k for k,b,o in methods.get(owner,[]) if o==a.group(2) and a.group(3).startswith("("+ "".join(desc(t) for t in b.split(",") if t)+")"))
    facts={}
    for cls in [mob,stroll,"net.minecraft.world.entity.Entity"]:
        for k in ("noActionTime","checkNoActionTime","tickCount","interval","forceTrigger"):
            if any(name==k for _,name,_ in fields.get(cls,[])):facts[cls.rsplit(".",1)[-1]+"."+k]=field(rs,cls,k)
    print("PARROT_NO_ACTION_SOURCE_FACT",c.rsplit(".",1)[-1],n,"numbers="+",".join(numbers),json.dumps(facts,sort_keys=True),"calls="+",".join(sorted(set(x for x in mapped if any(k in x.lower() for k in ["despawn","distance","action","persistent","player","goal","nextint","passenger","tick"])))))
print("PARROT_NO_ACTION_SOURCE_OK media=0")

# Source actual noActionTime carrier and creature no-despawn distance.
living="net.minecraft.world.entity.LivingEntity";mob="net.minecraft.world.entity.Mob";category="net.minecraft.world.entity.MobCategory"
for c,n,args in [(mob,"checkDespawn",""),(mob,"serverAiStep",""),(stroll,"canUse","")]:
    rs=exact(c,n,lambda a:a==args)
    facts={}
    for cl in [living,mob,"net.minecraft.world.entity.Entity"]:
        for k in ("noActionTime","tickCount"):
            if any(name==k for _,name,_ in fields.get(cl,[])):facts[cl.rsplit(".",1)[-1]+"."+k]=field(rs,cl,k)
    print("PARROT_NO_ACTION_CARRIER_FACT",c.rsplit(".",1)[-1],n,json.dumps(facts,sort_keys=True))
rs=exact(category,"getNoDespawnDistance",lambda a:a=="")
for _,k,o in fields[category]:
    if field(rs,category,k):print("PARROT_NO_DESPAWN_FIELD_FACT",k)
dumped=dump(category,"-c")
# Constructor constants are factual; no bytecode listing printed.
print("PARROT_CREATURE_CATEGORY_DISTANCE_FACT constructor32="+str(bool(re.search(r"bipush\s+32",dumped))))
print("PARROT_NO_ACTION_CARRIER_OK media=0")
