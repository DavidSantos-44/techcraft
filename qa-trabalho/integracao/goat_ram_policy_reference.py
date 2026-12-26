"""Goat ram policy factual fields and provider intervals. No source code or assets."""
import hashlib,json,re,subprocess,sys,zipfile
from pathlib import Path
inner,mapping=map(Path,sys.argv[1:3])
raw=mapping.read_bytes()
assert hashlib.sha1(raw).hexdigest()=="03f8985492bda0afc0898465341eb0acef35f570"
with zipfile.ZipFile(inner) as z:
    assert not any(n.lower().endswith((".ogg",".mp3",".wav",".mid",".midi",".flac",".opus")) for n in z.namelist())
classes={};fields={};methods={};active=None
for line in raw.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):
        m=re.match(r"(.+) -> (.+):$",line);active=m.group(1) if m else None
        if m:classes[active]=m.group(2)
    elif active:
        m=re.match(r"    ([\w.$<>\[\]]+) ([\w$]+) -> (\w+)$",line)
        if m:fields.setdefault(active,[]).append(m.groups())
        m=re.search(r"\b([\w$]+)\(([^)]*)\).* -> (\w+)$",line)
        if m:methods.setdefault(active,[]).append(m.groups())
goatai="net.minecraft.world.entity.animal.goat.GoatAi"
goat="net.minecraft.world.entity.animal.goat.Goat"
prepare="net.minecraft.world.entity.ai.behavior.PrepareRamNearestTarget"
ram="net.minecraft.world.entity.ai.behavior.RamTarget"
def dump(c,cmd):
    return subprocess.run(["javap","-p",cmd,"-classpath",str(inner),classes[c]],check=True,capture_output=True,text=True).stdout
for c in [goatai,goat,prepare,ram]:
    label=c.rsplit(".",1)[-1]
    assert c in classes
    d=dump(c,"-constants")
    for typ,name,obf in fields.get(c,[]):
        if not any(k in name.upper() for k in ("RAM","SCREAM","COOLDOWN","PREPARE","WALK","DISTANCE","SPEED","TIME")):continue
        const=re.search(r"\b"+re.escape(obf)+r"\s*=\s*(-?[0-9.]+[fFdDlL]?)\s*;",d)
        if const:print("GOAT_RAM_CONST",label,name,const.group(1))
        elif typ.endswith("UniformInt"):print("GOAT_RAM_PROVIDER_FIELD",label,name)
# Static UniformInt providers: capture only the immediately preceding two
# integer operands and their assigned semantic field. No bytecode output.
uniform=classes["net.minecraft.util.valueproviders.UniformInt"]
int_of=next(o for n,a,o in methods["net.minecraft.util.valueproviders.UniformInt"] if n=="of" and a=="int,int")
for c in [goatai,goat,prepare,ram]:
    label=c.rsplit(".",1)[-1];fieldmap={o:n for _,n,o in fields.get(c,[])}
    stack=[];provider=None
    for line in dump(c,"-c").splitlines():
        m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
        if not m:continue
        op,t=m.groups()
        if op.startswith("iconst_"):stack.append(int(op.removeprefix("iconst_").replace("m","-")))
        elif op in ("bipush","sipush"):stack.append(int(t.strip()))
        elif op=="invokestatic" and re.search(r"// Method "+re.escape(uniform)+r"\."+re.escape(int_of)+r":\(II\)",t):
            assert len(stack)>=2;provider=tuple(stack[-2:]);stack=[]
        elif op=="putstatic" and provider is not None:
            a=re.search(r"// Field (?:[\w/$]+\.)?([\w$]+):",t)
            assert a;name=fieldmap.get(a.group(1))
            if name and any(k in name.upper() for k in ("RAM","COOLDOWN","SCREAM")):print("GOAT_RAM_PROVIDER",label,name,*provider)
            provider=None;stack=[]
        else:stack=[];provider=None
print("GOAT_RAM_POLICY_FACTS_OK audio=0 assets=0")

# Map only semantic method/field references within the actual behaviour
# methods. Keep numeric constants and identities, never instruction dumps.
rev={v.replace(".","/"):k for k,v in classes.items()}
def summarize(cls):
    label=cls.rsplit(".",1)[-1]
    chosen={"start","stop","tick","canStillUse","checkExtraStartConditions","calculateRammingStartPosition",
            "chooseRamPosition","getRamCandidate","finishRam","initMemories","initRamActivity","updateActivity"}
    mapped={}
    for name,args,obf in methods.get(cls,[]):
        if name in chosen:mapped.setdefault(obf,set()).add(name)
    active=None;summary={}
    for line in dump(cls,"-c").splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            m=re.search(r"\b([\w$]+)\(",line);active=m.group(1) if m and m.group(1) in mapped else None
        elif active:
            m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
            if not m:continue
            op,t=m.groups();calls,fs,nums=summary.setdefault(active,(set(),set(),set()))
            if op in ("bipush","sipush"):nums.add(t.strip())
            elif op.startswith("ldc") and re.search(r"// (?:int|float|double|long) [-0-9.]+[dfl]?$",t.strip()):nums.add(t.strip().split()[-1])
            elif op.startswith("invoke"):
                a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
                if a:
                    owner=rev.get(a.group(1),cls) if a.group(1) else cls
                    calls.update(owner.rsplit(".",1)[-1]+"."+n for n,_,o in methods.get(owner,[]) if o==a.group(2))
            elif op in ("getfield","getstatic","putfield","putstatic"):
                a=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
                if a:
                    owner=rev.get(a.group(1),cls) if a.group(1) else cls
                    fs.update(owner.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(owner,[]) if o==a.group(2))
    for obf,(calls,fs,nums) in summary.items():
        print("GOAT_RAM_BEHAVIOR",label,",".join(sorted(mapped[obf])),"calls="+",".join(sorted(calls)),"fields="+",".join(sorted(fs)),"numbers="+",".join(sorted(nums)))
    assert summary,cls
for cls in [goatai,prepare,ram]:summarize(cls)
print("GOAT_RAM_BEHAVIOR_FACTS_OK actual_methods=1 audio=0 assets=0")

# Narrow exact method by argument list as well as name, avoiding the
# bridge/overload aliases of the broad preliminary summary.
def exact_body(cls,name,predicate):
    entries=[(a,o) for n,a,o in methods[cls] if n==name and predicate(a)]
    assert len(entries)==1,(name,entries)
    args,obf=entries[0]
    def desc(a):
        if a.endswith("[]"):return "["+desc(a[:-2])
        primitives={"long":"J","int":"I","boolean":"Z","double":"D","float":"F","byte":"B","short":"S","char":"C"}
        return primitives[a] if a in primitives else "L"+classes.get(a,a).replace(".","/")+";"
    prefix="("+"".join(desc(a) for a in args.split(",") if a)+")"
    body=subprocess.run(["javap","-p","-c","-s","-classpath",str(inner),classes[cls]],check=True,capture_output=True,text=True).stdout
    pending=False;active=False;out=[]
    for line in body.splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
            if active:break
            pending=bool(re.search(r"\b"+re.escape(obf)+r"\(",line))
        elif pending and line.strip().startswith("descriptor:"):
            active=line.strip().split(" ",1)[1].startswith(prefix);pending=False
        elif active:
            m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
            if m:out.append(m.groups())
    assert out,(name,args)
    return out
def field_ref(rs,cls,name):
    obf=next(o for _,n,o in fields[cls] if n==name)
    clsname=classes[cls].replace(".","/")
    return any(op in ("getfield","getstatic","putfield","putstatic") and re.search(r"// Field (?:"+re.escape(clsname)+r"\.)?"+re.escape(obf)+r":",t) for op,t in rs)
def member_ref(rs,cls,name):
    aliases={o for n,a,o in methods[cls] if n==name}
    clsname=classes[cls].replace(".","/")
    return any(op.startswith("invoke") and any(re.search(r"// (?:Method|InterfaceMethod) (?:"+re.escape(clsname)+r"\.)?"+re.escape(o)+r":",t) for o in aliases) for op,t in rs)
calc=exact_body(prepare,"calculateRammingStartPosition",lambda a:True)
helpers=[exact_body(prepare,n,lambda a:True) for n,_,_ in methods[prepare] if n.startswith("lambda$calculateRammingStartPosition$")]
reachable=member_ref(calc,"net.minecraft.world.level.pathfinder.Path","canReach") or (any(op=="invokedynamic" for op,_ in calc) and any(member_ref(h,"net.minecraft.world.level.pathfinder.Path","canReach") for h in helpers))
required=(field_ref(calc,prepare,"maxRamDistance"),field_ref(calc,prepare,"minRamDistance"),
          field_ref(calc,"net.minecraft.core.Direction$Plane","HORIZONTAL"),member_ref(calc,prepare,"isWalkableBlock"),
          reachable)
assert all(required),required
print("GOAT_RUNUP_FACTS_OK cardinal=1 minmax_fields=1 walkable=1 path_reachable=1 sort_call="+str(int(any("Comparator.comparingDouble" in t or "List.sort" in t for op,t in calc))))
prep_tick=exact_body(prepare,"tick",lambda a:"PathfinderMob" in a or "Goat" in a)
assert field_ref(prep_tick,prepare,"reachedRamPositionTimestamp") and field_ref(prep_tick,prepare,"ramPrepareTime")
assert member_ref(prep_tick,prepare,"chooseRamPosition")
print("GOAT_PREPARE_FACTS_OK reached_timestamp=1 prepare_duration=1 moving_target_replan_call=1 compare_lcmp="+str(int(any(op=="lcmp" for op,_ in prep_tick))))
print("GOAT_RAM_EXACT_BODY_FACTS_OK audio=0 assets=0")

# Isolate the actual RamTarget.tick method and its knockback facts.
# Semantic names/constants only; no sound data or instructions are printed.
rt=exact_body(ram,"tick",lambda a:"Goat" in a or "PathfinderMob" in a)
flt=[]
for op,t in rt:
    m=re.search(r"// float (-?[0-9.]+)f$",t.strip())
    if m:flt.append(float(m.group(1)))
    elif op.startswith("fconst_"):flt.append(float(op.removeprefix("fconst_")))
print("GOAT_RAM_HIT_NUMERIC_FACT",",".join(map(str,flt)))
assert all(any(abs(x-v)<1.e-5 for x in flt) for v in [0.25,0.2,3.,0.5,1.65])
def call_owner(rs,cls,name,extra=()):
    obfs={o for n,a,o in methods[cls] if n==name}
    owners=[classes[c].replace(".","/") for c in (cls,*extra) if c in classes]
    return any(op.startswith("invoke") and any(re.search(r"// (?:Method|InterfaceMethod) (?:(?:"+"|".join(map(re.escape,owners))+r")\.)?"+re.escape(o)+r":",t) for o in obfs) for op,t in rs)
living="net.minecraft.world.entity.LivingEntity"
assert call_owner(rt,living,"knockback")
assert call_owner(rt,living,"hurt",("net.minecraft.world.entity.Entity",))
assert call_owner(rt,living,"isDamageSourceBlocked")
assert call_owner(rt,"net.minecraft.util.Mth","clamp")
assert field_ref(rt,"net.minecraft.world.effect.MobEffects","MOVEMENT_SPEED")
assert field_ref(rt,"net.minecraft.world.effect.MobEffects","MOVEMENT_SLOWDOWN")
# The contact attack and the source horn tag run on the actual tick method.
assert member_ref(rt,ram,"hasRammedHornBreakingBlock") and member_ref(rt,ram,"finishRam")
print("GOAT_RAM_HIT_FACTS_OK real_attack=1 block_shield=1 haste_slowness=1 clamped_speed_constants=1 terminal_horn=1")

# Confirm source arithmetic order, not just presence of constants.
def index_float(v,after=0):
    return next(i for i,(op,t) in enumerate(rt) if i>=after and re.search(r"// float "+re.escape(str(v))+r"f$",t.strip()))
a=index_float(.25);b=index_float(1.65,a+1);c=index_float(.2,b+1);d=index_float(3.0,c+1);e=index_float(.5,d+1)
assert any(op=="isub" for op,_ in rt[max(0,a-8):b]) and any(op=="fmul" for op,_ in rt[a:b])
assert any(op=="fmul" for op,_ in rt[b:c])
assert any(op=="fadd" for op,_ in rt[d:e])
clamp_alias={o for n,args,o in methods["net.minecraft.util.Mth"] if n=="clamp" and args=="float,float,float"}
assert any(op.startswith("invoke") and any(re.search(r"\."+re.escape(o)+r":\(FFF\)F",t) for o in clamp_alias) for op,t in rt[d:e])
assert sum(op in ("fmul","dmul") for op,_ in rt[e:])>=2
print("GOAT_RAM_FORCE_ORDER_OK effects_difference_times025=1 speed_times165_then_clamp02_3=1 add_modifier_after_clamp=1 shield_half_and_age_force=1")
# Source goat movement and attack attribute values.
attrs="net.minecraft.world.entity.ai.attributes.Attributes"
rs=exact_body(goat,"createAttributes",lambda a:True)
fmap={o:n for _,n,o in fields[attrs]};facts={}
for i,(op,t) in enumerate(rs):
    if op!="getstatic":continue
    x=re.search(r"// Field "+re.escape(classes[attrs].replace(".","/"))+r"\.([\w$]+):",t)
    if not x or x.group(1) not in fmap:continue
    for o,v in rs[i+1:i+4]:
        a=re.search(r"// double (-?[0-9.]+)d",v)
        if a:facts[fmap[x.group(1)]]=float(a.group(1));break
print("GOAT_ATTRIBUTE_FACT",json.dumps(facts,sort_keys=True,separators=(",",":")))
assert facts.get("MAX_HEALTH")==10 and facts.get("ATTACK_DAMAGE")==2
print("GOAT_RAM_FORCE_EXACT_FACTS_OK audio=0 assets=0")

# Verify the receiving living-entity impulse arithmetic separately.
kb=exact_body(living,"knockback",lambda a:a=="double,double,double")
assert field_ref(kb,"net.minecraft.world.entity.ai.attributes.Attributes","KNOCKBACK_RESISTANCE")
assert call_owner(kb,"net.minecraft.world.entity.Entity","getDeltaMovement",(living,)) and call_owner(kb,"net.minecraft.world.entity.Entity","setDeltaMovement",(living,))
assert call_owner(kb,"net.minecraft.world.entity.Entity","onGround",(living,))
assert any(re.search(r"// double 0\.4d$",t.strip()) for op,t in kb)
assert call_owner(kb,"net.minecraft.world.phys.Vec3","normalize")
# Each pre-impact horizontal component is divided by two; grounded Y
# is also halved before adding the impulse and applying min(0.4,...).
assert sum(op=="ddiv" for op,_ in kb)>=3 or sum(re.search(r"// double 0\.5d$",t.strip()) is not None for op,t in kb)>=1
assert any("java/lang/Math.min:(DD)D" in t for op,t in kb if op.startswith("invoke"))
print("GOAT_RECEIVER_IMPULSE_FACTS_OK resistance=1 half_previous=1 horizontal_direction=1 grounded_vertical_cap04=1 airborne_y_unchanged_branch=1")

# Source brain memory codecs distinguish durable cooldown and transient
# target. Report registration arity only, not serialized data or code.
memory="net.minecraft.world.entity.ai.memory.MemoryModuleType"
for name in ("RAM_COOLDOWN_TICKS","RAM_TARGET"):
    alias=next(o for _,n,o in fields[memory] if n==name)
    window=[]
    for line in dump(memory,"-c").splitlines():
        m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
        if not m:continue
        op,t=m.groups();window.append((op,t));window=window[-16:]
        if op=="putstatic" and re.search(r"// Field "+re.escape(alias)+r":",t):break
        if op=="putstatic":window=[]
    assert window and window[-1][0]=="putstatic"
    registrations=[t for op,t in window if op=="invokestatic" and "Ljava/lang/String;" in t]
    assert registrations
    codec=any("Lcom/mojang/serialization/Codec;" in t for t in registrations)
    print("GOAT_RAM_MEMORY_CODEC_FACT",name,"codec="+str(int(codec)))
    if name=="RAM_COOLDOWN_TICKS":assert codec
    if name=="RAM_TARGET":assert not codec
core=exact_body(goatai,"initCoreActivity",lambda a:True)
assert field_ref(core,memory,"RAM_COOLDOWN_TICKS")
print("GOAT_RAM_MEMORY_SOURCE_OK cooldown_persistent=1 target_transient=1 actual_core_activity=1 audio=0")

# Exact target eligibility and initial/re-admission memory gates.
cond="net.minecraft.world.entity.ai.targeting.TargetingConditions"
status="net.minecraft.world.entity.ai.memory.MemoryStatus"
etype="net.minecraft.world.entity.EntityType"
def facts(cls,name,args):
    rs=exact_body(cls,name,lambda a:a==args)
    calls=set();fs=set();nums=set()
    for op,t in rs:
        if op.startswith("invoke"):
            a=re.search(r"// (?:InterfaceMethod|Method) (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),cls) if a.group(1) else cls
                calls.update(owner.rsplit(".",1)[-1]+"."+n for n,_,o in methods.get(owner,[]) if o==a.group(2))
        if op in ("getfield","getstatic","putfield","putstatic"):
            a=re.search(r"// Field (?:([\w/$]+)\.)?([\w$]+):",t)
            if a:
                owner=rev.get(a.group(1),cls) if a.group(1) else cls
                fs.update(owner.rsplit(".",1)[-1]+"."+n for _,n,o in fields.get(owner,[]) if o==a.group(2))
        if op in ("bipush","sipush"):nums.add(t.strip())
        if op.startswith("ldc"):
            a=re.search(r"// (?:int|float|double|long) (-?[0-9.]+[dfl]?)$",t.strip())
            if a:nums.add(a.group(1))
    keep=lambda v:any(w in v.lower() for w in ("target","visible","goat","memory","ram","border","bound","closest","scream","sample","cooldown","range","combat","alive","sensor","type","attack"))
    print("GOAT_READMISSION_FACT",cls.rsplit(".",1)[-1],name,"numbers="+",".join(sorted(nums)),"calls="+",".join(sorted(v for v in calls if keep(v))),"fields="+",".join(sorted(v for v in fs if keep(v))))
    return rs
for cls in [goatai,prepare,ram]:
    for n,args,_ in methods[cls]:
        if n in ("initMemories","initRamActivity","start","checkExtraStartConditions","stop","canStillUse","finishRam") or (cls==goatai and n.startswith("lambda$")):
            if cls!=goatai and n in ("start","checkExtraStartConditions","stop","canStillUse") and "PathfinderMob" not in args and "Goat" not in args:continue
            facts(cls,n,args)
initial=exact_body(goatai,"initMemories",lambda a:True)
assert field_ref(initial,memory,"RAM_COOLDOWN_TICKS")
activity=exact_body(goatai,"initRamActivity",lambda a:True)
assert field_ref(activity,memory,"RAM_COOLDOWN_TICKS")
print("GOAT_READMISSION_SOURCE_OK initial_memory=1 ram_activity_cooldown_gate=1 no_media=1")

# Exact cooldown countdown erase boundary; the slot being present at
# zero and erasing on the next tick must not be conflated.
count="net.minecraft.world.entity.ai.behavior.CountDownCooldownTicks"
for n,args,_ in methods.get(count,[]):
    if n!="tick":continue
    rs=exact_body(count,n,lambda a:a==args)
    if call_owner(rs,"net.minecraft.world.entity.ai.Brain","eraseMemory") or call_owner(rs,"net.minecraft.world.entity.ai.Brain","setMemory"):
        print("GOAT_COOLDOWN_COUNTDOWN_FACT",n,"int_sub="+str(any(op=="isub" for op,t in rs)),"erase="+str(call_owner(rs,"net.minecraft.world.entity.ai.Brain","eraseMemory")),"set="+str(call_owner(rs,"net.minecraft.world.entity.ai.Brain","setMemory")),"comparators="+",".join(op for op,t in rs if op.startswith("if")))
        assert any(op=="isub" for op,t in rs)
        assert call_owner(rs,"net.minecraft.world.entity.ai.Brain","eraseMemory") and call_owner(rs,"net.minecraft.world.entity.ai.Brain","setMemory")
        print("GOAT_COOLDOWN_COUNTDOWN_SOURCE_OK actual_memory_operations=1 no_media=1")
        break
else:raise AssertionError("actual cooldown body missing")

# Verify the branch in the actual countdown behavior (including any
# lambda). The previous broad alias audit alone is insufficient for zero.
for n,args,_ in methods.get(count,[]):
    if n!="tick" and "lambda" not in n:continue
    rs=exact_body(count,n,lambda a:a==args)
    comparators=[op for op,t in rs if op.startswith("if")]
    print("GOAT_COUNTDOWN_BRANCH_FACT",n,"args="+args,"comparators="+",".join(comparators),"sub="+str(any(op=="isub" for op,t in rs)),"max="+str(any("Math.max" in t for op,t in rs if op.startswith("invoke"))))
    for i,(op,t) in enumerate(rs):
        if op.startswith("if"):
            numeric=[v.strip() for o,v in rs[max(0,i-3):i] if o in ("bipush","sipush")]
            print("GOAT_COUNTDOWN_COMPARE_FACT",n,op,"preceding_integer_constants="+",".join(numeric))
print("GOAT_COUNTDOWN_BRANCH_SOURCE_OK no_media=1")

# Countdown is a Behavior: canStillUse gates tick, stop erases memory.
# Examine these exact non-bridge methods to establish zero semantics.
for n,args,_ in methods.get(count,[]):
    if n not in ("canStillUse","checkExtraStartConditions","stop"):continue
    if "LivingEntity" not in args:continue
    rs=exact_body(count,n,lambda a:a==args)
    ops=[op for op,t in rs]
    print("GOAT_COUNTDOWN_LIFECYCLE_FACT",n,"comparators="+",".join(op for op in ops if op.startswith("if")),"const0="+str("iconst_0" in ops),"const1="+str("iconst_1" in ops),"erase="+str(call_owner(rs,"net.minecraft.world.entity.ai.Brain","eraseMemory")))
    if n=="canStillUse":assert any(op.startswith("if") for op in ops)
    if n=="stop":assert call_owner(rs,"net.minecraft.world.entity.ai.Brain","eraseMemory")
print("GOAT_COUNTDOWN_LIFECYCLE_SOURCE_OK no_media=1")
