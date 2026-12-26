"""Goat ram policy factual fields and provider intervals. No source code or assets."""
import hashlib,re,subprocess,sys,zipfile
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
