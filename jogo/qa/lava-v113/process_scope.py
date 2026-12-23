"""Real executable process scope proof. Synthetic binding-only .jar, no assets."""
import hashlib,json,os,pathlib as P,shutil,subprocess,sys,tempfile

exe=P.Path(sys.argv[1]).resolve()
app_mode="--app" in sys.argv[2:]
source="de89b9436563ee93e5e8bd8e66a7f83af32307d0"
clean={k:v for k,v in os.environ.items() if not k.startswith("TECHCRAFT_")}
magic=b"TECHCRAFT QA LAVA V113 ROOT 1\n"
world_marker=b"TECHCRAFT QA LAVA V113 WORLD 1\n"
slug="qa-lava-nether-v113"
def sha(b):return hashlib.sha256(b).hexdigest()
with tempfile.TemporaryDirectory(prefix="tc-lava-v113-scope-") as temp:
    pkg=P.Path(temp); target=pkg/("techcraft.exe" if os.name=="nt" else "techcraft")
    shutil.copy2(exe,target); digest=sha(target.read_bytes());kind="previa-geral-24"
    (pkg/"previa-manifesto.json").write_text(json.dumps({"tipo":kind,"fonte":source,"sha256":digest}),encoding="utf8")
    ref=pkg/"synthetic-binding-only.jar";ref.write_bytes(b"not an asset; probe exits before runtime data loading")
    def make_root(mode,leaf,marker=True):
        root=pkg/leaf;(root/"mundos").mkdir(parents=True)
        (root/"atualizador.txt").write_text("off",encoding="ascii")
        (root/"techcraft-geral-root.txt").write_text(f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={kind}\nsource={source}\nexe_sha256={digest}\nrelative={leaf}",encoding="ascii")
        if marker:(root/"qa-lava-v113-root.txt").write_bytes(magic)
        env=dict(clean,TECHCRAFT_UPDATE_URL="off",TECHCRAFT_GERAL_LAUNCH_MODE=mode,TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),TECHCRAFT_JAVA_REF=str(ref))
        if mode=="T":
            env.update(TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),
                       TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1")
        if mode=="N":env.update(TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
        if mode=="S":env.update(TECHCRAFT_NASCENTES_NOVO_MUNDO="1")
        return root,env
    def run(root,env,arg,match=None,code=0):
        p=subprocess.run([str(target),arg],cwd=root,env=env,capture_output=True,text=True,timeout=180)
        out=p.stdout+p.stderr;print(out,flush=True)
        assert p.returncode==code and (match is None or match in out),(p.returncode,code,match,out)
        return out
    t,te=make_root("T","qa-end-nativo",False)
    n,ne=make_root("N","mundo-livre",True)
    s,se=make_root("S","mundo-nascentes-piloto",True)
    probe="--techcraft-lava-v113-probe";prepare="--techcraft-lava-v113-prepare"
    off=run(t,te,probe,"LAVA_RUNTIME_SCOPE_OK on=0 registry=941 classify=0")
    run(t,te,prepare,"LAVA_RUNTIME_REFUSED",1)
    (t/"qa-lava-v113-root.txt").write_bytes(magic)
    run(t,te,prepare,"LAVA_RUNTIME_PREPARE_OK")
    signed=t/"mundos"/slug/"mundo.dvxl";original=signed.read_bytes()
    run(t,te,prepare,"LAVA_RUNTIME_REFUSED",1);assert signed.read_bytes()==original
    # Marker present in N, S, and normal path must never grant scope.
    for dest,env in [(n,ne),(s,se),(pkg,clean)]:
        world=dest/"mundos"/slug;world.mkdir(parents=True,exist_ok=True)
        (world/"mundo.dvxl").write_bytes(original);(world/"qa-lava-v113-world.txt").write_bytes(world_marker)
        (dest/"qa-lava-v113-root.txt").write_bytes(magic)
        outcome=run(dest,env,probe,"LAVA_RUNTIME_OUTSIDE_T_OK")
        assert "LAVA_RUNTIME_SCOPE_OK on=0 registry=941 classify=0" in outcome
        assert (world/"mundo.dvxl").read_bytes()==original
    world_marker_path=signed.parent/"qa-lava-v113-world.txt";world_marker_path.write_bytes(b"wrong")
    run(t,te,probe,"LAVA_RUNTIME_WORLD_MARKER_REFUSED");assert signed.read_bytes()==original
    if app_mode:run(t,te,"--techcraft-lava-v113-app-probe","LAVA_APP_REFUSED",1);assert signed.read_bytes()==original
    world_marker_path.write_bytes(world_marker)
    early=run(t,te,"--techcraft-lava-v113-probe-early","LAVA_RUNTIME_OUTSIDE_T_OK")
    assert "LAVA_RUNTIME_SCOPE_OK on=0 registry=941 classify=0" in early
    assert signed.read_bytes()==original
    wrong=dict(te);wrong["TECHCRAFT_GERAL_LAUNCH_ROOT"]=str(n)
    run(t,wrong,probe,"TECHCRAFT_LAUNCH_ROOT_REFUSED",1);assert signed.read_bytes()==original
    on=run(t,te,probe,"LAVA_RUNTIME_SESSION_OK")
    assert "LAVA_RUNTIME_SCOPE_OK on=1 registry=982 classify=1" in on
    legacy=lambda out:next(x for x in out.splitlines() if x.startswith("LAVA_RUNTIME_LEGACY_BYTES "))
    assert legacy(off)==legacy(on),(legacy(off),legacy(on))
    # Signed source after two saves remains valid, dry and marked.
    assert signed.read_bytes()==original
    if app_mode:
        run(n,ne,"--techcraft-lava-v113-app-probe","LAVA_APP_REFUSED",1)
        run(t,te,"--techcraft-lava-v113-app-probe","LAVA_APP_T_OK")
        assert (t/"mundos"/"qa-controle-agua-v113"/"mundo.dvxl").is_file()
        print("LAVA_APP_PROCESS_MATRIX_OK valid_T=1 wrong_marker=1 N_refused=1",flush=True)
    assert not list(pkg.rglob("jogo.log"))
    print("LAVA_RUNTIME_MATRIX_OK T=1 N=1 S=1 normal=1 missing_root=1 bad_world=1 wrong_binding=1 early=1 overwrite=1 reopens=2 exact_cycle=1 legacy_exact_sha=1 no_log=1",flush=True)
