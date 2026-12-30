"""Private build/stage/verify helpers. No local third-party art is read or shipped."""
import hashlib,json,os,re,shutil,stat,struct,subprocess,sys,time,zipfile,zlib
from pathlib import Path

REPO=Path(__file__).resolve().parents[2]
SELECT=REPO/"jogo/qa/approved-native-visual/selection.json"
SPEC=json.loads(SELECT.read_text(encoding="utf-8"))
ROWS=SPEC["worlds"]
PRODUCT="TechCraft-Modelos"
EXE=PRODUCT+".exe"
MANIFEST="manifesto-modelos.json"
PRIVATE="approved-composite-private-proof.cfg"
PRIVATE_BYTES=b"TECHCRAFT PRIVATE COMPOSITE PROOF 1\n"
FILES={EXE,MANIFEST,"Jogar-Modelos.cmd","LEIA-TESTE.txt","atualizador.txt","ROTA-GATO.txt"}
for row in ROWS:
    FILES.add(row["root_marker"])
    FILES.update(f'mundos/{row["slug"]}/{f}' for f in ("mundo.dvxl","meta.cfg",row["room_marker"]))
assert len(ROWS)==6 and len(FILES)==29

def sha(p):
    h=hashlib.sha256()
    with p.open("rb") as f:
        for buf in iter(lambda:f.read(1024*1024),b""):h.update(buf)
    return h.hexdigest()

def plain(p,dir=False):
    st=p.lstat()
    assert not p.is_symlink() and not getattr(st,"st_file_attributes",0)&0x400,p
    assert (stat.S_ISDIR(st.st_mode) if dir else stat.S_ISREG(st.st_mode)),p
    return p
def write(p,bytes_):
    with p.open("xb") as f:f.write(bytes_)
def copy(src,dst):
    plain(src);assert not dst.exists() and not dst.is_symlink(),dst
    with src.open("rb") as r,dst.open("xb") as w:shutil.copyfileobj(r,w)
    assert sha(src)==sha(dst)
def inventory(root):
    plain(root,True);out={}
    for base,dirs,files in os.walk(root,followlinks=False):
        b=Path(base);plain(b,True)
        for name in dirs:plain(b/name,True)
        for name in files:
            p=plain(b/name)
            k=p.relative_to(root).as_posix()
            assert k.casefold() not in {x.casefold() for x in out}
            out[k]={"size":p.stat().st_size,"sha256":sha(p)}
    return out
def expected_dirs():
    return {str(Path(f).parent).replace("\\","/") for f in FILES if "/" in f}|{"mundos"}
def only_dirs(root):
    dirs=set()
    for b,d,f in os.walk(root):
        for n in d:dirs.add((Path(b)/n).relative_to(root).as_posix())
    assert dirs==expected_dirs(),dirs

def meta(p):
    return dict(line.split("=",1) for line in plain(p).read_text(encoding="utf-8").splitlines() if "=" in line)
def assert_room(root,row):
    d=plain(root/"mundos"/row["slug"],True)
    assert set(p.name for p in d.iterdir())=={"mundo.dvxl","meta.cfg",row["room_marker"]}
    m=meta(d/"meta.cfg");assert m["name"]==row["name"] and int(m["seed"])==row["seed"]
    assert plain(d/"mundo.dvxl").stat().st_size>64
    assert plain(d/row["room_marker"]).read_bytes()==row["room_sign"].encode("ascii")
    assert plain(root/row["root_marker"]).read_bytes()==row["root_sign"].encode("ascii")

def verify(root):
    files=inventory(root);assert set(files)==FILES,(set(files)-FILES,FILES-set(files));only_dirs(root)
    m=json.loads((root/MANIFEST).read_text(encoding="utf-8"))
    assert m["production_source"]==SPEC["source"] and m["technical_run"]==SPEC["technical_run"]
    assert m["worlds"]==[r["slug"] for r in ROWS] and m["atualizador"]=="off"
    assert m["features"]==SPEC["features"] and re.fullmatch(r"[0-9a-f]{40}",m["package_source"])
    assert m["files"]=={k:v for k,v in files.items() if k!=MANIFEST}
    assert m["exe_sha256"]==files[EXE]["sha256"]
    assert (root/"atualizador.txt").read_bytes()==b"off\n"
    for r in ROWS:assert_room(root,r)
    print("COMPOSITE_PACKAGE_EXACT_OK files=29 worlds=6 exe=1",flush=True)
    return m

def clean_env(work):
    env={k:v for k,v in os.environ.items() if not k.upper().startswith("TECHCRAFT_") and k.upper()!="TEXTURAS_MINECRAFT"}
    for n in ("empty-java","empty-appdata"):(work/n).mkdir(exist_ok=True)
    env.update(MINECRAFT_HOME=str(work/"empty-java"),APPDATA=str(work/"empty-appdata"),
        TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1",SONS_MINECRAFT="off",DADOS_MINECRAFT="off")
    return env

def process(exe,test,root,env,log,xvfb=False):
    args=[str(exe),test,"--ignored","--nocapture","--test-threads=1"]
    if xvfb:args=["xvfb-run","-a",*args]
    r=subprocess.run(args,cwd=root,env=env,capture_output=True,encoding="utf-8",errors="strict",timeout=300)
    write(log,(r.stdout+r.stderr).encode("utf-8"));print(r.stdout+r.stderr,flush=True)
    assert r.returncode==0,(test,r.returncode)
    return r.stdout+r.stderr

def stage(work,release,author,examples,source,features):
    work=work.resolve();assert work.is_absolute();work.mkdir()
    assert features.split(",")==SPEC["features"]
    assert source==subprocess.check_output(["git","-C",str(REPO),"rev-parse","HEAD"],text=True).strip()
    scratch=work/"authors";scratch.mkdir()
    env=clean_env(work)
    ext=".exe" if os.name=="nt" else ""
    for row in ROWS:
        d=scratch/row["author"]
        if row["author"]=="fixture":
            msg=process(author,"approved_composite_package_author",work,dict(env,COMPOSITE_PACKAGE_AUTHOR_ROOT=str(d)),work/"author.log")
            assert "COMPOSITE_PACKAGE_AUTHOR_OK" in msg
        else:
            subprocess.check_call([str(plain(examples/(row["author"]+ext))),str(d)],cwd=work,env=env)
    root=work/PRODUCT;root.mkdir();(root/"mundos").mkdir()
    copy(plain(release),root/EXE)
    for n in ("Jogar-Modelos.cmd","LEIA-TESTE.txt"):
        copy(REPO/"jogo/qa/approved-native-visual"/n,root/n)
    write(root/"atualizador.txt",b"off\n")
    for i,row in enumerate(ROWS):
        d=plain(scratch/row["author"],True);worlds=plain(d/"mundos",True)
        # The selected trap author deliberately produces two other signed
        # native laboratory rooms with the existing storm/embedded
        # features. Validate their exact source-owned layout, then LEAVE
        # them in the isolated authors directory; never copy either room.
        auxiliaries={}
        if row["author"]=="qa_skeleton_trap_stage":
            auxiliaries={
                "cavalo-esqueleto-tempestade-natural":("Cavalo esqueleto - tempestade natural",b"TECHCRAFT SKELETON TRAP STORM ROOM 1\n"),
                "flechas-parede-e-recuperacao":("Flechas - parede e recuperação",b"TECHCRAFT EMBEDDED ARROW ROOM 1\n"),
            }
        actual=sorted(p.name for p in worlds.iterdir())
        expected=sorted([row["slug"],*auxiliaries])
        print(f"COMPOSITE_PACKAGE_AUTHOR_LAYOUT author={row['author']} actual={actual} expected={expected}",flush=True)
        assert actual==expected,(row["author"],actual,expected)
        for slug,(name,sign) in auxiliaries.items():
            aux=plain(worlds/slug,True)
            layout=sorted(p.name for p in aux.iterdir())
            print(f"COMPOSITE_PACKAGE_AUX_LAYOUT slug={slug} actual={layout}",flush=True)
            assert layout==["meta.cfg","mundo.dvxl","skeleton-trap-cena.cfg"],(slug,layout)
            assert meta(aux/"meta.cfg")=={"name":name,"seed":"956","mode":"survival"},slug
            assert plain(aux/"skeleton-trap-cena.cfg").read_bytes()==sign,slug
            raw=plain(aux/"mundo.dvxl");assert raw.stat().st_size>64,slug
            print(f"COMPOSITE_PACKAGE_AUX_EXCLUDED slug={slug} sha256={sha(raw)} retained_only_in_scratch=1",flush=True)
        world=plain(worlds/row["slug"],True)
        # Never copy a complete author tree: only exact room artifacts.
        if row["author"]=="qa_general53_native_hut_clock_stage":
            assert set(x.name for x in world.iterdir())=={"meta.cfg","mundo.dvxl"}
            route=plain(d/"COORDENADAS.txt").read_text(encoding="utf-8")
            line=[x for x in route.splitlines() if x.startswith("C: cabana NATURAL ")]
            assert len(line)==1 and re.fullmatch(r"C: cabana NATURAL x=-?\d+ z=-?\d+; gato residente previsto x=-?\d+ z=-?\d+",line[0])
            write(root/"ROTA-GATO.txt",(line[0]+"\nUse F3 e voe/caminhe ate a cabana.\n").encode("utf-8"))
        else:
            assert set(x.name for x in world.iterdir())=={"meta.cfg","mundo.dvxl",row["room_marker"]}
            assert plain(world/row["room_marker"]).read_bytes()==row["room_sign"].encode("ascii")
            assert plain(d/row["root_marker"]).read_bytes()==row["root_sign"].encode("ascii")
        dst=root/"mundos"/row["slug"];dst.mkdir()
        for name in ("meta.cfg","mundo.dvxl"):copy(world/name,dst/name)
        if row["author"]=="qa_general53_native_hut_clock_stage":
            # Genuine unmodified author save; only scope marker is new.
            write(dst/row["room_marker"],row["room_sign"].encode("ascii"))
        else:copy(world/row["room_marker"],dst/row["room_marker"])
        target=root/row["root_marker"]
        if not target.exists():copy(d/row["root_marker"],target)
        assert target.read_bytes()==row["root_sign"].encode("ascii")
        assert_room(root,row)
        # Deterministic initial native World menu order, even on NTFS.
        now=int(time.time())-10*i;os.utime(dst/"mundo.dvxl",(now,now))
    files=inventory(root);assert set(files)==FILES-{MANIFEST}
    m={"production_source":SPEC["source"],"package_source":source,"technical_run":SPEC["technical_run"],
       "features":features.split(","),"exe_sha256":sha(root/EXE),"worlds":[r["slug"] for r in ROWS],
       "atualizador":"off","personal_saves":False,"external_assets":False,"files":files}
    write(root/MANIFEST,(json.dumps(m,indent=2,sort_keys=True)+"\n").encode("utf-8"))
    verify(root)
    out=work/(PRODUCT+".zip")
    with zipfile.ZipFile(out,"x",zipfile.ZIP_DEFLATED,compresslevel=6) as z:
        for file in sorted(FILES):z.write(root/file,PRODUCT+"/"+file)
    write(work/"archive.sha256",(sha(out)+"\n").encode("ascii"))
    negative_zip_checks(work)
    return out

def extract(archive,dest):
    plain(archive);dest.mkdir()
    expected={PRODUCT+"/"+x for x in FILES}
    with zipfile.ZipFile(archive) as z:
        rows=z.infolist();names=[x.filename for x in rows]
        assert len(names)==29 and set(names)==expected and len({n.casefold() for n in names})==29
        for x in rows:
            assert not x.is_dir() and x.filename in expected
            assert not stat.S_ISLNK(x.external_attr>>16) and not x.external_attr&0x400
            assert x.file_size>0 and x.file_size<=256*1024*1024
            p=dest.joinpath(*x.filename.split("/"));p.parent.mkdir(parents=True,exist_ok=True)
            assert p.resolve().is_relative_to(dest.resolve())
            with z.open(x) as src,p.open("xb") as dst:shutil.copyfileobj(src,dst)
            assert p.stat().st_size==x.file_size
    p=dest/PRODUCT;verify(p);return p

def negative_zip_checks(work):
    expected=sorted(PRODUCT+"/"+x for x in FILES)
    cases={
        "traversal":["../outside-sentinel"]+expected[1:],
        "duplicate":[expected[1]]+expected[1:],
        "case_alias":[expected[0].upper()]+expected[1:],
        "symlink":expected,
        "reparse":expected,
    }
    for label,names in cases.items():
        archive=work/(label+"-refused.zip")
        with zipfile.ZipFile(archive,"x") as z:
            for i,name in enumerate(names):
                info=zipfile.ZipInfo(name)
                if i==0 and label=="symlink":info.create_system=3;info.external_attr=(stat.S_IFLNK|0o777)<<16
                if i==0 and label=="reparse":info.create_system=0;info.external_attr=0x400
                z.writestr(info,b"not a save")
        try:extract(archive,work/(label+"-refused-out"))
        except AssertionError:pass
        else:raise AssertionError("unsafe archive was accepted: "+label)
        assert not (work/"outside-sentinel").exists()
        assert not any((work/(label+"-refused-out")).iterdir()),label
    # Actual file-system reparse/junction defense, not only ZIP headers.
    if os.name=="nt":
        target=work/"junction-target";target.mkdir()
        write(target/"sentinel",b"untouched")
        link=work/"junction-refused"
        subprocess.check_call(["cmd.exe","/d","/c","mklink","/J",str(link),str(target)])
        try:
            try:plain(link,True)
            except AssertionError:pass
            else:raise AssertionError("reparse directory accepted")
            assert (target/"sentinel").read_bytes()==b"untouched"
        finally:link.rmdir()
    print("COMPOSITE_PACKAGE_REJECTED_OK traversal=1 duplicate=1 case_alias=1 symlink=1 reparse=1",flush=True)

def final(archive,stage,dest):
    assert sha(archive)==(stage/"archive.sha256").read_text(encoding="ascii").strip()
    a=verify(stage/PRODUCT);b=verify(extract(archive,dest));assert a==b
    print("COMPOSITE_DISTRIBUTION_SHA256 "+sha(archive),flush=True)

def png(w,h,seed):
    data=b"".join(b"\x00"+b"".join(bytes(((x*7+seed)%251,(y*11+2*seed)%251,170,255)) for x in range(w)) for y in range(h))
    def ch(t,p):return struct.pack(">I",len(p))+t+p+struct.pack(">I",zlib.crc32(t+p)&0xffffffff)
    return b"\x89PNG\r\n\x1a\n"+ch(b"IHDR",struct.pack(">IIBBBBB",w,h,8,6,0,0,0))+ch(b"IDAT",zlib.compress(data))+ch(b"IEND",b"")
def synthetic(path,local):
    with zipfile.ZipFile(path,"x",zipfile.ZIP_DEFLATED) as z:
        fields=[("block/stone",16,16)]
        if local:fields.extend([("entity/panda/panda",128,64),("entity/panda/brown_panda",128,64),("entity/cat/ocelot",64,32)]+[("entity/horse/"+x,64,64) for x in ("donkey","mule","horse_skeleton","horse_zombie")])
        for i,(name,w,h) in enumerate(fields):z.writestr("assets/minecraft/textures/"+name+".png",png(w,h,19+i*37))
    return sha(path)

def proof(archive,work,on,off):
    work.mkdir();env=clean_env(work)
    extension=".exe" if os.name=="nt" else ""
    for art in ("local","absent"):
        root=extract(archive,work/art);pack=root/"textures.zip";digest=synthetic(pack,art=="local")
        write(root/PRIVATE,PRIVATE_BYTES)
        p=root/("aggregate"+extension);copy(on,p)
        # Existing loader is selected explicitly only in this CI clone.
        options=dict(env,TEXTURAS_MINECRAFT=str(pack),COMPOSITE_PACKAGE_ART=art)
        msg=process(p,"approved_composite_package_aggregate",root,options,work/(art+"-aggregate.log"),os.name!="nt")
        assert "COMPOSITE_PACKAGE_AGGREGATE_OK" in msg and msg.count("COMPOSITE_PACKAGE_SIBLING_OK")==6
        prev=root/("prior"+extension);copy(off,prev)
        for label,reader in (("current",p),("prior",prev)):
            msg=process(reader,"approved_composite_package_reader",root,dict(options,COMPOSITE_PACKAGE_READER="aggregate"),work/(art+"-"+label+".log"))
            assert "COMPOSITE_PACKAGE_READER_OK" in msg
        assert sha(pack)==digest
    print("COMPOSITE_PACKAGE_AGGREGATE_AND_OLD_READERS_OK local=1 absent=1",flush=True)

if __name__=="__main__":
    op,*a=sys.argv[1:]
    if op=="stage":
        p=stage(*(Path(x).resolve() for x in a[:4]),*a[4:]);print(p,flush=True)
    elif op=="proof":proof(*(Path(x).resolve() for x in a))
    elif op=="verify":verify(Path(a[0]).resolve())
    elif op=="final":final(*(Path(x).resolve() for x in a))
    else:raise ValueError(op)
