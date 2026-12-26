"""Factual 1.21.1 server data and bounded method summaries.

Only numeric spawn rows, tag names and method facts are emitted. No
archive contents, code/disassembly, assets, or mapping files retained.
"""
import hashlib, io, json, re, subprocess, sys, zipfile
from pathlib import Path
server,mapping,inner=map(Path,sys.argv[1:4])
raw=server.read_bytes(); names=mapping.read_bytes()
assert hashlib.sha1(raw).hexdigest()=="59353fb40c36d304f2035d51e7d6e6baa98dc05c"
assert hashlib.sha1(names).hexdigest()=="03f8985492bda0afc0898465341eb0acef35f570"
audio=(".ogg",".wav",".mp3",".flac",".m4a",".mid",".midi",".opus")
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    assert not any(n.lower().endswith(audio) for n in z.namelist())
    entries=[n for n in z.namelist() if n.startswith("META-INF/versions/") and n.endswith(".jar")]
    assert len(entries)==1; data=z.read(entries[0])
with zipfile.ZipFile(io.BytesIO(data)) as z:
    assert not any(n.lower().endswith(audio) for n in z.namelist())
    prefix="data/minecraft/worldgen/biome/"
    rows=[]
    for name in sorted(z.namelist()):
        if not name.startswith(prefix) or not name.endswith(".json"):continue
        obj=json.loads(z.read(name))
        for category,spawns in obj.get("spawners",{}).items():
            for row in spawns:
                if row.get("type")=="minecraft:armadillo":
                    rows.append((name.removeprefix(prefix).removesuffix(".json"),category,row["weight"],row["minCount"],row["maxCount"]))
    assert rows and all(r[1]=="creature" for r in rows)
    for biome,kind,weight,minimum,maximum in rows:
        print(f"ARMADILLO_SPAWN_SOURCE biome={biome} kind={kind} weight={weight} minimum={minimum} maximum={maximum}")
    def resolve(reg,tag,stack=()):
        assert tag not in stack and len(stack)<16
        out=set()
        for entry in json.loads(z.read(f"data/minecraft/tags/{reg}/{tag}.json"))["values"]:
            if isinstance(entry,dict):
                assert entry.get("required",True);entry=entry["id"]
            if entry.startswith("#minecraft:"):out|=resolve(reg,entry.removeprefix("#minecraft:"),stack+(tag,))
            else:assert entry.startswith("minecraft:");out.add(entry.removeprefix("minecraft:"))
        return out
    floor=resolve("block","armadillo_spawnable_on")
    print("ARMADILLO_SPAWN_FLOOR_SOURCE ids="+",".join(sorted(floor)))
inner.write_bytes(data)

# Resolve the mapped Armadillo method names and callee names without
# printing Java source/bytecode. Identify factual bounds, saves, and
# predicates to guide separately authored Rust implementations.
class_map={};members={};active=None
for line in names.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):
        m=re.match(r"(.+) -> (.+):$",line)
        active=m.group(2).replace(".","/") if m else None
        if m: class_map[active]=m.group(1)
    elif active:
        method=re.search(r"\b([\w$]+)\(([^)]*)\).* -> (\w+)$",line)
        field=re.search(r"\s+([\w$]+) -> (\w+)$",line)
        if method:members.setdefault((active,method.group(3)),set()).add(method.group(1))
        elif field:members.setdefault((active,field.group(2)),set()).add(field.group(1))
cls=next(k for k,v in class_map.items() if v=="net.minecraft.world.entity.animal.armadillo.Armadillo")
targets={"pickNextScuteDropTime","customServerAiStep","addAdditionalSaveData","readAdditionalSaveData","brushOffScute","mobInteract","checkArmadilloSpawnRules","canSpawn","createAttributes","canStayRolledUp"}
selected={key[1]:vals&targets for key,vals in members.items() if key[0]==cls and vals&targets}
assert selected
dis=subprocess.run(["javap","-p","-c","-classpath",str(inner),cls.replace("/",".")],check=True,capture_output=True,text=True).stdout
current=None; summaries={}
for line in dis.splitlines():
    if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
        m=re.search(r"\s(\w+)\(",line);current=m.group(1) if m else None
    elif current in selected:
        m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
        if not m:continue
        op,details=m.groups()
        row=summaries.setdefault(current,{"numbers":set(),"fields":set(),"calls":set(),"math":set(),"branches":set(),"keys":set()})
        if op.startswith(("iconst_","fconst_","dconst_","lconst_")):row["numbers"].add(op.split("_",1)[1])
        elif op in ("bipush","sipush"):
            n=re.search(r"-?\d+",details)
            if n:row["numbers"].add(n.group())
        elif op.startswith("ldc"):
            n=re.search(r"//\s+(?:int|float|double|long)\s+([-+0-9.eEfdl]+)",details)
            if n:row["numbers"].add(n.group(1))
            k=re.search(r"//\s+String\s+([\w_]+)",details)
            if k and "scute" in k.group(1).lower():row["keys"].add(k.group(1))
        if op in ("iadd","isub","imul","idiv","fadd","fsub","fmul","fdiv","iinc"):row["math"].add(op)
        if op.startswith("if"):row["branches"].add(op)
        ref=re.search(r"//\s+(?:InterfaceMethod|Method|Field)\s+([\w/$]+\.)?([\w$]+):",details)
        if ref:
            owner=(ref.group(1) or cls+".").rstrip(".")
            vals=members.get((owner,ref.group(2)),set())
            if vals:
                display=class_map.get(owner,owner).rsplit(".",1)[-1]+"."+("/".join(sorted(vals)))
                if op.startswith("invoke"):row["calls"].add(display)
                else:row["fields"].add(display)
for key,row in sorted(summaries.items()):
    print("ARMADILLO_FACTUAL_METHOD names="+",".join(sorted(selected[key]))+" "+" ".join(f"{k}="+",".join(sorted(v)) for k,v in row.items()))
assert "pickNextScuteDropTime" in set().union(*selected.values())
assert summaries
print(f"ARMADILLO_SOURCE_FACTS_OK biomes={len(rows)} floor_ids={len(floor)} methods={len(summaries)} audio=0")
