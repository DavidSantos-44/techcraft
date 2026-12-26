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
# Verify the actual timer admission, decrement, item emission/reset,
# and save key. Obfuscated inherited method aliases are disambiguated
# by the declaring family and no-argument signature.
r=method(arm,"customServerAiStep","","void")
ops=[op for op,_ in r]
def aliases(name,owners):
    return {obf for owner in owners for args,obf in rows.get((owner,name),[]) if args==""}
entity="net.minecraft.world.entity.Entity"
living="net.minecraft.world.entity.LivingEntity"
ageable="net.minecraft.world.entity.AgeableMob"
family=[entity,living,ageable,animal,arm]
alive=aliases("isAlive",family);baby=aliases("isBaby",family)
assert alive and baby
def has_call(before,aliases):
    return any(op.startswith("invoke") and any(re.search(r"(?:\.|Method\s+)"+re.escape(name)+r":\(\)Z",d) for name in aliases) for op,d in r[:before])
# countdown field access and subtraction, then strict-positive branch.
decrement=next(i for i in range(len(ops)-1) if ops[i:i+2]==["iconst_1","isub"])
assert has_call(decrement,alive) and has_call(decrement,baby)
assert any(op=="ifgt" for op in ops[decrement:decrement+6])
reset=next(obf for args,obf in rows[(arm,"pickNextScuteDropTime")] if args=="")
assert any(i>decrement and op.startswith("invoke") and re.search(r"(?:\.|Method\s+)"+re.escape(reset)+r":\(\)I",d) for i,(op,d) in enumerate(r))
# Item and sound fields already identified by the factual reference.
assert any(op=="getstatic" and "L"+classes["net.minecraft.world.item.Item"]+";" in d for op,d in r[decrement:])
save_key="scute_time"
for method_name in ("addAdditionalSaveData","readAdditionalSaveData"):
    args=next(a for a,_ in rows[(arm,method_name)])
    saved=method(arm,method_name,args,"void")
    assert any(op.startswith("ldc") and save_key in d for op,d in saved)
print("ARMADILLO_SCUTE_TIMER_SOURCE alive_guard=1 adult_guard=1 decrement=1 strict_positive_skip=1 item=1 reset=1 persisted_int_key=scute_time")
print("ARMADILLO_PRECISE_SOURCE_OK rows=6 interval=6000 brightness=1 audio=0")

# Exact brush admission/transaction. Resolve descriptors to distinguish
# the similarly obfuscated inherited calls without exposing bytecode.
brush=method(arm,"brushOffScute","","boolean")
interaction_args=next(a for a,_ in rows[(arm,"mobInteract")])
interaction=method(arm,"mobInteract",interaction_args,classes["net.minecraft.world.InteractionResult"])
def exact_call(rs,name,args,returns,owners):
    obfs={obf for owner in owners for a,obf in rows.get((owner,name),[]) if a==args}
    assert obfs,(name,args)
    return [i for i,(op,d) in enumerate(rs) if op.startswith("invoke") and
            any(re.search(r"(?:\.|Method\s+)"+re.escape(n)+r":"+re.escape(returns)+r"$",d.strip()) for n in obfs)]
baby_call=exact_call(brush,"isBaby","","()Z",family)
assert len(baby_call)==1
# Check the adult restriction controls an actual false return; do not
# derive behavior solely from the presence of a call.
i=baby_call[0]
assert brush[i+1][0] in ("ifeq","ifne")
false_return=any(brush[j][0]=="iconst_0" and brush[j+1][0]=="ireturn" for j in range(len(brush)-1))
true_return=any(brush[j][0]=="iconst_1" and brush[j+1][0]=="ireturn" for j in range(len(brush)-1))
assert false_return and true_return
brush_calls=exact_call(interaction,"brushOffScute","","()Z",[arm]);assert len(brush_calls)==1
i=brush_calls[0]
wear=[j for j,(op,d) in enumerate(interaction) if op=="bipush" and d.strip()=="16"]
assert len(wear)==1 and wear[0]>i
assert interaction[i+1][0] in ("ifeq","ifne")
assert any(op.startswith("invoke") and ":(I" in d and ")V" in d for op,d in interaction[wear[0]:])
# No timer mutation inside the actual brushing method: identify exact
# field name by class and type in SHA-verified mapping.
start=next(i for i,l in enumerate(names.decode().splitlines()) if l.startswith(arm+" -> "))
scute_field=None
for line in names.decode().splitlines()[start+1:]:
    if line and not line[0].isspace() and not line.startswith("#"):break
    m=re.search(r"\bint scuteTime -> (\w+)$",line)
    if m:scute_field=m.group(1);break
assert scute_field
def writes_timer(rs):
    return any(op=="putfield" and re.search(r"(?:\.|Field\s+)"+re.escape(scute_field)+r":I$",d.strip()) for op,d in rs)
assert not writes_timer(brush) and not writes_timer(interaction)
print("ARMADILLO_BRUSH_SOURCE_OK adult_guard=1 failure_and_success=1 brush_precedes_wear16=1 timer_unchanged=1 audio=0")

# Determine exact Java age acceleration from the inherited animal
# interaction, including the integer/float truncation order.
age_args=next(a for a,_ in rows[(ageable,"getSpeedUpSecondsWhenFeeding")])
growth=method(ageable,"getSpeedUpSecondsWhenFeeding",age_args,"int")
assert age_args=="int"
gops=[op for op,_ in growth]
div=next(i for i,(op,d) in enumerate(growth) if op=="bipush" and d.strip()=="20")
assert growth[div+1][0]=="idiv"
assert any(op=="ldc" and "float 0.1f" in d for op,d in growth[div:])
assert gops.index("idiv")<gops.index("i2f")<gops.index("fmul")<gops.index("f2i")<gops.index("ireturn")
animal_args=next(a for a,_ in rows[(animal,"mobInteract")])
feed=method(animal,"mobInteract",animal_args,classes["net.minecraft.world.InteractionResult"])
assert exact_call(feed,"isBaby","","()Z",family)
grow=exact_call(feed,"getSpeedUpSecondsWhenFeeding","int","(I)I",family);assert len(grow)==1
age_calls=exact_call(feed,"ageUp","int,boolean","(IZ)V",family);assert len(age_calls)==1
assert feed[age_calls[0]-1][0]=="iconst_1"
assert any(op=="ineg" for op,_ in feed[max(0,grow[0]-5):grow[0]])
# Armadillo delegates the non-brush, not-scared interaction to Animal.
assert any(op=="invokespecial" and re.search(r"// Method "+re.escape(classes[animal])+r"\.",d) for op,d in interaction)
print("ARMADILLO_GROWTH_SOURCE_OK inherited_age_feed=1 seconds_div20=1 float_fraction=0.1 truncate_after_mul=1 age_up_forced=1 audio=0")

# Verify the creature category cap and server cadence independently of
# the authored group fixture. No implementation or archive is emitted.
category="net.minecraft.world.entity.MobCategory"
lines=names.decode().splitlines()
start=next(i for i,l in enumerate(lines) if l.startswith(category+" -> "))
creature_field=None
for line in lines[start+1:]:
    if line and not line[0].isspace() and not line.startswith("#"):break
    m=re.search(r"\bnet\.minecraft\.world\.entity\.MobCategory CREATURE -> (\w+)$",line)
    if m:creature_field=m.group(1);break
assert creature_field
category_dis=disasm(category)
ops_static=[];active=False
for line in category_dis.splitlines():
    if line.strip()=="static {};":active=True;continue
    if active:
        m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
        if m:ops_static.append(m.groups())
assert ops_static
put=next(i for i,(op,d) in enumerate(ops_static) if op=="putstatic" and re.search(r"(?:\.|Field\s+)"+re.escape(creature_field)+r":L"+classes[category]+r";$",d.strip()))
constructor=next(i for i in range(put-1,-1,-1) if ops_static[i][0]=="invokespecial" and '"<init>"' in ops_static[i][1])
begin=next(i for i in range(constructor-1,-1,-1) if ops_static[i][0]=="new")
row=ops_static[begin:constructor]
label=next(i for i,(op,d) in enumerate(row) if op=="ldc" and d.strip().endswith("String creature"))
assert row[label+1][0]=="bipush" and row[label+1][1].strip()=="10"
assert [op for op,d in row[label+2:label+4]]==["iconst_1","iconst_1"]
print("CREATURE_CATEGORY_SOURCE_OK cap=10 friendly=1 persistent=1")
cache="net.minecraft.server.level.ServerChunkCache"
# Locate the actual game-time 400 tick cadence and spawn call in a
# single mapped method, allowing method signature to vary by build.
methods=[(name,args) for (owner,name),entries in rows.items() if owner==cache for args,_ in entries if name=="tickChunks"]
assert methods
success=False
for name,args in methods:
    try: rs=method(cache,name,args,"void")
    except AssertionError: continue
    hits=[i for i,(op,d) in enumerate(rs) if op=="ldc2_w" and re.search(r"// long 400l$",d.strip())]
    if not hits:continue
    assert len(hits)==1;h=hits[0]
    assert rs[h+1][0]=="lrem"
    assert any(op in ("ifeq","ifne") for op,d in rs[h+2:h+6])
    level="net.minecraft.world.level.Level"
    server_level="net.minecraft.server.level.ServerLevel"
    # Server chunk spawning may read the level-data interface rather
    # than the convenience Level getter. Resolve all mapped no-arg
    # declarations of the semantic getter with its exact descriptor.
    getter_owners=[owner for (owner,n),entries in rows.items()
        if n=="getGameTime" and any(a=="" for a,_ in entries)]
    getter=exact_call(rs,"getGameTime","","()J",getter_owners)
    # Some versions read game time once near the start of the method.
    # Trace the exact long local from its last store to the modulus rather
    # than assuming the getter is adjacent.
    def local_index(op,d,prefix):
        if op==prefix:return int(d.strip())
        if op.startswith(prefix+"_"):return int(op.rsplit("_",1)[1])
        return None
    direct=any(i==h-1 for i in getter)
    slot=local_index(*rs[h-1],"lload")
    stored=False
    if slot is not None:
        writes=[i for i,(op,d) in enumerate(rs[:h]) if local_index(op,d,"lstore")==slot]
        stored=bool(writes and writes[-1]-1 in getter)
    before_op,before_detail=rs[h-1]
    ref=re.search(r"// (?:InterfaceMethod|Method) ([\w/$]+)\.([\w$]+):\(\)J$",before_detail.strip())
    mapped_before=[];owner=None
    if ref:
        owner=next((n for n,o in classes.items() if o.replace(".","/")==ref.group(1)),None)
        if owner:
            mapped_before=[name for (cls,name),entries in rows.items() if cls==owner and ("",ref.group(2)) in entries]
    assert direct or stored,("getter_count",len(getter),"local_slot",slot,"source_before",mapped_before)
    assert not direct or "getGameTime" in mapped_before or (owner in (level,server_level,"net.minecraft.world.level.storage.ServerLevelData","net.minecraft.world.level.storage.LevelData") and ref is not None and any(name=="getGameTime" and any(a=="" and o==ref.group(2) for a,o in entries) for (cls,name),entries in rows.items() if cls in getter_owners))
    spawner="net.minecraft.world.level.NaturalSpawner"
    spawner_class=classes[spawner]
    assert any(i>h and op=="invokestatic" and re.search(r"// Method "+re.escape(spawner_class)+r"\.",d) for i,(op,d) in enumerate(rs))
    success=True
assert success
print("CREATURE_CADENCE_SOURCE_OK game_time_mod400=1 natural_spawn_call=1 audio=0")

# Goat horn snapping: factual data tag and actual branch admission.
# The verified server archive contains no audio. Do not extract or
# distribute any assets, code or recorded horn sounds.
with zipfile.ZipFile(inner) as z:
    def block_tag(name, active=()):
        assert name not in active
        obj=json.loads(z.read(f"data/minecraft/tags/block/{name}.json"))
        out=set()
        for v in obj["values"]:
            if isinstance(v,dict):
                assert v.get("required",True);v=v["id"]
            assert v.startswith(("minecraft:","#minecraft:"))
            if v.startswith("#minecraft:"):
                out.update(block_tag(v.removeprefix("#minecraft:"),active+(name,)))
            else:out.add(v.removeprefix("minecraft:"))
        return out
    goat_snaps=block_tag("snaps_goat_horn")
    assert "stone" in goat_snaps and "packed_ice" in goat_snaps
    assert "dirt" not in goat_snaps and "glass" not in goat_snaps
    print("GOAT_HORN_TAG_OK count="+str(len(goat_snaps))+" stone=1 packed_ice=1 dirt=0 glass=0 names="+",".join(sorted(goat_snaps)))
goat="net.minecraft.world.entity.animal.goat.Goat"
ram="net.minecraft.world.entity.ai.behavior.RamTarget"
assert goat in classes and ram in classes
drop_variants=rows[(goat,"dropHorn")]
assert len(drop_variants)==1 and drop_variants[0][0]==""
drop=method(goat,"dropHorn","","boolean")
assert any(op=="ireturn" for op,_ in drop)
drop_alias=drop_variants[0][1]
# Locate the actual call from RamTarget; verify the snapping tag field
# on the same branch using the semantic mapping and descriptor.
tags="net.minecraft.tags.BlockTags"
lines=names.decode().splitlines();start=next(i for i,l in enumerate(lines) if l.startswith(tags+" -> "))
tag_field=None
for l in lines[start+1:]:
    if l and not l[0].isspace() and not l.startswith("#"):break
    m=re.search(r"\bSNAPS_GOAT_HORN -> (\w+)$",l)
    if m:tag_field=m.group(1);break
assert tag_field
ram_methods=[(n,a) for (owner,n), variants in rows.items() if owner==ram for a,_ in variants if n in ("tick","hasRamCollision")]
drop_found=False;tag_found=False
for n,a in ram_methods:
    for ret in ("void","boolean"):
        try:r=method(ram,n,a,ret)
        except AssertionError:continue
        if any(op.startswith("invoke") and re.search(re.escape(classes[goat])+r"\."+re.escape(drop_alias)+r":\(\)Z",t) for op,t in r):drop_found=True
        if any(op=="getstatic" and re.search(re.escape(classes[tags])+r"\."+re.escape(tag_field)+r":",t) for op,t in r):tag_found=True
# The tag check can be a mapped helper or an implementation lambda.
# Identify the exact field reference's owning method, then require
# the actual RamTarget tick calls that helper (or contains it).
if not tag_found:
    tag_methods=set();current=None
    for line in disasm(ram).splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            m=re.search(r"\b([\w$]+)\(",line);current=m.group(1) if m else None
        elif current and "getstatic" in line and re.search(re.escape(classes[tags])+r"\."+re.escape(tag_field)+r":",line):
            tag_methods.add(current)
    helper_names={name for (owner,name),vs in rows.items() if owner==ram for _,o in vs if o in tag_methods}
    print("GOAT_HORN_TAG_HELPER_FACT names="+",".join(sorted(helper_names)))
    for n,a in ram_methods:
        if n!="tick":continue
        for ret in ("void","boolean"):
            try:r=method(ram,n,a,ret)
            except AssertionError:continue
            if any(op.startswith("invoke") and any(re.search(r"(?:\.|Method\s+)"+re.escape(h)+r":\(",t) for h in tag_methods) for op,t in r):tag_found=True
assert drop_found and tag_found,(drop_found,tag_found)
print("GOAT_HORN_SOURCE_OK actual_ram_drop_call=1 exact_snapping_tag=1 audio=0")

# Factual geometry of the actual helper, plus horn presence and
# outcome. The audit prints semantic call names and numeric constants
# only; it does not publish disassembly or source code.
def facts_for(rs):
    calls=set();nums=set();branches=set()
    for op,t in rs:
        if op.startswith(("iconst_","fconst_","dconst_")):nums.add(op)
        elif op in ("bipush","sipush"):nums.add(t.strip())
        elif op.startswith("ldc") and re.search(r"// (?:int|float|double|long) [-0-9.]+[dfl]?$",t.strip()):
            nums.add(t.strip().split()[-1])
        if op.startswith("if"):branches.add(op)
        if op.startswith("invoke"):
            ref=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
            if not ref:continue
            target=ref.group(1);obf=ref.group(2)
            cls=next((k for k,v in classes.items() if v.replace(".","/")==target),None) if target else None
            if cls:
                for (owner,n),variants in rows.items():
                    if owner==cls and any(o==obf for _,o in variants):calls.add(cls.rsplit(".",1)[-1]+"."+n)
            else:
                for (owner,n),variants in rows.items():
                    if owner in (goat,ram) and any(o==obf for _,o in variants):calls.add(owner.rsplit(".",1)[-1]+"."+n)
    return ",".join(sorted(calls)),",".join(sorted(nums)),",".join(sorted(branches))
helper_args=rows[(ram,"hasRammedHornBreakingBlock")][0][0]
geometry=method(ram,"hasRammedHornBreakingBlock",helper_args,"boolean")
c,n,b=facts_for(geometry)
print("GOAT_RAM_GEOMETRY_FACT calls="+c+" numeric="+n+" branch_classes="+b)
c,n,b=facts_for(drop)
print("GOAT_HORN_OUTCOME_FACT calls="+c+" numeric="+n+" branch_classes="+b)
assert len(geometry)>0 and len(drop)>0
print("GOAT_HORN_GEOMETRY_AUDIT_OK audio=0")

# Resolve exact typed calls rather than aliases from unrelated overloads.
vec="net.minecraft.world.phys.Vec3"
entity="net.minecraft.world.entity.Entity"
living="net.minecraft.world.entity.LivingEntity"
animal="net.minecraft.world.entity.animal.Animal"
mob="net.minecraft.world.entity.Mob"
family=[entity,living,animal,mob,goat]
v="L"+classes[vec].replace(".","/")+";"
delta=exact_call(geometry,"getDeltaMovement","","()"+v,family)
pos=exact_call(geometry,"position","","()"+v,family)
mul=exact_call(geometry,"multiply","double,double,double","(DDD)"+v,[vec])
norm=exact_call(geometry,"normalize","","()"+v,[vec])
add=exact_call(geometry,"add",vec,"("+v+")"+v,[vec])
assert len(delta)==len(pos)==len(mul)==len(norm)==len(add)==1
assert delta[0]<mul[0]<norm[0]<add[0] and pos[0]<add[0]
assert [x[0] for x in geometry[mul[0]-3:mul[0]]]==["dconst_1","dconst_0","dconst_1"]
bp="net.minecraft.core.BlockPos"
bp_ret="L"+classes[bp].replace(".","/")+";"
above=exact_call(geometry,"above","","()"+bp_ret,[bp])
assert len(above)==1 and above[0]>add[0]
tag_hits=[i for i,(op,t) in enumerate(geometry) if op=="getstatic" and re.search(re.escape(classes[tags])+r"\."+re.escape(tag_field)+r":",t)]
assert len(tag_hits)==2 and tag_hits[0]>add[0] and tag_hits[1]>above[0]
left=exact_call(drop,"hasLeftHorn","","()Z",[goat]);right=exact_call(drop,"hasRightHorn","","()Z",[goat])
assert left and right
print("GOAT_RAM_VECTOR_SOURCE_OK horizontal_mask_101=1 unit_direction=1 position_plus_direction=1 candidate_and_above=1 exact_tag_queries2=1 horn_presence_checks=1 audio=0")

# Instrument selection facts are identifier/category only. Never
# retrieve, generate or print audio from a Minecraft installation.
with zipfile.ZipFile(inner) as z:
    def instrument_tag(name):
        # Registry tag path is version-specific; fail if absent.
        values=json.loads(z.read(f"data/minecraft/tags/instrument/{name}.json"))["values"]
        assert all(isinstance(x,str) and x.startswith("minecraft:") for x in values)
        return [v.removeprefix("minecraft:") for v in values]
    regular=instrument_tag("regular_goat_horns")
    screaming=instrument_tag("screaming_goat_horns")
    assert len(regular)==len(screaming)==4 and not set(regular)&set(screaming)
    print("GOAT_INSTRUMENT_TAG_OK regular="+",".join(regular)+" screaming="+",".join(screaming)+" audio=0")
item_stack="net.minecraft.world.item.ItemStack"
create=method(goat,"createHorn","",classes[item_stack])
random_src="net.minecraft.util.RandomSource"
uuid_owners=["java.util.UUID"]
# Identify literal JDK call and exact semantic tag choice. No code is emitted.
uuid_bits=[m.group(1) for op,t in create if op.startswith("invoke") for m in [re.search(r"java/util/UUID\.(getLeastSignificantBits|getMostSignificantBits|hashCode):\(\)[JI]",t)] if m]
if len(uuid_bits)!=1:
    c,n,b=facts_for(create);print("GOAT_INSTRUMENT_UNRESOLVED_FACT calls="+c+" numeric="+n+" branch_classes="+b)
assert len(uuid_bits)==1,("stable_uuid_calls",uuid_bits)
scream=exact_call(create,"isScreamingGoat","","()Z",[goat])
assert scream
c,n,b=facts_for(create)
print("GOAT_INSTRUMENT_SELECTION_FACT stable_uuid_method="+uuid_bits[0]+" screaming_branch=1 calls="+c+" numeric="+n+" branch_classes="+b)
print("GOAT_INSTRUMENT_SOURCE_OK audio=0")

# Confirm stable UUID.hashCode is converted to the seed of this
# version's legacy RandomSource, and tag choice uses one bounded index.
random_ret="L"+classes[random_src].replace(".","/")+";"
seed_factory=exact_call(create,"create","long","(J)"+random_ret,[random_src])
assert len(seed_factory)==1
assert uuid_bits==["hashCode"]
uuid_at=next(i for i,(op,t) in enumerate(create) if op.startswith("invoke") and "java/util/UUID.hashCode:()I" in t)
assert create[uuid_at+1][0]=="i2l" and seed_factory[0]>uuid_at
factory=method(random_src,"create","long",classes[random_src])
legacy="net.minecraft.world.level.levelgen.LegacyRandomSource"
assert legacy in classes
assert any(op=="new" and re.search(r"// class "+re.escape(classes[legacy])+r"$",t.strip()) for op,t in factory)
# Generic holder/list signatures are erased in the actual descriptor.
# Resolve exact descriptor lines rather than matching generic javap headers.
def erased_descriptor(t):
    primitive={"void":"V","boolean":"Z","byte":"B","short":"S","int":"I","long":"J","float":"F","double":"D","char":"C"}
    if t.endswith("[]"):return "["+erased_descriptor(t[:-2])
    if t in primitive:return primitive[t]
    return "L"+classes.get(t,t).replace(".","/")+";"
def method_erased(cls,name,args,returns):
    obf=next(o for a,o in rows[(cls,name)] if a==args)
    expected="("+"".join(erased_descriptor(a) for a in args.split(",") if a)+")"+erased_descriptor(returns)
    dis=subprocess.run(["javap","-p","-c","-s","-classpath",str(inner),classes[cls]],check=True,capture_output=True,text=True).stdout
    found=False;pending=False;result=[]
    for line in dis.splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            if found:break
            pending=bool(re.search(r"\b"+re.escape(obf)+r"\(",line))
        elif pending and line.strip().startswith("descriptor:"):
            found=line.strip().removeprefix("descriptor:").strip()==expected;pending=False
        elif found:
            m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
            if m:result.append(m.groups())
    assert result,(cls,name,expected)
    return result
holder="net.minecraft.core.HolderSet$ListBacked"
util="net.minecraft.Util"
holder_args=next(a for a,_ in rows[(holder,"getRandomElement")])
holder_code=method_erased(holder,"getRandomElement",holder_args,"java.util.Optional")
# The holder selection invokes the safe list helper; identify exact
# RandomSource bound at the final nonempty list draw.
safe_args=[a for a,_ in rows[(util,"getRandomSafe")] if "java.util.List" in a and random_src in a]
assert len(safe_args)==1
safe=method_erased(util,"getRandomSafe",safe_args[0],"java.util.Optional")
get_args=[a for a,_ in rows[(util,"getRandom")] if "java.util.List" in a and random_src in a]
assert len(get_args)==1
get=method_erased(util,"getRandom",get_args[0],"java.lang.Object")
safe_alias=next(o for a,o in rows[(util,"getRandomSafe")] if a==safe_args[0])
get_alias=next(o for a,o in rows[(util,"getRandom")] if a==get_args[0])
assert any(op=="invokestatic" and re.search(re.escape(classes[util])+r"\."+re.escape(safe_alias)+r":",t) for op,t in holder_code)
assert any(op=="invokestatic" and re.search(r"(?:\.|Method\s+)"+re.escape(get_alias)+r":",t) for op,t in safe)
bound=exact_call(get,"nextInt","int","(I)I",[random_src])
assert len(bound)==1
assert any(op=="invokeinterface" and "java/util/List.size:()I" in t for op,t in get[:bound[0]])
print("GOAT_INSTRUMENT_DRAW_SOURCE_OK uuid_hash_signed_i2l=1 legacy_random=1 one_list_bound=1 order4=1 audio=0")
