"""Factual equine mechanics audit, no assets or implementation copied."""
import hashlib,json,re,subprocess,sys,zipfile
from pathlib import Path
inner,mapping=map(Path,sys.argv[1:3]);raw=mapping.read_bytes()
assert hashlib.sha1(raw).hexdigest()=="03f8985492bda0afc0898465341eb0acef35f570"
with zipfile.ZipFile(inner) as z:
    assert not any(n.lower().endswith((".ogg",".mp3",".wav",".mid",".midi",".flac",".opus")) for n in z.namelist())
    hits=[]
    for n in sorted(z.namelist()):
        if not(n.startswith("data/minecraft/worldgen/biome/") and n.endswith(".json")):continue
        d=json.loads(z.read(n))
        for cat,rows in d["spawners"].items():
            for row in rows:
                if row["type"] in ("minecraft:horse","minecraft:donkey","minecraft:mule","minecraft:skeleton_horse","minecraft:zombie_horse"):
                    hits.append((n.rsplit("/",1)[-1][:-5],cat,row["type"],row["weight"],row["minCount"],row["maxCount"]))
    print("EQUINE_SPAWN_FACT",json.dumps(hits,separators=(",",":")))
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

prefix="net.minecraft.world.entity.animal.horse."
names=["AbstractHorse","AbstractChestedHorse","Horse","Donkey","Mule","SkeletonHorse","ZombieHorse"]
wanted={"mobInteract","isInventoryChanged","getInventorySize","getInventoryColumns","getInventorySlotCount","createInventory","hasChest","setChest","dropEquipment","addAdditionalSaveData","readAdditionalSaveData","canMate","getBreedOffspring","isFood","canWearArmor","isArmor","getRandomJumpStrength","getRandomMaxHealth","getRandomSpeed","generateRandomMaxHealth","generateRandomSpeed","generateRandomJumpStrength","getMaxHealth","createBaseHorseAttributes","createAttributes","finalizeSpawn","getRiddenSpeed","isSaddleable","isTamed","handleEating","canBeLeashed"}
def members(rs,c):
    calls=set(); fs=set(); constants=set(); keys=set()
    for op,t in rs:
        if op.startswith("invoke"):
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                for cl in [owner]+[prefix+n for n in names]:
                    calls.update(cl.rsplit(".",1)[-1]+"."+n for n,args,o in methods.get(cl,[]) if o==a.group(2) and t.strip().split(":")[-1].startswith("("+ "".join(desc(a) for a in args.split(",") if a)+")"))
        if op in ("getfield","getstatic","putfield","putstatic"):
            a=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),c) if a.group(1) else c
                fs.update(owner.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(owner,[]) if o==a.group(2))
        if op in ("bipush","sipush") or op.startswith(("iconst_","dconst_","fconst_")):constants.add(op+":"+t.strip())
        if op.startswith("ldc"):
            if "// String " in t:keys.add(t.split("// String ",1)[1].strip())
            a=re.search(r"// (?:float|double|int|long) (-?[0-9.]+[dfl]?)$",t.strip())
            if a:constants.add(a.group(1))
    return dict(calls=sorted(calls),fields=sorted(fs),constants=sorted(constants),keys=sorted(keys))
seen=set()
for name in names:
    c=prefix+name
    assert c in classes,c
    for n,args,alias in methods.get(c,[]):
        if n not in wanted:continue
        rs=exact(c,n,args,alias)
        print("EQUINE_METHOD_FACT",name,n,args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
        seen.add((name,n))
for n in ("Donkey","Mule","Horse"):
    assert any(a==n for a,b in seen),n
assert ("AbstractChestedHorse","hasChest") in seen and ("AbstractChestedHorse","setChest") in seen
etype="net.minecraft.world.entity.EntityType";builder=etype+"$Builder"
sized=next(o for n,a,o in methods[builder] if n=="sized" and a=="float,float")
def number(op,t):
    if op.startswith("fconst_"):return float(op.removeprefix("fconst_"))
    a=re.search(r"// float (-?[0-9.]+)f$",t.strip());return float(a.group(1)) if a else None
window=[];out={}
aliases={o:n for _,n,o in fields[etype] if n in ("DONKEY","MULE","HORSE","SKELETON_HORSE","ZOMBIE_HORSE")}
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[etype]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-70:]
    if op!="putstatic":continue
    a=re.search(r"// Field (\w+):",t)
    if a and a.group(1) in aliases:
        name=aliases[a.group(1)]
        indices=[i for i,(op,t) in enumerate(window) if op.startswith("invoke") and re.search(r"// Method "+re.escape(classes[builder].replace(".","/"))+r"\."+re.escape(sized)+r":\(FF\)",t)]
        assert indices,name
        i=indices[-1];w=number(*window[i-2]);h=number(*window[i-1]);assert w is not None and h is not None
        out[name]=[w,h]
    window=[]
assert len(out)==5,out
print("EQUINE_BODY_FACT",json.dumps(out,sort_keys=True))
print("EQUINE_SOURCE_FACTS_OK no_media=1")

# Targeted chest inventory geometry and actual transaction evidence.
def call_to(rs, owner, name, args=None):
    aliases={o for n,a,o in methods.get(owner,[]) if n==name and (args is None or a==args)}
    prefix=classes[owner].replace(".","/")
    return [(i,o,t) for i,(o,t) in enumerate(rs) if o.startswith("invoke") and any(re.search(r"// (?:InterfaceMethod|Method) (?:"+re.escape(prefix)+r"\.)?"+re.escape(alias)+r":",t) for alias in aliases)]
def constants(rs):
    return [op+":"+v.strip() for op,v in rs if op.startswith(("iconst_","fconst_","dconst_")) or op in ("bipush","sipush","imul","iadd","ireturn","ifne","ifeq")]
h=prefix+"AbstractHorse"; ch=prefix+"AbstractChestedHorse"
geo=exact(h,"getInventorySize","")
print("EQUINE_INVENTORY_GEOMETRY_AUDIT",json.dumps({"column_call":bool(call_to(geo,h,"getInventoryColumns")),"multiply":any(o=="imul" for o,v in geo),"three":any(o=="iconst_3" for o,v in geo),"one":any(o=="iconst_1" for o,v in geo),"two":any(o=="iconst_2" for o,v in geo),"add":any(o=="iadd" for o,v in geo)}))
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
print("EQUINE_INVENTORY_CALL_FACT",json.dumps(calls_exact(geo,h)))
assert call_to(geo,h,"getInventoryColumns")
# The size may delegate to a static helper rather than multiply inline.
if not any(o=="imul" for o,v in geo):
    targets=[(c,n,args) for c,n,args in calls_exact(geo,h) if args=="int" and ("size" in n.lower() or "inventory" in n.lower())]
    assert len(targets)==1,targets
    c,n,args=targets[0];geo=exact(c,n,args)
    print("EQUINE_INVENTORY_HELPER_FACT",c.rsplit(".",1)[-1],n, json.dumps({"multiply":any(o=="imul" for o,v in geo),"three":any(o=="iconst_3" for o,v in geo),"one":any(o=="iconst_1" for o,v in geo),"two":any(o=="iconst_2" for o,v in geo),"add":any(o=="iadd" for o,v in geo)}))
assert any(o=="imul" for o,v in geo) and any(o=="iconst_3" for o,v in geo) and any(o=="iconst_1" for o,v in geo) and any(o=="iadd" for o,v in geo)
cols=exact(ch,"getInventoryColumns","")
assert call_to(cols,ch,"hasChest") and any(o=="iconst_5" for o,v in cols) and any(o=="iconst_0" for o,v in cols)
print("EQUINE_INVENTORY_GEOMETRY_FACT normal=1 chested=16 cargo=15 columns=5 rows=3")
chest_args=next(a for n,a,o in methods[ch] if n=="equipChest")
equip=exact(ch,"equipChest",chest_args)
m=members(equip,ch)
assert call_to(equip,ch,"setChest","boolean") and call_to(equip,h,"createInventory","")
print("EQUINE_EQUIP_CHEST_FACT",chest_args,json.dumps(m,sort_keys=True,separators=(",",":")))
inter=exact(ch,"mobInteract","net.minecraft.world.entity.player.Player,net.minecraft.world.InteractionHand")
assert call_to(inter,ch,"equipChest") and call_to(inter,ch,"hasChest") and call_to(inter,h,"isTamed")
print("EQUINE_INTERACT_CHEST_FACT has_chest_check=1 tame_check=1 equip_call=1")
for name in ["AbstractHorse","AbstractChestedHorse","Horse","Donkey","Mule","SkeletonHorse","ZombieHorse"]:
    c=prefix+name
    for n,args,alias in methods.get(c,[]):
        if n not in ("canUseSlot","isBodyArmorItem","canParent","canMate","isBreedingItem","randomizeAttributes","createBaseChestedHorseAttributes","createBaseHorseAttributes","getDefaultDimensions","getInventoryColumns"):continue
        rows=exact(c,n,args,alias)
        print("EQUINE_PRECISE_FACT",name,n,args,json.dumps(members(rows,c),sort_keys=True,separators=(",",":")))
print("EQUINE_CHEST_SOURCE_OK no_media=1")

# Type admission: classify pair checks and offspring registry references;
# do not use inherited methods of an unrelated class with alias collisions.
def types(rs):
    out=set()
    for op,t in rs:
        if op not in ("instanceof","checkcast"):continue
        a=re.search(r"// class ([\w/$]+)",t)
        if a and a.group(1) in rev:out.add(rev[a.group(1)].rsplit(".",1)[-1])
    return out
for name in ("Horse","Donkey"):
    c=prefix+name
    mate=exact(c,"canMate","net.minecraft.world.entity.animal.Animal")
    off_args=next(a for n,a,o in methods[c] if n=="getBreedOffspring")
    off=exact(c,"getBreedOffspring",off_args)
    found=types(mate); offs=types(off)
    assert {"Horse","Donkey"}.issubset(found),found
    print("EQUINE_PAIR_FACT",name,"types="+",".join(sorted(found)),"offspring_type_test="+",".join(sorted(offs)))
    print("EQUINE_OFFSPRING_FACT",name,json.dumps(members(off,c)["fields"]))
assert not any(n=="canMate" for n,a,o in methods[prefix+"Mule"])
abstract_mate=exact(h,"canMate","net.minecraft.world.entity.animal.Animal")
assert any(o=="iconst_0" for o,v in abstract_mate) and not any(o=="iconst_1" for o,v in abstract_mate)
print("EQUINE_MULE_STERILE_FACT inherited_false=1")
# Check inherited life gates via exact name and descriptor candidate mapping.
parent=exact(h,"canParent","")
entities=["net.minecraft.world.entity.Entity","net.minecraft.world.entity.LivingEntity","net.minecraft.world.entity.AgeableMob","net.minecraft.world.entity.animal.Animal",h,ch]
def actual_alias_fact(rs,classes,n):
    found=[]
    for cl in classes:
        for name,args,alias in methods.get(cl,[]):
            if name!=n:continue
            pre="("+"".join(desc(x) for x in args.split(",") if x)+")"
            for op,v in rs:
                if not op.startswith("invoke"):continue
                a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):(\([^)]*\).+)$",v.strip())
                if a and a.group(2)==alias and a.group(3).startswith(pre) and (not a.group(1) or rev.get(a.group(1)) in entities):found.append(cl.rsplit(".",1)[-1]+"."+name)
    return sorted(set(found))
print("EQUINE_PARENT_ELIGIBILITY_FACT",json.dumps({n:actual_alias_fact(parent,entities,n) for n in ["isTamed","isBaby","isVehicle","isPassenger","getHealth","getMaxHealth","isInLove"]}))
print("EQUINE_CHEST_AGE_FACT",json.dumps({n:actual_alias_fact(inter,entities,n) for n in ["isTamed","isBaby","isVehicle","isPassenger","isFood"]}))
print("EQUINE_BREED_SOURCE_OK no_media=1")

# Factual server container slot layout, shift move ranges and restrictions.
menu="net.minecraft.world.inventory.HorseInventoryMenu"
assert menu in classes
def bytecode_ctor(c,args):
    # Match class constructor name printed by javap (not <init> alias).
    alias=classes[c].rsplit(".",1)[-1]
    prefix="("+"".join(desc(a) for a in args.split(",") if a)+")"
    rawout=subprocess.run(["javap","-p","-c","-s","-classpath",str(inner),classes[c]],check=True,capture_output=True,text=True).stdout
    pending=False;active=False;out=[]
    for line in rawout.splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            if active:break
            pending=bool(re.search(r"\b"+re.escape(alias)+r"\(",line))
        elif pending and line.strip().startswith("descriptor:"):
            active=line.strip().split(" ",1)[1].startswith(prefix);pending=False
        elif active:
            a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
            if a:out.append(a.groups())
    return out
ctors=[];active_ctor=False
for line in raw.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):
        active_ctor=line.startswith(menu+" -> ")
    elif active_ctor:
        m=re.search(r"<init>\(([^)]*)\).* -> (\S+)$",line)
        if m:ctors.append(m.group(1))
ctors=list(dict.fromkeys(ctors))
assert ctors
for args in ctors:
    rows=bytecode_ctor(menu,args)
    assert rows
    print("EQUINE_MENU_CTOR_FACT",args,json.dumps(members(rows,menu),sort_keys=True,separators=(",",":")))
    numbers=[]
    for op,v in rows:
        if op.startswith("iconst_"):numbers.append(int(op.removeprefix("iconst_")) if op!="iconst_m1" else -1)
        elif op in ("bipush","sipush"):numbers.append(int(v.strip()))
    print("EQUINE_MENU_COORDINATE_CONSTANTS",json.dumps(sorted(set(numbers))))
for n,args,alias in methods[menu]:
    if n not in ("quickMoveStack","stillValid","removed"):continue
    rows=exact(menu,n,args,alias)
    print("EQUINE_MENU_TRANSFER_FACT",n,json.dumps(members(rows,menu),sort_keys=True,separators=(",",":")))
print("EQUINE_MENU_SOURCE_OK no_media=1")

# Verify actual move direction booleans on the real native menu.
abstract_menu="net.minecraft.world.inventory.AbstractContainerMenu"
quick_args=next(a for n,a,o in methods[menu] if n=="quickMoveStack")
quick=exact(menu,"quickMoveStack",quick_args)
calls=call_to(quick,abstract_menu,"moveItemStackTo","net.minecraft.world.item.ItemStack,int,int,boolean")
assert calls
directions=[]
for i,_,_ in calls:
    prev=quick[i-1][0]
    assert prev in ("iconst_0","iconst_1"),prev
    directions.append(prev=="iconst_1")
assert directions[0] and any(not x for x in directions[1:]),directions
print("EQUINE_MENU_MOVE_DIRECTIONS_FACT",json.dumps(directions),"first_animal_to_player_reverse=1")
# Active armor slot belongs to its own container and checks the horse type;
# report slot subclass methods only, no implementation.
for c in sorted(classes):
    if not c.startswith(menu+"$"):continue
    for n,args,alias in methods.get(c,[]):
        if n not in ("isActive","mayPlace","getMaxStackSize"):continue
        rs=exact(c,n,args,alias)
        print("EQUINE_MENU_SLOT_ELIGIBILITY_FACT",c.rsplit("$",1)[-1],n,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
print("EQUINE_MENU_PRECISE_OK no_media=1")

# Complete creature weight intervals for concrete donkey biomes and
# native animal eligibility facts. Only data facts, not a decompiled implementation.
with zipfile.ZipFile(inner) as z:
    intervals=[]
    for path in sorted(z.namelist()):
        if not(path.startswith("data/minecraft/worldgen/biome/") and path.endswith(".json")):continue
        d=json.loads(z.read(path));rows=d["spawners"].get("creature",[])
        total=sum(row["weight"] for row in rows);offset=0
        for row in rows:
            if row["type"]=="minecraft:donkey":
                intervals.append([path.rsplit("/",1)[-1][:-5],total,offset,offset+row["weight"],row["minCount"],row["maxCount"]])
            offset+=row["weight"]
    print("DONKEY_CREATURE_INTERVALS_FACT",json.dumps(intervals,separators=(",",":")))
    assert len(intervals)==6,intervals
    for path in sorted(z.namelist()):
        if path.endswith("/animals_spawnable_on.json"):
            print("DONKEY_SUPPORT_TAG_FACT",json.dumps(json.loads(z.read(path))["values"]))
animal="net.minecraft.world.entity.animal.Animal"
for n,args,alias in methods[animal]:
    if n not in ("checkAnimalSpawnRules","isBrightEnoughToSpawn"):continue
    rs=exact(animal,n,args,alias)
    print("DONKEY_ANIMAL_SITE_FACT",n,json.dumps(members(rs,animal),sort_keys=True,separators=(",",":")))
age="net.minecraft.world.entity.AgeableMob"
for n,args,alias in methods[age]:
    if n!="finalizeSpawn":continue
    rs=exact(age,n,args,alias)
    print("DONKEY_GROUP_AGE_FACT",n,json.dumps(members(rs,age),sort_keys=True,separators=(",",":")))
print("DONKEY_NATURAL_SOURCE_OK no_media=1")

# Donkey inherits the actual AbstractHorse group data and base chested
# randomization; identify probability and bounded health draws from mapped
# facts without reconstructing the implementation.
assert not any(n=="finalizeSpawn" for n,a,o in methods[prefix+"Donkey"])
assert not any(n=="finalizeSpawn" for n,a,o in methods[ch])
fargs=next(a for n,a,o in methods[h] if n=="finalizeSpawn")
fr=exact(h,"finalizeSpawn",fargs)
assert any("// float 0.2f" in v for o,v in fr)
group=age+"$AgeableMobGroupData"
assert any(o=="new" and re.search(r"// class "+re.escape(classes[group].replace(".","/"))+r"$",v.strip()) for o,v in fr)
print("DONKEY_GROUP_CHANCE_FACT inherited_abstract_horse=1 chance_f32=0.2")
bright_args=next(a for n,a,o in methods[animal] if n=="isBrightEnoughToSpawn")
bright=exact(animal,"isBrightEnoughToSpawn",bright_args)
assert any(o=="bipush" and v.strip()=="8" for o,v in bright)
print("DONKEY_BRIGHTNESS_POLARITY_FACT",json.dumps([o for o,v in bright if o.startswith("if")]))
print("DONKEY_SOURCE_GROUP_OK no_media=1")

# Factual mount attachment registry only. No client code or media.
window=[];attachments={}
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[etype]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-100:]
    if op!="putstatic":continue
    a=re.search(r"// Field (\w+):",t)
    if a and a.group(1) in aliases:
        name=aliases[a.group(1)]
        facts=[]
        for meth,args,alias in methods[builder]:
            if "attachment" not in meth.lower() and "riding" not in meth.lower():continue
            for i,(op,t) in enumerate(window):
                if not op.startswith("invoke") or not re.search(r"// Method "+re.escape(classes[builder].replace(".","/"))+r"\."+re.escape(alias)+r":",t):continue
                descriptor=t.strip().split(":")[-1]
                if not descriptor.startswith("("+ "".join(desc(x) for x in args.split(",") if x)+")"):continue
                vals=[number(o,v) for o,v in window[max(0,i-14):i] if number(o,v) is not None]
                facts.append([meth,args,vals])
        attachments[name]=facts
    window=[]
print("EQUINE_MOUNT_ATTACHMENTS_FACT",json.dumps(attachments,sort_keys=True))
for c in ["net.minecraft.world.entity.EntityAttachment","net.minecraft.world.entity.EntityAttachment$Fallback","net.minecraft.world.entity.EntityAttachments","net.minecraft.world.entity.EntityDimensions", "net.minecraft.world.entity.Entity",h,ch]:
    if c not in classes:continue
    for n,args,alias in methods.get(c,[]):
        if n not in ("getDefaultDimensions","getPassengerRidingPosition","getVehicleAttachmentPoint","getPassengerAttachmentPoint","get","scale","createDefault","withAttachments","positionRider","getRiddenSpeed","isSaddleable"):continue
        rs=exact(c,n,args,alias)
        print("EQUINE_MOUNT_METHOD_FACT",c.rsplit(".",1)[-1],n,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
print("EQUINE_MOUNT_SOURCE_OK no_media=1")

# The passengerAttachments float[] is built immediately before the call.
# Distinguish its values from unrelated name tag/eye offsets nearby.
window=[];precise={}
pass_alias=next(o for n,a,o in methods[builder] if n=="passengerAttachments" and a=="float[]")
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[etype]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
    if not a:continue
    op,t=a.groups();window.append((op,t));window=window[-100:]
    if op!="putstatic":continue
    a=re.search(r"// Field (\w+):",t)
    if a and a.group(1) in aliases:
        calls=[i for i,(o,v) in enumerate(window) if o.startswith("invoke") and re.search(r"// Method "+re.escape(classes[builder].replace(".","/"))+r"\."+re.escape(pass_alias)+r":\(\[F\)",v)]
        assert len(calls)==1,(aliases[a.group(1)],calls)
        i=calls[0];arr=max(j for j in range(i) if window[j][0]=="newarray" and "float" in window[j][1])
        values=[]
        for j in range(arr+1,i):
            if window[j][0]=="fastore":
                v=number(*window[j-1]);assert v is not None
                values.append(v)
        assert len(values)==1,(aliases[a.group(1)],values)
        precise[aliases[a.group(1)]]=values[0]
    window=[]
assert len(precise)==5
print("EQUINE_PRECISE_PASSENGER_Y_FACT",json.dumps(precise,sort_keys=True))
for c in ["net.minecraft.world.entity.EntityAttachment","net.minecraft.world.entity.EntityAttachment$Fallback","net.minecraft.world.entity.EntityAttachments","net.minecraft.world.entity.EntityDimensions","net.minecraft.world.entity.Entity","net.minecraft.world.entity.player.Player"]:
    if c not in classes:continue
    for n,args,alias in methods.get(c,[]):
        if n not in ("getDefaultPassengerAttachmentPoint","getVehicleAttachmentPoint","getPassengerRidingPosition","getPassengerAttachmentPoint","createDefault","getDefaultDimensions") and not n.startswith("lambda$static$"):continue
        rs=exact(c,n,args,alias)
        print("EQUINE_RIDER_OFFSET_FACT",c.rsplit(".",1)[-1],n,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
print("EQUINE_PRECISE_MOUNT_SOURCE_OK no_media=1")

# Factual skeleton trap horse lifecycle/rider spawns, no assets.
trap=[c for c in classes if c.endswith(".SkeletonTrapGoal")]
assert len(trap)==1,trap
trap=trap[0]
sk=prefix+"SkeletonHorse"
for c in [trap,sk]:
    for n,args,alias in methods[c]:
        if n not in ("canUse","tick","aiStep","setTrap","isTrap","createHorse","createSkeleton","finalizeSpawn","mobInteract","addAdditionalSaveData","readAdditionalSaveData"):continue
        rs=exact(c,n,args,alias)
        print("SKELETON_TRAP_METHOD_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
        if c==trap:
            print("SKELETON_TRAP_CALL_FACT",n,json.dumps(calls_exact(rs,c),separators=(",",":")))
level="net.minecraft.server.level.ServerLevel"
for n,args,alias in methods[level]:
    if n!="tickChunk":continue
    rs=exact(level,n,args,alias)
    f=members(rs,level)
    print("SKELETON_TRAP_WEATHER_FACT",json.dumps({"fields":[x for x in f["fields"] if any(k in x.lower() for k in ("skeleton","lightning","trap","weather","mob","thunder"))],"constants":f["constants"],"calls":[x for x in f["calls"] if any(k in x.lower() for k in ("difficulty","trap","lightning","thunder","spawn","random","create","rule"))]},sort_keys=True,separators=(",",":")))
print("SKELETON_TRAP_SOURCE_OK no_media=1")

# Resolve expiry post-increment, exact nearby predicate and rider equipment
# factual transfer without printing bytecode or external media.
ai=exact(sk,"aiStep","")
expiry=[(i,op) for i,(op,v) in enumerate(ai) if op=="sipush" and v.strip()=="18000"]
assert len(expiry)==1
i=expiry[0][0];print("SKELETON_TRAP_EXPIRY_FACT",json.dumps({"next_compare":ai[i+1][0],"increment_before":any(o=="iadd" for o,v in ai[:i]),"writes_counter_before":any(o=="putfield" for o,v in ai[:i])}))
near=exact(trap,"canUse","")
# Level inherits EntityGetter hasNearbyAlivePlayer; check exact owner candidates.
for c in ["net.minecraft.world.level.EntityGetter","net.minecraft.world.level.Level","net.minecraft.server.level.ServerLevel"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("hasNearbyAlivePlayer","getNearestPlayer"):continue
        rs=exact(c,n,args,alias)
        comparisons=[o for o,v in rs if o.startswith("if") or o in ("dcmpg","dcmpl")]
        print("SKELETON_NEARBY_SOURCE_FACT",c.rsplit(".",1)[-1],n,args,json.dumps({"constants":members(rs,c)["constants"],"calls":members(rs,c)["calls"],"comparisons":comparisons},separators=(",",":")))
for n,args,alias in methods[trap]:
    if n!="enchant":continue
    rs=exact(trap,n,args,alias)
    print("SKELETON_TRAP_ENCHANT_FACT",json.dumps(members(rs,trap),sort_keys=True,separators=(",",":")))
    print("SKELETON_TRAP_ENCHANT_CALL_FACT",json.dumps(calls_exact(rs,trap),separators=(",",":")))
print("SKELETON_TRAP_PRECISE_OK no_media=1")

# Which integer is compared: post-increment retains the old value,
# pre-increment retains the new value. Record only operand-order facts.
i=expiry[0][0];writes=[j for j in range(i) if ai[j][0]=="putfield"]
assert writes
last=writes[-1];nearops=[o for o,v in ai[max(0,last-8):last]]
dups=[j for j,o in enumerate(nearops) if o=="dup_x1"]
adds=[j for j,o in enumerate(nearops) if o=="iadd"]
assert dups and adds
print("SKELETON_TRAP_COUNTER_ORDER_FACT",json.dumps({"old_compared":dups[-1]<adds[-1],"less_than_continues":ai[i+1][0]=="if_icmplt"}))
# The conditional nearby source contains actual selector fields and dcmp/ifge.
eg="net.minecraft.world.level.EntityGetter"
nearby=exact(eg,"hasNearbyAlivePlayer","double,double,double,double")
fields_near=members(nearby,eg)["fields"]
print("SKELETON_NEARBY_SELECTORS_FACT",json.dumps(fields_near))
assert any(o=="ifge" for o,v in nearby)
# Fact-only recipe/provider metadata, no assets or protected audio.
with zipfile.ZipFile(inner) as z:
    for path in sorted(z.namelist()):
        if path.endswith("/mob_spawn_equipment.json") or path.endswith("/mob_spawn_equipment_enchantments.json"):
            d=json.loads(z.read(path))
            print("SKELETON_ENCHANT_PROVIDER_FACT",path.rsplit("/",1)[-1],json.dumps(d,separators=(",",":")))
print("SKELETON_TRAP_COUNTER_SOURCE_OK no_media=1")

# Server-side mob equipment enchantments: exact provider cost and relevant
# tag entries, no content assets, no music. Output data facts only.
with zipfile.ZipFile(inner) as z:
    def data(key):return json.loads(z.read("data/minecraft/"+key+".json"))
    def tag(kind,name,seen=None):
        seen=set() if seen is None else seen
        if (kind,name) in seen:return set()
        seen=seen|{(kind,name)}
        try:rows=data("tags/"+kind+"/"+name)["values"]
        except KeyError:return set()
        out=set()
        for row in rows:
            row=row if isinstance(row,str) else row["id"]
            if row.startswith("#minecraft:"):out|=tag(kind,row[11:],seen)
            elif row.startswith("minecraft:"):out.add(row[10:])
        return out
    names=tag("enchantment","on_mob_spawn_equipment")
    print("TRAP_ENCHANT_TAG_FACT",json.dumps(sorted(names)))
    for n in sorted(names):
        try:d=data("enchantment/"+n)
        except KeyError:continue
        supported=d.get("primary_items",d.get("supported_items",[]))
        supported=[supported] if isinstance(supported,str) else supported
        items=set()
        for v in supported:
            if v.startswith("#minecraft:"):items|=tag("item",v[11:])
            elif v.startswith("minecraft:"):items.add(v[10:])
        if not({"bow","iron_helmet"}&items):continue
        print("TRAP_RELEVANT_ENCHANT_FACT",n,json.dumps({k:d.get(k) for k in ("weight","max_level","min_cost","max_cost","exclusive_set","primary_items","supported_items")},sort_keys=True,separators=(",",":")),"applies="+",".join(sorted({"bow","iron_helmet"}&items)))
for c in [x for x in classes if x.endswith(".ByCostWithDifficulty")]:
    for n,args,alias in methods[c]:
        if n!="enchant":continue
        rs=exact(c,n,args,alias);print("TRAP_PROVIDER_METHOD_FACT",c.rsplit(".",1)[-1],json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
helper="net.minecraft.world.item.enchantment.EnchantmentHelper"
for n,args,alias in methods[helper]:
    if n not in ("selectEnchantment","getAvailableEnchantmentResults","filterCompatibleEnchantments"):continue
    rs=exact(helper,n,args,alias);print("TRAP_ENCHANT_SELECTOR_FACT",n,args,json.dumps(members(rs,helper),sort_keys=True,separators=(",",":")))
print("TRAP_PROVIDER_SOURCE_OK no_media=1")

# Resolve source facts for the native trap rider's initial movement and damage
# state, and the actual selected provider implementation. No bytecode output.
for c in sorted(classes):
    if "enchant" in c.lower() and ("difficulty" in c.lower() or "bycost" in c.lower()):
        for n,args,alias in methods.get(c,[]):
            if n!="enchant":continue
            rs=exact(c,n,args,alias)
            print("TRAP_PROVIDER_COST_FACT",c.rsplit(".",1)[-1],args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
            print("TRAP_PROVIDER_CALL_FACT",json.dumps(calls_exact(rs,c),separators=(",",":")))
            # Ordered operations around calls, only arithmetic and conversions.
            print("TRAP_PROVIDER_ARITHMETIC_FACT",json.dumps([o for o,t in rs if o in ("imul","iadd","fmul","fadd","f2i","d2i","i2f","i2d","dmul","dadd")]))
random="net.minecraft.util.RandomSource"
for n,args,alias in methods[random]:
    if n=="triangle":
        rs=exact(random,n,args,alias)
        print("TRAP_TRIANGLE_FACT",args,json.dumps(members(rs,random),sort_keys=True,separators=(",",":")),json.dumps([o for o,t in rs if o in ("dsub","dmul","dadd","fsub","fmul","fadd")]))
living="net.minecraft.world.entity.LivingEntity"
for n,args,alias in methods[living]:
    if n not in ("hurt","baseTick","aiStep"):continue
    rs=exact(living,n,args,alias);f=members(rs,living)
    fl=[x for x in f["fields"] if any(k in x.lower() for k in ("hurt","invulner","damage"))]
    print("TRAP_LIVING_DAMAGE_FACT",n,args,json.dumps({"fields":fl,"constants":f["constants"],"calls":[x for x in f["calls"] if any(k in x.lower() for k in ("hurt","invulner","damage"))]},sort_keys=True,separators=(",",":")))
    if n=="hurt":
        # Distinguish the timer compare from actual invulnerability by
        # recording whether lastHurt is read before the damage call.
        print("TRAP_LIVING_DAMAGE_ORDER_FACT",json.dumps({"has_last_hurt":any("lastHurt" in x for x in fl),"has_invulnerability_time":any("invulnerableTime" in x for x in fl),"has_damage_cooldown_bypass":any("BYPASSES_COOLDOWN" in x for x in fl),"comparison_count":sum(o in ("fcmpl","fcmpg","if_icmpge","if_icmple") for o,t in rs)}))
for c in [x for x in classes if x.endswith(".AbstractSkeleton")]:
    for n,args,alias in methods[c]:
        if n not in ("aiStep","populateDefaultEquipmentSlots","populateDefaultEquipmentEnchantments","performRangedAttack"):continue
        rs=exact(c,n,args,alias);print("TRAP_SKELETON_EQUIPMENT_FACT",n,args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
print("TRAP_MOVEMENT_DAMAGE_SOURCE_OK no_media=1")

# Additional facts for the exact weather admission and equipment cost. No
# external client/assets, no reproduction of mapped method bodies.
for c in ["net.minecraft.world.DifficultyInstance","net.minecraft.world.level.Level","net.minecraft.server.level.ServerLevel","net.minecraft.util.Mth"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("calculateDifficulty","getEffectiveDifficulty","getSpecialMultiplier","findLightningTargetAround","isRainingAt","randomBetweenInclusive"):continue
        rs=exact(c,n,args,alias);f=members(rs,c)
        print("TRAP_WEATHER_DIFFICULTY_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(f,sort_keys=True,separators=(",",":")))
        print("TRAP_WEATHER_DIFFICULTY_CALLS",n,json.dumps(calls_exact(rs,c),separators=(",",":")))
        if n=="getSpecialMultiplier":
            print("TRAP_DIFFICULTY_MULTIPLIER_FACT",json.dumps([x for x in f["constants"] if x.startswith(("fconst","dconst")) or x.endswith("f")]))
# Identify ordered tag values including nested tags (no asset data).
with zipfile.ZipFile(inner) as z:
    def ordered_tag(kind,name,seen=None):
        seen=set() if seen is None else seen
        assert (kind,name) not in seen
        seen=seen|{(kind,name)}
        rows=json.loads(z.read("data/minecraft/tags/"+kind+"/"+name+".json"))["values"]
        result=[]
        for row in rows:
            row=row if isinstance(row,str) else row["id"]
            if row.startswith("#minecraft:"):result.extend(ordered_tag(kind,row[11:],seen))
            elif row.startswith("minecraft:"):result.append(row[10:])
        return list(dict.fromkeys(result))
    order=ordered_tag("enchantment","on_mob_spawn_equipment")
    print("TRAP_ENCHANT_ORDER_FACT",json.dumps(order,separators=(",",":")))
    relevant={"aqua_affinity","blast_protection","fire_protection","flame","infinity","power","projectile_protection","protection","punch","respiration","unbreaking"}
    print("TRAP_RELEVANT_ENCHANT_ORDER_FACT",json.dumps([v for v in order if v in relevant]))
# Native selector arithmetic facts: derive enchantability draw ranges and
# loop threshold from actual numeric constants, not a copied implementation.
select_args=next(a for n,a,o in methods[helper] if n=="selectEnchantment")
rs=exact(helper,"selectEnchantment",select_args)
print("TRAP_ENCHANT_RNG_CALL_FACT",json.dumps(calls_exact(rs,helper),separators=(",",":")))
print("TRAP_ENCHANT_ARITHMETIC_FACT",json.dumps([o for o,t in rs if o in ("iadd","isub","idiv","fadd","fsub","fmul","i2f","f2i","ishr","if_icmpge","if_icmpgt","if_icmple","if_icmplt")]))
print("TRAP_WEATHER_ENCHANT_PRECISE_OK no_media=1")

# Ordered factual storm call sequence and rod radius, plus default native
# enchantability operands. Only numeric/member facts, never disassembly.
for n,args,alias in methods[level]:
    if n not in ("tickChunk","findLightningRod"):continue
    rows=exact(level,n,args,alias)
    print("TRAP_STORM_ORDER_FACT",n,args,json.dumps(calls_exact(rows,level),separators=(",",":")))
    print("TRAP_STORM_CONSTANT_FACT",n,json.dumps(members(rows,level)["constants"]))
for c in ["net.minecraft.world.item.Item","net.minecraft.world.item.BowItem","net.minecraft.world.item.ArmorItem","net.minecraft.world.entity.Mob","net.minecraft.world.entity.monster.Monster"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("getEnchantmentValue","isSunBurnTick"):continue
        rows=exact(c,n,args,alias)
        print("TRAP_GEAR_VALUE_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(members(rows,c),sort_keys=True,separators=(",",":")))
        print("TRAP_GEAR_VALUE_CALL_FACT",json.dumps(calls_exact(rows,c),separators=(",",":")))
# Iron helmet material's numeric registration parameters, tied to the
# specific named registry entry.
am="net.minecraft.world.item.ArmorMaterials"
if am in classes:
    window=[]
    alias=next((o for _,n,o in fields.get(am,[]) if n=="IRON"),None)
    for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[am]],check=True,capture_output=True,text=True).stdout.splitlines():
        match=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
        if not match:continue
        op,t=match.groups();window.append((op,t));window=window[-70:]
        if op=="putstatic" and alias and re.search(r"// Field "+re.escape(alias)+r":",t):
            print("TRAP_IRON_MATERIAL_FACT",json.dumps(members(window,am),sort_keys=True,separators=(",",":")))
            break
print("TRAP_STORM_GEAR_PRECISE_OK no_media=1")

# BowItem inherits its enchantability; inspect the actual declaring weapon
# parent and the registered bow constructor. Select iron registration only
# after the previous putstatic, not a multi-entry window.
for c in sorted(classes):
    if c.startswith("net.minecraft.world.item.") and any(k in c for k in ("ProjectileWeaponItem","BowItem","CrossbowItem")):
        for n,args,alias in methods.get(c,[]):
            if n!="getEnchantmentValue":continue
            rows=exact(c,n,args,alias)
            print("TRAP_BOW_ENCHANTABILITY_FACT",c.rsplit(".",1)[-1],json.dumps(members(rows,c),sort_keys=True,separators=(",",":")))
if am in classes:
    alias=next(o for _,n,o in fields[am] if n=="IRON")
    window=[]
    for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[am]],check=True,capture_output=True,text=True).stdout.splitlines():
        match=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
        if not match:continue
        op,t=match.groups();window.append((op,t))
        if op=="putstatic":
            if re.search(r"// Field "+re.escape(alias)+r":",t):
                print("TRAP_IRON_MATERIAL_PRECISE_FACT",json.dumps(members(window,am),sort_keys=True,separators=(",",":")))
                break
            window=[]
print("TRAP_GEAR_ENCHANTABILITY_SOURCE_OK no_media=1")

# Establish order of slots at the two enchant provider calls; output
# mapped slot names only, not instructions.
rs=exact(trap,"createSkeleton","net.minecraft.world.DifficultyInstance,net.minecraft.world.entity.animal.horse.AbstractHorse")
slot_class="net.minecraft.world.entity.EquipmentSlot"
slot_names={o:n for _,n,o in fields[slot_class]}
last=None;slot_order=[]
for op,t in rs:
    if op=="getstatic":
        a=re.search(r"// Field "+re.escape(classes[slot_class].replace(".","/"))+r"\.(\w+):",t)
        if a:last=slot_names.get(a.group(1))
    if op.startswith("invoke"):
        a=re.search(r"// Method (?:[\w/$]+\.)?(\w+):",t)
        if a:
            if any(n=="enchant" and a.group(1)==alias and t.strip().split(":")[-1].startswith("("+ "".join(desc(v) for v in args.split(",") if v)+")") for n,args,alias in methods[trap]):
                slot_order.append(last)
assert len(slot_order)==2 and set(slot_order)=={"HEAD","MAINHAND"},slot_order
print("TRAP_EQUIPMENT_SLOT_ORDER_FACT",json.dumps(slot_order))
print("TRAP_EQUIPMENT_SLOT_SOURCE_OK no_media=1")

# Resolve inherited timer fields and sunlight method calls to factual
# member names; confirm damage threshold/last amount instead of treating
# 60 ticks as unconditional immunity.
entity="net.minecraft.world.entity.Entity"
inv_alias=next(o for _,n,o in fields[entity] if n=="invulnerableTime")
last_alias=next(o for _,n,o in fields[living] if n=="lastHurt")
hurtargs=next(a for n,a,o in methods[living] if n=="hurt")
rows=exact(living,"hurt",hurtargs)
timers=[]
for i,(op,t) in enumerate(rows):
    if op not in ("getfield","putfield"):continue
    match=re.search(r"// Field (?:[\w/$]+\.)?(\w+):",t)
    if not match:continue
    if match.group(1)==inv_alias:timers.append(["invulnerableTime",op,[o for o,v in rows[i+1:i+7] if o.startswith("if") or o in ("fcmpl","fcmpg","fsub")]])
    if match.group(1)==last_alias:timers.append(["lastHurt",op,[o for o,v in rows[i+1:i+7] if o.startswith("if") or o in ("fcmpl","fcmpg","fsub")]])
print("TRAP_COOLDOWN_FIELD_ORDER_FACT",json.dumps(timers,separators=(",",":")))
for c in [entity,living]:
    for n,args,alias in methods.get(c,[]):
        if n!="baseTick":continue
        rs=exact(c,n,args,alias)
        selected=[o for o,t in rs if o in ("getfield","putfield") and re.search(r"// Field (?:[\w/$]+\.)?"+re.escape(inv_alias)+r":",t)]
        if selected:print("TRAP_COOLDOWN_TICK_FACT",c.rsplit(".",1)[-1],json.dumps(selected))
mob="net.minecraft.world.entity.Mob";rs=exact(mob,"isSunBurnTick","")
sun_calls=[]
for op,t in rs:
    if not op.startswith("invoke"):continue
    a=re.search(r"// (?:Method|InterfaceMethod) (?:([\w/$]+)\.)?([\w$]+):",t)
    if not a:continue
    for c in [rev.get(a.group(1),mob),mob,living,entity,"net.minecraft.world.level.Level"]:
        for n,args,alias in methods.get(c,[]):
            if alias==a.group(2) and t.strip().split(":")[-1].startswith("("+ "".join(desc(v) for v in args.split(",") if v)+")") and n not in sun_calls:sun_calls.append(n)
print("TRAP_SUN_ORDER_FACT",json.dumps(sun_calls))
print("TRAP_COOLDOWN_SUN_SOURCE_OK no_media=1")

# Source cold-save facts: timer vs persistent entity flags, exact selected
# combat arithmetic and unbreaking durability hooks. Facts only.
for c in [entity,living,sk]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("addAdditionalSaveData","readAdditionalSaveData","saveWithoutId","load"):continue
        if c==entity and n in ("addAdditionalSaveData","readAdditionalSaveData"):continue # abstract Entity declarations, no body
        rs=exact(c,n,args,alias);f=members(rs,c)
        timer_ops=[o for o,t in rs if o in ("getfield","putfield") and re.search(r"// Field (?:[\w/$]+\.)?"+re.escape(inv_alias)+r":",t)]
        last_ops=[o for o,t in rs if o in ("getfield","putfield") and re.search(r"// Field (?:[\w/$]+\.)?"+re.escape(last_alias)+r":",t)]
        print("TRAP_COLD_COOLDOWN_FACT",c.rsplit(".",1)[-1],n,args,json.dumps({"keys":f["keys"],"invulnerableTime":timer_ops,"lastHurt":last_ops},separators=(",",":")))
for c in ["net.minecraft.world.damagesource.CombatRules",living,"net.minecraft.world.item.ItemStack"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("getDamageAfterAbsorb","getDamageAfterMagicAbsorb","getDamageAfterArmorAbsorb","getDamageAfterMagicAbsorb","hurtArmor","hurtHelmet","actuallyHurt","hurtAndBreak","hurt"):continue
        rs=exact(c,n,args,alias)
        print("TRAP_COMBAT_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
        if c.endswith("CombatRules"):print("TRAP_COMBAT_ARITHMETIC_FACT",n,json.dumps([o for o,t in rs if o in ("fadd","fsub","fdiv","fmul","f2i","i2f")]))
for c in sorted(classes):
    if c.endswith(".EnchantedCountIncrease") or c.endswith(".RemoveBinomial"):
        for n,args,alias in methods.get(c,[]):
            if n not in ("process",):continue
            print("TRAP_DURABILITY_SOURCE_FACT",c.rsplit(".",1)[-1],n,json.dumps(members(exact(c,n,args,alias),c),sort_keys=True,separators=(",",":")))
print("TRAP_COLD_COMBAT_SOURCE_OK no_media=1")

# Exact relevant gameplay effect metadata for the typed native weapon and
# helmet. No assets or full data pack copied. Report selected factual fields.
for c in [living,mob,"net.minecraft.world.entity.monster.Monster","net.minecraft.world.entity.monster.AbstractSkeleton","net.minecraft.world.entity.monster.Skeleton",h,sk]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("hurtArmor","hurtHelmet","hurt","dropCustomDeathLoot","dropEquipment","getEquipmentDropChance"):continue
        if n=="hurt" and c==living:continue
        rs=exact(c,n,args,alias);print("TRAP_EQUIPPED_DAMAGE_OVERRIDE_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
with zipfile.ZipFile(inner) as z:
    for name in ("protection","fire_protection","blast_protection","projectile_protection","power","punch","flame","respiration","aqua_affinity","unbreaking","infinity"):
        d=json.loads(z.read("data/minecraft/enchantment/"+name+".json"))
        for key,rows in d.get("effects",{}).items():
            if key not in ("minecraft:damage_protection","minecraft:damage","minecraft:knockback","minecraft:projectile_spawned","minecraft:ammo_use","minecraft:item_damage","minecraft:attributes","minecraft:location_changed","minecraft:tick"):continue
            if isinstance(rows,list):
                for row in rows:
                    if not isinstance(row,dict):continue
                    e=row.get("effect",{});cond=row.get("requirements",{})
                    print("TRAP_GEAR_EFFECT_FACT",name,key,json.dumps({"type":e.get("type"),"value":e.get("value"),"duration":e.get("duration"),"requirements":cond},separators=(",",":")))
arrow="net.minecraft.world.entity.projectile.AbstractArrow"
for c in [arrow,"net.minecraft.world.entity.monster.AbstractSkeleton","net.minecraft.world.item.BowItem"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("onHitEntity","doKnockback","getArrow","performRangedAttack","releaseUsing"):continue
        rs=exact(c,n,args,alias)
        print("TRAP_ARROW_EFFECT_SOURCE_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
print("TRAP_GEAR_EFFECT_SOURCE_OK no_media=1")

# Exact damage tag membership and source entity fire tick order. Report
# selected game-damage types only, never entire external data files.
with zipfile.ZipFile(inner) as z:
    def dmg_tag(name,seen=None):
        seen=set() if seen is None else seen
        if name in seen:return set()
        seen=seen|{name}
        try:values=json.loads(z.read("data/minecraft/tags/damage_type/"+name+".json"))["values"]
        except KeyError:return set()
        out=set()
        for v in values:
            v=v if isinstance(v,str) else v["id"]
            if v.startswith("#minecraft:"):out|=dmg_tag(v[11:],seen)
            elif v.startswith("minecraft:"):out.add(v[10:])
        return out
    names=("player_attack","mob_attack","arrow","on_fire","in_fire","lava","explosion","player_explosion","fall","magic","generic_kill","out_of_world")
    for name in ("bypasses_armor","bypasses_cooldown","bypasses_enchantments","bypasses_invulnerability","bypasses_effects","bypasses_resistance","is_fire","is_projectile","is_explosion"):
        selected=[x for x in names if x in dmg_tag(name)]
        print("TRAP_DAMAGE_TAG_FACT",name,json.dumps(selected))
for n,args,alias in methods[entity]:
    if n not in ("baseTick","igniteForSeconds","setRemainingFireTicks"):continue
    rs=exact(entity,n,args,alias);f=members(rs,entity)
    print("TRAP_ENTITY_FIRE_FACT",n,args,json.dumps({"constants":f["constants"],"fields":[x for x in f["fields"] if "fire" in x.lower()],"calls":[x for x in f["calls"] if any(k in x.lower() for k in ("fire","hurt","ignite","water"))]},separators=(",",":")))
for c in [arrow, "net.minecraft.world.entity.projectile.ProjectileUtil", "net.minecraft.world.entity.projectile.Projectile"]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("getMobArrow","shoot","setBaseDamage","addAdditionalSaveData","readAdditionalSaveData"):continue
        rs=exact(c,n,args,alias)
        print("TRAP_ARROW_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(members(rs,c),sort_keys=True,separators=(",",":")))
print("TRAP_FIRE_TAG_SOURCE_OK no_media=1")

# Exact numerical projectile base from a mob shot and spread, plus
# source discrete arrow drag/gravity and fire ordering. No client media.
for c in [arrow,"net.minecraft.world.entity.projectile.Projectile",entity,mob]:
    for n,args,alias in methods.get(c,[]):
        if n not in ("setBaseDamageFromMob","getMovementToShoot","getDefaultGravity","tick","isSunBurnTick","getLightLevelDependentMagicValue"):continue
        if n=="tick" and c!=arrow:continue
        rs=exact(c,n,args,alias);f=members(rs,c)
        print("TRAP_ARROW_MOTION_FACT",c.rsplit(".",1)[-1],n,args,json.dumps(f,sort_keys=True,separators=(",",":")))
        print("TRAP_ARROW_MOTION_ORDER_FACT",n,json.dumps(calls_exact(rs,c),separators=(",",":")))
print("TRAP_ARROW_BASE_MOTION_SOURCE_OK no_media=1")

# Equipment drop source facts: native slot ordering, default drop chance,
# recently-hit gate and two bounded durability draws. No copied code.
for n,args,alias in methods[mob]:
    if n not in ("dropCustomDeathLoot","setDropChance","setGuaranteedDrop","getEquipmentDropChance","setPersistenceRequired"):continue
    rs=exact(mob,n,args,alias)
    print("TRAP_GEAR_DROP_FACT",n,args,json.dumps(members(rs,mob),sort_keys=True,separators=(",",":")))
    if n=="dropCustomDeathLoot":
        print("TRAP_GEAR_DROP_ORDER_FACT",json.dumps(calls_exact(rs,mob),separators=(",",":")))
        print("TRAP_GEAR_DROP_ARITHMETIC_FACT",json.dumps([o for o,t in rs if o in ("isub","iadd","fsub","fadd","fcmpg","fcmpl","ifge","ifgt","ifle","iflt")]))
ctors=[]
for line in raw.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):active=line.startswith(mob+" -> ")
    elif active:
        a=re.search(r"<init>\(([^)]*)\).* -> (\S+)$",line)
        if a:ctors.append(a.group(1))
for args in list(dict.fromkeys(ctors)):
    rs=bytecode_ctor(mob,args);f=members(rs,mob)
    print("TRAP_MOB_DROP_DEFAULT_FACT",args,json.dumps({"constants":f["constants"],"fields":[x for x in f["fields"] if "DropChance" in x],"calls":[x for x in f["calls"] if "fill" in x.lower()]},separators=(",",":")))
print("TRAP_GEAR_DROP_SOURCE_OK no_media=1")

# Confirm the exact nested equipment durability numeric range and
# EquipmentSlot order, including the possible max-damage endpoint.
n="dropCustomDeathLoot";args=next(a for nn,a,o in methods[mob] if nn==n)
rows=exact(mob,n,args);calls=calls_exact(rows,mob)
print("TRAP_DROP_DURABILITY_COUNTS_FACT",json.dumps({"maxDamageCalls":sum(x[1]=="getMaxDamage" for x in calls),"boundedCalls":sum(x[1]=="nextInt" for x in calls),"clampOrMax":any("Math.max" in t or "Mth.clamp" in t for op,t in rows),"numeric":members(rows,mob)["constants"]}))
itemstack="net.minecraft.world.item.ItemStack"
for nn,aa,alias in methods[itemstack]:
    if nn not in ("setDamageValue","getDamageValue","isBroken"):continue
    rs=exact(itemstack,nn,aa,alias)
    print("TRAP_ITEM_DAMAGE_RANGE_FACT",nn,aa,json.dumps(members(rs,itemstack),sort_keys=True,separators=(",",":")))
slot_class="net.minecraft.world.entity.EquipmentSlot"
names={o:n for _,n,o in fields[slot_class] if n in ("MAINHAND","OFFHAND","FEET","LEGS","CHEST","HEAD","BODY")}
order=[]
for line in subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[slot_class]],check=True,capture_output=True,text=True).stdout.splitlines():
    a=re.search(r"\bputstatic\s+.*// Field (\w+):",line)
    if a and a.group(1) in names:order.append(names[a.group(1)])
print("TRAP_EQUIPMENT_ENUM_ORDER_FACT",json.dumps(order))
print("TRAP_DROP_DURABILITY_SOURCE_OK no_media=1")

# Source player-held gear actions: ammo/creative, bow charge and crit,
# exact durability and protection hooks. Report facts, not bytecode or assets.
bow="net.minecraft.world.item.BowItem"
weapon="net.minecraft.world.item.ProjectileWeaponItem"
player="net.minecraft.world.entity.player.Player"
inventory="net.minecraft.world.entity.player.Inventory"
helper="net.minecraft.world.item.enchantment.EnchantmentHelper"
for klass,names in [(bow,("releaseUsing","getPowerForTime","customArrow","use")),
                    (weapon,("draw","shoot","shootProjectile","getProjectile")),
                    (player,("getProjectile","hurtArmor","hurtHelmet","actuallyHurt","getDamageAfterArmorAbsorb")),
                    (inventory,("hurtArmor",)),
                    (helper,("processAmmoUse","processDurabilityChange","modifyDamageProtection","getDamageProtection","modifyKnockback")),
                    (arrow,("onHitEntity","doKnockback","tick","setCritArrow","getBaseDamage"))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        try:r=exact(klass,n,a,o)
        except AssertionError:
            print("TRAP_PLAYER_GEAR_ABSTRACT_FACT",klass.rsplit(".",1)[-1],n,a);continue
        f=members(r,klass)
        print("TRAP_PLAYER_GEAR_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(f,sort_keys=True,separators=(",",":")))
        print("TRAP_PLAYER_GEAR_ORDER_FACT",klass.rsplit(".",1)[-1],n,json.dumps(calls_exact(r,klass),separators=(",",":")))
        if n in ("getPowerForTime","releaseUsing","onHitEntity","hurtArmor"):
            print("TRAP_PLAYER_GEAR_NUMERIC_FACT",n,json.dumps([op for op,t in r if op in ("fadd","fsub","fmul","fdiv","iadd","isub","idiv","imul","f2i","i2f","d2i","l2i","ladd","ldiv","fcmpl","fcmpg")]))
with zipfile.ZipFile(inner) as z:
    for n in ("power","punch","flame","infinity","unbreaking","protection","projectile_protection","blast_protection","fire_protection","respiration","aqua_affinity"):
        e=json.loads(z.read("data/minecraft/enchantment/"+n+".json"))["effects"]
        print("TRAP_PLAYER_GEAR_EFFECT_TYPES_FACT",n,json.dumps(sorted(e.keys())))
print("TRAP_PLAYER_HELD_GEAR_SOURCE_OK no_media=1")

# Recent player-death credit is a transient source living-entity timer.
# Observe actual writes, decrement and loot boolean without emitting code.
credit_alias=next(o for _,n,o in fields[living] if n=="lastHurtByPlayerTime")
credit_obj_alias=next(o for _,n,o in fields[living] if n=="lastHurtByPlayer")
for n,args,alias in methods[living]:
    if n not in ("hurt","baseTick","tick","aiStep","dropAllDeathLoot","dropExperience","addAdditionalSaveData","readAdditionalSaveData","setLastHurtByPlayer","setLastHurtByMob"):continue
    rs=exact(living,n,args,alias)
    ops=[]
    for i,(op,t) in enumerate(rs):
        if op not in ("getfield","putfield"):continue
        a=re.search(r"// Field (?:[\w/$]+\.)?(\w+):",t)
        if not a or a.group(1) not in (credit_alias,credit_obj_alias):continue
        ops.append({"field":"timer" if a.group(1)==credit_alias else "player","access":op,
                    "preceding":[o for o,v in rs[max(0,i-5):i] if o.startswith("if") or o in ("bipush","iconst_0","iconst_1","isub","aconst_null")],
                    "following":[o for o,v in rs[i+1:i+6] if o.startswith("if") or o in ("isub","iconst_0","iconst_1","aconst_null")]})
    f=members(rs,living)
    print("TRAP_RECENT_CREDIT_FACT",n,args,json.dumps({"ops":ops,"constants":f["constants"],"calls":[v for v in f["calls"] if any(s in v for s in ("Player","Wolf","Loot","Experience","DamageSource"))]},separators=(",",":")))
print("TRAP_RECENT_CREDIT_SOURCE_OK no_media=1")

# Item tooltip order fact from source tag (only selected gear enchant names).
with zipfile.ZipFile(inner) as z:
    tag=json.loads(z.read("data/minecraft/tags/enchantment/tooltip_order.json"))["values"]
    selected={"protection","fire_protection","blast_protection","projectile_protection","respiration","aqua_affinity","unbreaking","power","punch","flame","infinity"}
    keys=[v.split(":",1)[1] for v in tag if isinstance(v,str) and v.startswith("minecraft:") and v.split(":",1)[1] in selected]
    assert set(keys)==selected,keys
    print("TRAP_GEAR_TOOLTIP_ORDER_FACT",json.dumps(keys))
print("TRAP_GEAR_TOOLTIP_SOURCE_OK no_media=1")

# Complete the player projectile admission/ordinary Infinity ammo and
# actual default generic arrow base. Selected facts only, no code/media.
for klass,names in [(weapon,("useAmmo","createProjectile","getDurabilityUse")),
    (bow,("shootProjectile",)),("net.minecraft.world.item.ArrowItem",("createArrow",)),
    ("net.minecraft.world.item.enchantment.Enchantment",("getFullname",)),
    ("net.minecraft.world.item.enchantment.ItemEnchantments",("addToTooltip",))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        try:rs=exact(klass,n,a,o)
        except AssertionError:continue
        print("TRAP_PLAYER_SHOT_ADMISSION_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("TRAP_PLAYER_SHOT_ADMISSION_ORDER",n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
for klass in [arrow,"net.minecraft.world.entity.projectile.Arrow"]:
    args_list=[]
    for line in raw.decode().splitlines():
        if line and not line[0].isspace() and not line.startswith("#"):active=line.startswith(klass+" -> ")
        elif active:
            a=re.search(r"<init>\(([^)]*)\).* -> (\S+)$",line)
            if a:args_list.append(a.group(1))
    for args in dict.fromkeys(args_list):
        rs=bytecode_ctor(klass,args);f=members(rs,klass)
        print("TRAP_PLAYER_ARROW_CTOR_FACT",klass.rsplit(".",1)[-1],args,json.dumps({"constants":f["constants"],"fields":[x for x in f["fields"] if any(t in x.lower() for t in ("damage","pickup","weapon","crit"))],"calls":f["calls"]},separators=(",",":")))
print("TRAP_PLAYER_SHOT_ADMISSION_SOURCE_OK no_media=1")

# Selected numeric effect parameters, not complete data records.
with zipfile.ZipFile(inner) as z:
    for name in ("unbreaking","respiration","aqua_affinity","fire_protection","blast_protection"):
        effects=json.loads(z.read("data/minecraft/enchantment/"+name+".json"))["effects"]
        for key in ("minecraft:item_damage","minecraft:attributes"):
            for row in effects.get(key,[]):
                e=row.get("effect",row)
                print("TRAP_HELD_NUMERIC_EFFECT_FACT",name,key,json.dumps({k:e.get(k) for k in ("type","chance","attribute","amount","operation") if k in e},separators=(",",":")))
# Preserve selected critical hit arithmetic before bounded random draw.
rs=exact(arrow,"onHitEntity",next(a for n,a,o in methods[arrow] if n=="onHitEntity"))
for i,(op,t) in enumerate(rs):
    if op.startswith("invoke") and "nextInt:" in t:
        print("TRAP_PLAYER_CRIT_DRAW_ARITHMETIC",json.dumps([o for o,v in rs[max(0,i-9):i] if o in ("iconst_1","iconst_2","idiv","iadd","iload","iload_1","iload_2","iload_3")]))
print("TRAP_HELD_NUMERIC_SOURCE_OK no_media=1")

# Helmet effects on actual player sources: drowning cadence and armor
# bypass, oxygen attribute, burn duration rounding, submerged speed.
for klass,names in [(living,("decreaseAirSupply","increaseAirSupply","baseTick","getDamageAfterArmorAbsorb","getDamageAfterMagicAbsorb")),
    (entity,("igniteForTicks","igniteForSeconds")),(player,("getDestroySpeed","hurtArmor","hurtHelmet")),
    (inventory,("hurtArmor",))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        rs=exact(klass,n,a,o);f=members(rs,klass)
        print("TRAP_PLAYER_HELMET_SOURCE_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(f,separators=(",",":"),sort_keys=True))
        print("TRAP_PLAYER_HELMET_SOURCE_ORDER",n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
        if n in ("decreaseAirSupply","increaseAirSupply","igniteForTicks","getDestroySpeed"):
            print("TRAP_PLAYER_HELMET_NUMERIC",n,json.dumps([op for op,t in rs if op in ("ddiv","dmul","dadd","fadd","fmul","fdiv","iadd","isub","d2i","f2i","fcmpg","fcmpl","dcmpl","dcmpg")]))
with zipfile.ZipFile(inner) as z:
    for name in ("bypasses_armor","bypasses_enchantments","bypasses_invulnerability","is_fire","is_projectile","is_explosion"):
        print("TRAP_HELMET_TAG_FACT",name,json.dumps([x for x in ("drown","in_wall","campfire","on_fire","in_fire","lava","arrow","mob_attack","explosion","player_explosion") if x in dmg_tag(name)]))
print("TRAP_PLAYER_HELMET_SOURCE_OK no_media=1")

# Burning duration is modified at the living override, not the base
# Entity setter. Confirm exact integer conversion and current-fire max.
for klass in (living, player, mob):
    for n,a,o in methods.get(klass,[]):
        if n not in ("igniteForTicks","igniteForSeconds","setRemainingFireTicks"):continue
        rs=exact(klass,n,a,o);f=members(rs,klass)
        print("TRAP_LIVING_IGNITION_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(f,sort_keys=True,separators=(",",":")))
        print("TRAP_LIVING_IGNITION_NUMERIC",n,json.dumps([op for op,t in rs if op in ("dmul","fmul","d2i","f2i","i2d","i2f","if_icmple","if_icmpge")]))
print("TRAP_LIVING_IGNITION_SOURCE_OK no_media=1")

# Arrows embedded in blocks are actual source entities, not immediately
# dropped item stacks. Observe block hit, detach, pickup and despawn
# factual method and persistent tag metadata only.
for n,a,o in methods[arrow]:
    if n not in ("onHitBlock","tick","tickDespawn","shouldFall","startFalling","playerTouch","tryPickup","addAdditionalSaveData","readAdditionalSaveData","getPickupItem","isInGround"):continue
    rs=exact(arrow,n,a,o);f=members(rs,arrow)
    print("TRAP_ARROW_GROUND_FACT",n,a,json.dumps(f,sort_keys=True,separators=(",",":")))
    print("TRAP_ARROW_GROUND_ORDER",n,json.dumps(calls_exact(rs,arrow),separators=(",",":")))
    if n in ("tickDespawn","onHitBlock","startFalling","playerTouch"):
        print("TRAP_ARROW_GROUND_NUMERIC",n,json.dumps([op for op,t in rs if op in ("iadd","isub","if_icmpge","if_icmpgt","fmul","dmul","dsub","fsub","f2d")]))
print("TRAP_ARROW_GROUND_SOURCE_OK no_media=1")

# Source tipped and spectral arrow subtype ground lifecycle; report
# selected timing, item state and effects without media.
for klass in ("net.minecraft.world.entity.projectile.Arrow","net.minecraft.world.entity.projectile.SpectralArrow"):
    for n,a,o in methods.get(klass,[]):
        if n not in ("tick","doPostHurtEffects","getDefaultPickupItem","getPickupItem","addAdditionalSaveData","readAdditionalSaveData","setPickupItemStack"):continue
        rs=exact(klass,n,a,o);f=members(rs,klass)
        print("TRAP_ARROW_SUBTYPE_GROUND_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(f,sort_keys=True,separators=(",",":")))
        print("TRAP_ARROW_SUBTYPE_GROUND_ORDER",klass.rsplit(".",1)[-1],n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
print("TRAP_ARROW_SUBTYPE_GROUND_SOURCE_OK no_media=1")

# Creative spawn eggs: factual source item catalog and real use/placement,
# spawner configuration, offspring and water-use routes. No assets/media.
egg="net.minecraft.world.item.SpawnEggItem"
entity_type="net.minecraft.world.entity.EntityType"
for klass,names in [(egg,("useOn","use","getType","getColor","spawnsEntity","getEggForType","spawnOffspringFromSpawnEgg","requiredFeatures")),
    (entity_type,("spawn","create","createWithCustomName","updateCustomEntityTag","getYOffset")),
    ("net.minecraft.world.level.BaseSpawner",("setEntityId","setNextSpawnData")),
    ("net.minecraft.world.level.block.entity.SpawnerBlockEntity",("setEntityId",))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        try:rs=exact(klass,n,a,o)
        except AssertionError:continue
        print("SPAWN_EGG_ROUTE_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("SPAWN_EGG_ROUTE_ORDER",klass.rsplit(".",1)[-1],n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
items_class="net.minecraft.world.item.Items"
egg_fields={o:n for _,n,o in fields[items_class] if n.endswith("_SPAWN_EGG")}
print("SPAWN_EGG_ITEM_KEYS_FACT",json.dumps(sorted(n.lower() for n in egg_fields.values())))
creative="net.minecraft.world.item.CreativeModeTabs"
for n,a,o in methods.get(creative,[]):
    if "lambda" not in n and n!="bootstrap":continue
    try:rs=exact(creative,n,a,o)
    except AssertionError:continue
    order=[]
    for op,t in rs:
        if op!="getstatic":continue
        match=re.search(r"// Field "+re.escape(classes[items_class].replace(".","/"))+r"\.(\w+):",t)
        if match and match.group(1) in egg_fields:order.append(egg_fields[match.group(1)].lower())
    if order:print("SPAWN_EGG_CREATIVE_ORDER_FACT",n,a,json.dumps(order))
# Server item initializer, only factual primary/secondary integer tint
# parameters and registry key; never client sprite/model bytes.
data=subprocess.run(["javap","-p","-c","-classpath",str(inner),classes[items_class]],check=True,capture_output=True,text=True).stdout
recent=[]
for line in data.splitlines():
    m=re.match(r"\s*\d+:\s+(\w+)\s*(.*)",line)
    if not m:continue
    op,t=m.groups();recent.append((op,t));recent=recent[-32:]
    if op!="putstatic":continue
    field=re.search(r"// Field (\w+):",t)
    if not field or field.group(1) not in egg_fields:continue
    name=egg_fields[field.group(1)].lower()
    colors=[]
    for q,v in recent:
        if q in ("ldc","ldc_w"):
            m=re.search(r"// int (\d+)",v)
            if m:colors.append(int(m.group(1)))
    print("SPAWN_EGG_TINT_FACT",name,json.dumps(colors[-2:]))
print("SPAWN_EGG_SOURCE_OK no_media=1")

# Selected farm egg bodies, source sheep color and actual age-group
# initialisation/timer. Numerical facts only.
for klass,names in [
    ("net.minecraft.world.entity.AgeableMob",("finalizeSpawn","setBaby","getBreedOffspring")),
    ("net.minecraft.world.entity.animal.Sheep",("getRandomSheepColor","finalizeSpawn","getBreedOffspring")),
    ("net.minecraft.world.entity.animal.Chicken",("finalizeSpawn","aiStep","getBreedOffspring")),
    ("net.minecraft.world.entity.animal.Pig",("finalizeSpawn","getBreedOffspring")),
    ("net.minecraft.world.entity.animal.Cow",("finalizeSpawn","getBreedOffspring")),
    ("net.minecraft.world.entity.animal.Rabbit",("getRandomRabbitType","finalizeSpawn","getBreedOffspring")),
    (mob,("finalizeSpawn","removeWhenFarAway"))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        try:rs=exact(klass,n,a,o)
        except AssertionError:continue
        print("SPAWN_EGG_FARM_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("SPAWN_EGG_FARM_CALL_ORDER",klass.rsplit(".",1)[-1],n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
klass="net.minecraft.world.entity.animal.Chicken"
for line in raw.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):active=line.startswith(klass+" -> ")
    elif active:
        m=re.search(r"<init>\(([^)]*)\).* -> (\S+)$",line)
        if m:
            rs=bytecode_ctor(klass,m.group(1))
            print("SPAWN_EGG_CHICKEN_CTOR_FACT",m.group(1),json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
for n,a,o in methods[entity_type]:
    if n=="getYOffset":
        rs=exact(entity_type,n,a,o)
        print("SPAWN_EGG_OFFSET_NUMERIC_FACT",json.dumps([op for op,t in rs if op in ("dadd","dsub","dmul","ddiv","dconst_0","dconst_1","ifne","ifeq")]))
print("SPAWN_EGG_FARM_SOURCE_OK no_media=1")

# Source rabbit selected variant by biome, same-parent egg offspring, and
# persistence for ordinary passive farm animal. Facts only.
rabbit="net.minecraft.world.entity.animal.Rabbit"
for klass,names in [(rabbit,("getRandomRabbitVariant","getBreedOffspring","getVariant","setVariant","addAdditionalSaveData","readAdditionalSaveData")),
    ("net.minecraft.world.entity.animal.Sheep",("getOffspringColor",)),
    ("net.minecraft.world.entity.animal.Animal",("removeWhenFarAway","requiresCustomPersistence"))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        rs=exact(klass,n,a,o)
        print("SPAWN_EGG_VARIANT_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("SPAWN_EGG_VARIANT_ORDER",n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
with zipfile.ZipFile(inner) as z:
    for name in ("spawns_white_rabbits","spawns_gold_rabbits"):
        p="data/minecraft/tags/worldgen/biome/"+name+".json"
        print("SPAWN_EGG_RABBIT_BIOME_FACT",name,json.dumps(json.loads(z.read(p))["values"]))
print("SPAWN_EGG_VARIANT_SOURCE_OK no_media=1")

# Native selected spawner and dispenser routes. Report factual metadata,
# constants and call order, never code or media.
spawner="net.minecraft.world.level.BaseSpawner"
spawner_be="net.minecraft.world.level.block.entity.SpawnerBlockEntity"
spawn_data="net.minecraft.world.level.SpawnData"
for klass,names in [
    (spawner,("setEntityId","isNearPlayer","serverTick","clientTick","delay","load","save","getOrCreateNextSpawnData","setNextSpawnData","getOrCreateDisplayEntity")),
    (spawner_be,("setEntityId","serverTick","loadAdditional","saveAdditional")),
    (spawn_data,("getEntityToSpawn","getCustomSpawnRules","getEquipment"))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        try:rs=exact(klass,n,a,o)
        except AssertionError:continue
        print("SPAWN_EGG_STATION_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("SPAWN_EGG_STATION_ORDER",klass.rsplit(".",1)[-1],n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
for line in raw.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):active=line.startswith(spawner+" -> ")
    elif active:
        m=re.search(r"<init>\(([^)]*)\).* -> (\S+)$",line)
        if m:
            rs=bytecode_ctor(spawner,m.group(1))
            print("SPAWN_EGG_STATION_DEFAULTS",m.group(1),json.dumps(members(rs,spawner),sort_keys=True,separators=(",",":")))
            for i,(op,t) in enumerate(rs):
                if op=="putfield":
                    a=re.search(r"// Field (\w+):",t)
                    if a:
                        names=[n for _,n,o in fields.get(spawner,[]) if o==a.group(1)]
                        if names:print("SPAWN_EGG_STATION_FIELD_INIT",names,rs[max(0,i-1)][0],rs[max(0,i-1)][1].strip().split("//")[0].strip())
dispenser_matches=0
for klass in sorted(classes):
    if not klass.startswith("net.minecraft.core.dispenser.DispenseItemBehavior$"):continue
    for n,a,o in methods.get(klass,[]):
        if n!="execute":continue
        try:rs=exact(klass,n,a,o)
        except AssertionError:continue
        order=calls_exact(rs,klass)
        if not any(owner==egg for owner,name,args in order):continue
        dispenser_matches+=1
        print("SPAWN_EGG_DISPENSER_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("SPAWN_EGG_DISPENSER_ORDER",json.dumps(order,separators=(",",":")))
assert dispenser_matches>=1,dispenser_matches
for klass in ("net.minecraft.world.entity.animal.MushroomCow","net.minecraft.world.entity.animal.goat.Goat","net.minecraft.world.entity.animal.PolarBear",
    "net.minecraft.world.entity.animal.sniffer.Sniffer","net.minecraft.world.entity.animal.camel.Camel"):
    if klass not in classes:continue
    for n,a,o in methods.get(klass,[]):
        if n not in ("finalizeSpawn","getBreedOffspring","getVariant","setVariant","createAttributes","getDimensions","setScreamingGoat","setLeftHorn","setRightHorn","isBaby","canMate","requiresCustomPersistence"):continue
        try:rs=exact(klass,n,a,o)
        except AssertionError:continue
        print("SPAWN_EGG_NEXT_FARM_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("SPAWN_EGG_NEXT_FARM_ORDER",klass.rsplit(".",1)[-1],n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
print("SPAWN_EGG_STATION_SOURCE_OK no_media=1")

# Source spawner positive geometry, range, passive predicates and dispenser
# boolean operand, limited to factual numeric/control relationships.
for klass,names in [
    ("net.minecraft.world.entity.animal.Animal",("checkAnimalSpawnRules","isBrightEnoughToSpawn","checkSpawnRules")),
    ("net.minecraft.world.entity.animal.Rabbit",("checkRabbitSpawnRules",)),
    ("net.minecraft.world.entity.SpawnPlacements",("checkSpawnRules","isSpawnPositionOk")),
    (spawner,("isNearPlayer","serverTick","delay")),
    ("net.minecraft.core.dispenser.DispenseItemBehavior$1",("execute",))]:
    for n,a,o in methods.get(klass,[]):
        if n not in names:continue
        try:rs=exact(klass,n,a,o)
        except AssertionError:continue
        print("SPAWN_EGG_STATION_PLACEMENT_FACT",klass.rsplit(".",1)[-1],n,a,json.dumps(members(rs,klass),sort_keys=True,separators=(",",":")))
        print("SPAWN_EGG_STATION_PLACEMENT_ORDER",klass.rsplit(".",1)[-1],n,json.dumps(calls_exact(rs,klass),separators=(",",":")))
        if n in ("isBrightEnoughToSpawn","checkRabbitSpawnRules","delay","execute"):
            print("SPAWN_EGG_STATION_PREDICATE_OPS",klass.rsplit(".",1)[-1],n,json.dumps([op for op,t in rs if op.startswith(("if","iconst_","dconst_","fconst_")) or op in ("iadd","isub","dmul","dadd","dsub","i2d","ireturn")]))
with zipfile.ZipFile(inner) as z:
    name="data/minecraft/tags/block/rabbits_spawnable_on.json"
    print("SPAWN_EGG_RABBIT_BLOCK_TAG",json.dumps(json.loads(z.read(name))["values"]))
print("SPAWN_EGG_STATION_PLACEMENT_SOURCE_OK no_media=1")
