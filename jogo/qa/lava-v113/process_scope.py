"""Real G25 executable QA coexistence proof. Stages are synthetic, no assets."""
import hashlib,json,os,pathlib as P,re,shutil,struct,subprocess,sys,tempfile
exe=P.Path(sys.argv[1]).resolve()
lava_stage=P.Path(sys.argv[2]).resolve()
red_stage=P.Path(sys.argv[3]).resolve()
app_mode="--app" in sys.argv[4:]
source="c7060e03e8890ba90afc14c85c8cdd3e08bd93db"
clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
slug="qa-lava-nether-v113";rsb="qa-bloco-redstone"
root_marker="qa-lava-v113-root.txt";world_marker="qa-lava-v113-world.txt"
lpaths=[root_marker,f"mundos/{slug}/{world_marker}",f"mundos/{slug}/meta.cfg",f"mundos/{slug}/mundo.dvxl"]
rpaths=["qa-redstone-block-root.txt",f"mundos/{rsb}/meta.cfg",f"mundos/{rsb}/mundo.dvxl"]
def sha(b):return hashlib.sha256(b).hexdigest()
def copy_stage(stage,dest,paths):
    assert sorted(x.relative_to(stage).as_posix() for x in stage.rglob("*") if x.is_file())==sorted(paths)
    for p in paths:
        f=stage/p;s=dest/p;assert f.is_file() and not f.is_symlink() and not s.exists()
        s.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(f,s)
        assert sha(f.read_bytes())==sha(s.read_bytes())
with tempfile.TemporaryDirectory(prefix="tc-g25-lava-") as temp:
    pkg=P.Path(temp);target=pkg/("techcraft.exe" if os.name=="nt" else "techcraft")
    shutil.copy2(exe,target);binary=target.read_bytes();digest=sha(binary);kind="previa-geral-26"
    if os.name=="nt":
        # Evidence only, never modify the executable or its linker limits.
        pe=struct.unpack_from("<I",binary,60)[0]
        assert binary[pe:pe+4]==b"PE\0\0"
        optional=pe+24
        magic=struct.unpack_from("<H",binary,optional)[0]
        assert magic in (0x10b,0x20b)
        fmt="<QQ" if magic==0x20b else "<II"
        reserve,commit=struct.unpack_from(fmt,binary,optional+72)
        print(f"LAVA_PE_STACK reserve={reserve} commit={commit}",flush=True)
    del binary
    mf=pkg/"previa-manifesto.json"
    def manifest(cap=True):
        mf.write_text(json.dumps({"tipo":kind,"fonte":source,"sha256":digest,"lava_qa":cap,"redstone_qa":True,"relight_qa":True}),encoding="utf8")
    manifest()
    ref=pkg/"synthetic-binding-only.jar";ref.write_bytes(b"not an asset; no runtime Java resource")
    def make_root(mode,leaf):
        root=pkg/leaf;(root/"mundos").mkdir(parents=True)
        (root/"atualizador.txt").write_text("off",encoding="ascii")
        (root/"techcraft-geral-root.txt").write_text(f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={kind}\nsource={source}\nexe_sha256={digest}\nrelative={leaf}",encoding="ascii")
        env=dict(clean,TECHCRAFT_UPDATE_URL="off",TECHCRAFT_GERAL_LAUNCH_MODE=mode,TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_JAVA_REF=str(ref))
        if mode=="T":
            env.update(TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),
                TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1",
                TECHCRAFT_QA_REDSTONE_BLOCK="1",TECHCRAFT_QA_REDSTONE_BLOCK_ROOT=str(root),
                TECHCRAFT_QA_LIGHT_CLOSURE="1",TECHCRAFT_QA_DIRECT_SKY="1",
                TECHCRAFT_QA_LAVA_V113="1",TECHCRAFT_QA_LAVA_V113_ROOT=str(root))
        if mode=="N":env.update(TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
        if mode=="S":env.update(TECHCRAFT_NASCENTES_NOVO_MUNDO="1")
        if mode in ("M-A","M-B"):
            env.update(TECHCRAFT_QA_MALHA_AB_ROOT=str(root),TECHCRAFT_QA_MALHA_AB_MODE=mode[-1])
            if mode=="M-B":
                env.update({k:"1" for k in ("TECHCRAFT_MALHA_PARCIAL","TECHCRAFT_ENTITY_FACE_ARRAY","TECHCRAFT_PERF_HUD_EXATO","TECHCRAFT_PERF_VISIBLE_QUEUE","TECHCRAFT_PERF_FRUSTUM_MASK")})
        return root,env
    def run(root,env,arg,match=None,code=0):
        p=subprocess.run([str(target),arg],cwd=root,env=env,capture_output=True,text=True,timeout=240)
        out=p.stdout+p.stderr;print(out,flush=True)
        assert p.returncode==code and (match is None or match in out),(p.returncode,code,match,out)
        return out
    t,te=make_root("T","qa-end-nativo");n,ne=make_root("N","mundo-livre");s,se=make_root("S","mundo-nascentes-piloto")
    pair="malha-ab-"+"a"*32
    ma,mae=make_root("M-A",pair+"/A");mb,mbe=make_root("M-B",pair+"/B")
    copy_stage(lava_stage,t,lpaths);copy_stage(red_stage,t,rpaths)
    signed=t/"mundos"/slug/"mundo.dvxl";original=signed.read_bytes()
    red=(t/"mundos"/rsb/"mundo.dvxl").read_bytes()
    (t/"qa-redstone-probe.dvxl").write_bytes(red)
    stages_before={p:sha((lava_stage/p).read_bytes()) for p in lpaths}
    red_before={p:sha((red_stage/p).read_bytes()) for p in rpaths}
    probe="--techcraft-lava-v113-probe";check="--techcraft-launch-root-check"
    both=run(t,te,check,"LAVA_ROOT_SCOPE enabled=1 registry=982 redstone=1")
    assert "REDSTONE_ROOT_DVXL enabled=1 same_fixture=1 version=111 opened" in both
    assert "LIGHT_QA_PROCESS_OK closure=1 direct_sky=1" in both
    layers=lambda out:int(re.search(r"REDSTONE_ROOT_SCOPE enabled=[01] layers=(\d+)",out).group(1))
    both_layers=layers(both)

    for dest,env in [(n,ne),(s,se),(ma,mae),(mb,mbe),(pkg,clean)]:
        world=dest/"mundos"/slug;world.mkdir(parents=True,exist_ok=True)
        (world/"mundo.dvxl").write_bytes(original);(world/world_marker).write_bytes((lava_stage/f"mundos/{slug}/{world_marker}").read_bytes())
        (dest/root_marker).write_bytes((lava_stage/root_marker).read_bytes())
        (dest/"qa-redstone-probe.dvxl").write_bytes(red)
    (pkg/pair/"identidade.txt").write_text(f"exe_sha256={digest}\njava_sha256={sha(ref.read_bytes())}\nsave_inicial_sha256={sha(original)}",encoding="ascii")
    for dest,env in [(n,ne),(s,se),(ma,mae),(mb,mbe),(pkg,clean)]:
        outcome=run(dest,env,probe,"LAVA_RUNTIME_OUTSIDE_T_OK")
        assert "LAVA_RUNTIME_SCOPE_OK on=0 registry=941 classify=0" in outcome
        assert "LAVA_G25_SHAPE_SCOPE_OK on=0 levels=7 non_cube=0" in outcome
        assert (dest/"mundos"/slug/"mundo.dvxl").read_bytes()==original
        checked=run(dest,env,check,"LAVA_ROOT_SCOPE enabled=0 registry=941 redstone=0")
        assert "REDSTONE_ROOT_DVXL enabled=0 same_fixture=1 version=111 refused" in checked
        assert "LIGHT_QA_PROCESS_OK closure=0 direct_sky=0" in checked
        if dest!=pkg:
            bad=dict(env,TECHCRAFT_QA_LAVA_V113="1",TECHCRAFT_QA_LAVA_V113_ROOT=str(dest))
            run(dest,bad,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Flags",1)
    bad=dict(te);bad.pop("TECHCRAFT_QA_LAVA_V113_ROOT")
    run(t,bad,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Flags",1)
    wm=signed.parent/world_marker;marker=wm.read_bytes();wm.write_bytes(b"wrong")
    run(t,te,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Flags",1)
    if app_mode:run(t,te,"--techcraft-lava-v113-app-probe","TECHCRAFT_LAUNCH_ROOT_REFUSED Flags",1)
    wm.write_bytes(marker);assert signed.read_bytes()==original
    # Incomplete/wrong version is rejected before registry initialization.
    signed.write_bytes(original[:4]+(16).to_bytes(4,"little")+original[8:])
    run(t,te,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Flags",1)
    signed.write_bytes(original)

    manifest(False);run(t,te,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Flags",1)
    manifest("true");run(t,te,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest",1)
    older=json.loads(mf.read_text(encoding="utf8"));older["tipo"]="previa-geral-25";older["lava_qa"]=True
    mf.write_text(json.dumps(older),encoding="utf8")
    run(t,te,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Manifest",1)

    manifest()
    early=run(t,te,"--techcraft-lava-v113-probe-early","LAVA_RUNTIME_OUTSIDE_T_OK")
    assert "LAVA_RUNTIME_SCOPE_OK on=0 registry=947 classify=0" in early
    assert "LAVA_G25_SHAPE_SCOPE_OK on=0 levels=7 non_cube=0" in early
    wrong=dict(te,TECHCRAFT_GERAL_LAUNCH_ROOT=str(n))
    run(t,wrong,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED Root",1)
    on=run(t,te,probe,"LAVA_RUNTIME_SESSION_OK")
    assert "LAVA_V113_V111_MIXED_OK" in on and "LAVA_RUNTIME_SCOPE_OK on=1 registry=982 classify=1" in on
    assert "LAVA_G25_SHAPE_SCOPE_OK on=1 levels=7 non_cube=7" in on
    for phase in ("pour_open","flow_encode_and_negatives","flow_reopen","dry_reopen"):
        assert f"LAVA_RUNTIME_PHASE_OK phase={phase}" in on
    assert signed.read_bytes()==original
    mixed=bytes.fromhex(next(x.split(" ",1)[1] for x in on.splitlines() if x.startswith("LAVA_V113_V111_MIXED_HEX ")))
    # Same combined bytes cannot open with either capability absent.
    lava_only={k:v for k,v in te.items() if k not in ("TECHCRAFT_QA_REDSTONE_BLOCK","TECHCRAFT_QA_REDSTONE_BLOCK_ROOT")}
    red_only={k:v for k,v in te.items() if k not in ("TECHCRAFT_QA_LAVA_V113","TECHCRAFT_QA_LAVA_V113_ROOT")}
    signed.write_bytes(mixed)
    run(t,lava_only,probe,"LAVA_RUNTIME_REFUSED",1);assert signed.read_bytes()==mixed
    manifest(False)
    run(t,red_only,probe,"LAVA_RUNTIME_OUTSIDE_T_OK");assert signed.read_bytes()==mixed
    red_check=run(t,red_only,check,"LAVA_ROOT_SCOPE enabled=0 registry=947 redstone=1")
    assert layers(red_check)==both_layers

    manifest();signed.write_bytes(original)
    off=run(t,lava_only,probe,"LAVA_RUNTIME_SESSION_OK")
    assert "LAVA_G25_SHAPE_SCOPE_OK on=1 levels=7 non_cube=7" in off
    lava_check=run(t,lava_only,check,"LAVA_ROOT_SCOPE enabled=1 registry=982 redstone=0")
    assert layers(lava_check)+1==both_layers
    print(f"LAVA_G25_ATLAS_OK redstone_only={layers(red_check)} both={both_layers} lava_only={layers(lava_check)} delta_redstone=1 delta_lava=0",flush=True)

    assert signed.read_bytes()==original
    legacy=lambda out:next(x for x in out.splitlines() if x.startswith("LAVA_RUNTIME_LEGACY_BYTES "))
    assert legacy(on)==legacy(off)
    assert not any(sha((lava_stage/p).read_bytes())!=v for p,v in stages_before.items())
    assert not any(sha((red_stage/p).read_bytes())!=v for p,v in red_before.items())
    assert (t/"mundos"/rsb/"mundo.dvxl").read_bytes()==red
    if app_mode:
        run(n,ne,"--techcraft-lava-v113-app-probe","LAVA_APP_REFUSED",1)
        app=run(t,te,"--techcraft-lava-v113-app-probe","LAVA_APP_T_OK")
        assert "LAVA_G25_APP_SWITCH_OK" in app
        assert (t/"mundos"/"qa-controle-agua-v113"/"mundo.dvxl").is_file()
        assert (t/"mundos"/rsb/"mundo.dvxl").read_bytes()==red
    assert not list(pkg.rglob("jogo.log"))
    print("LAVA_G25_COHABIT_OK T=1 N=1 S=1 M=2 normal=1 incomplete=6 wrong_binding=1 early=1 V111=1 V113=1 mixed=1 mixed_off=2 relight_pair=1 atlas_delta_lava=0 stage_hashes=7 app="+str(int(app_mode))+" legacy_exact=1",flush=True)
