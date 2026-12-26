"""Factual source check: exact float arithmetic and selected state branch.
No class bytes, disassembly, or mapping content is emitted or committed.
"""
import hashlib, io, re, subprocess, sys, zipfile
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
inner.write_bytes(data)
lines=names.decode().splitlines(); header="net.minecraft.world.entity.animal.armadillo.Armadillo -> "
cls=None; damage_cls=None; methods={}
for line in lines:
    if line.startswith("net.minecraft.world.damagesource.DamageSource -> "):damage_cls=line.split(" -> ")[1].rstrip(":")
    if line.startswith(header):cls=line[len(header):].rstrip(":")
assert cls and damage_cls
start=next(i for i,line in enumerate(lines) if line.startswith(header))
for line in lines[start+1:]:
    if line and not line[0].isspace() and not line.startswith("#"):break
    m=re.search(r"\b([\w$]+)\(([^)]*)\).* -> (\w+)$",line)
    if m:methods.setdefault(m.group(1),[]).append((m.group(2),m.group(3)))
hurt=next(obf for args,obf in methods["hurt"] if args=="net.minecraft.world.damagesource.DamageSource,float")
scared={obf for name,rows in methods.items() if ("scared" in name.lower() or "rolled" in name.lower()) for args,obf in rows if args==""}
assert scared
dis=subprocess.run(["javap","-p","-c","-classpath",str(inner),cls],check=True,capture_output=True,text=True).stdout
active=False;ins=[];calls=[]
for line in dis.splitlines():
    if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
        active=bool(re.search(r"\bboolean\s+"+re.escape(hurt)+r"\("+re.escape(damage_cls)+r",\s*float\);$",line))
    elif active:
        m=re.match(r"\s*\d+:\s+(\w+)(.*)",line)
        if m:
            ins.append(m.group(1))
            if "Method " in m.group(2):calls.append((len(ins)-1,m.group(2)))
sequence=["fconst_1","fsub","fconst_2","fdiv"]
at=next(i for i in range(len(ins)-3) if ins[i:i+4]==sequence)
assert any(op in ("ifeq","ifne") for op in ins[:at])
assert any(i<at and any(re.search(r"(?:\.|Method\s+)"+re.escape(name)+r":\(\)Z",desc) for name in scared) for i,desc in calls)
assert "invokespecial" in ins[at+4:]
print("ARMADILLO_SHELL_SOURCE_OK state_guard=1 subtract_1=1 divide_2=1 delegated=1 audio=0")
