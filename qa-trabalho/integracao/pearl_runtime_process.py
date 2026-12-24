"""CI-only actual process gate. No external assets or personal saves."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

PROBE = "--techcraft-qa-pearl-probe"
PERF = ("TECHCRAFT_MALHA_PARCIAL", "TECHCRAFT_ENTITY_FACE_ARRAY",
        "TECHCRAFT_PERF_HUD_EXATO", "TECHCRAFT_PERF_VISIBLE_QUEUE",
        "TECHCRAFT_PERF_FRUSTUM_MASK")
SLUG = "qa-pearl-clock"
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def clean_env():
    return {k:v for k,v in os.environ.items() if not (
        k.startswith(("TECHCRAFT_QA_", "TECHCRAFT_GERAL_", "TECHCRAFT_NASCENTES_", "TECHCRAFT_END_NAVIO_",
                      "TECHCRAFT_PERF_")) or k in PERF or k == "TECHCRAFT_JAVA_REF")}
def run(exe, args, cwd, env, ok, marker):
    p = subprocess.run([str(exe), *args], cwd=cwd, env=env, text=True,
                       encoding="utf-8", errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=120)
    print(p.stdout, end="")
    if (p.returncode == 0) != ok or marker not in p.stdout:
        raise RuntimeError(f"Unexpected process result {p.returncode}; expected {marker}")
def binding_marker(root, relative, mode, source, exe_sha):
    (root / "techcraft-geral-root.txt").write_text(
        f"TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo=previa-geral-25\nsource={source}\n"
        f"exe_sha256={exe_sha}\nrelative={relative}",encoding="utf-8")
    (root/"atualizador.txt").write_text("off\n",encoding="utf-8")
def environment(mode, root, jar):
    env=clean_env()
    env.update(TECHCRAFT_UPDATE_URL="off",JOGO_SEM_PAUSA="1")
    if mode=="normal":return env
    env.update(TECHCRAFT_GERAL_LAUNCH_MODE=mode,TECHCRAFT_GERAL_LAUNCH_ROOT=str(root),
               TECHCRAFT_JAVA_REF=str(jar))
    if mode=="T":
        env.update(TECHCRAFT_QA_END_NATIVO_ROOT=str(root),TECHCRAFT_QA_PHANTOM_ROOT=str(root),
                   TECHCRAFT_QA_PHANTOM_TIMING="1",TECHCRAFT_QA_PHANTOM_NATURAL="1",TECHCRAFT_QA_ICONES="1")
    if mode=="N":
        env.update(TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="1",TECHCRAFT_END_NAVIO_EXIGIR="1")
    if mode=="S":
        env["TECHCRAFT_NASCENTES_NOVO_MUNDO"]="1"
    if mode in ("M-A","M-B"):
        env.update(TECHCRAFT_QA_MALHA_AB_ROOT=str(root),TECHCRAFT_QA_MALHA_AB_MODE=mode[-1])
        if mode=="M-B":env.update({k:"1" for k in PERF})
    return env
def main():
    p=argparse.ArgumentParser()
    p.add_argument("--exe",required=True,type=Path)
    p.add_argument("--stage",required=True,type=Path)
    p.add_argument("--source",required=True)
    p.add_argument("--expected-pe-stack",type=int,choices=(1048576,8388608),default=1048576,
                   help="Exact PE stack reserve of the selected source baseline")
    args=p.parse_args()
    if len(args.source)!=40 or any(c not in "0123456789abcdef" for c in args.source.lower()):
        raise ValueError("Source must be full commit")
    if os.name=="nt":
        raw=args.exe.read_bytes(); pe=struct.unpack_from("<I",raw,0x3c)[0]
        magic=struct.unpack_from("<H",raw,pe+24)[0]
        assert raw[pe:pe+4]==b"PE\0\0" and magic==0x20b
        reserve,commit=struct.unpack_from("<QQ",raw,pe+24+72)
        print(f"PEARL_RUNTIME_PE_STACK reserve={reserve} commit={commit} expected={args.expected_pe_stack}")
        assert reserve==args.expected_pe_stack, "PE stack must equal selected baseline, not a larger reserve to mask a failure"
    with tempfile.TemporaryDirectory(prefix="tc-pearl-runtime-") as temp:
        pkg=Path(temp).resolve();exe=Path(shutil.copy2(args.exe.resolve(),pkg/args.exe.name))
        exe_sha=sha(exe)
        (pkg/"previa-manifesto.json").write_text(json.dumps({"tipo":"previa-geral-25","fonte":args.source,"sha256":exe_sha}),encoding="utf-8")
        jar=pkg/"synthetic-binding-only.jar";jar.write_bytes(b"Binding fixture, no Java asset")
        t=pkg/"qa-end-nativo";(t/"mundos").mkdir(parents=True)
        binding_marker(t,t.name,"T",args.source,exe_sha)
        run(args.stage.resolve(),[str(t)],pkg,clean_env(),True,"PEARL_RUNTIME_STAGE_OK")
        scene=t/"mundos"/SLUG/"mundo.dvxl"
        original=sha(scene)
        # Each non-T mode carries the SAME signed room bytes; real binding
        # is authenticated before the probe refuses the mode.
        run(exe,[PROBE],pkg,environment("normal",pkg,jar),False,"PEARL_RUNTIME_PROCESS_REFUSED")
        assert sha(scene)==original
        for mode,leaf in (("N","mundo-livre"),("S","mundo-nascentes-piloto")):
            root=pkg/leaf;shutil.copytree(t,root)
            binding_marker(root,leaf,mode,args.source,exe_sha)
            source=root/"mundos"/SLUG/"mundo.dvxl"
            env=environment(mode,root,jar)
            run(exe,["--techcraft-launch-root-check"],root,env,True,f"TECHCRAFT_LAUNCH_ROOT_OK mode={mode}")
            run(exe,[PROBE],root,env,False,"PEARL_RUNTIME_PROCESS_REFUSED")
            assert sha(source)==original
        pair=pkg/("malha-ab-"+"1"*32);pair.mkdir()
        (pair/"identidade.txt").write_text(f"exe_sha256={exe_sha}\njava_sha256={sha(jar)}\nsave_inicial_sha256={original}\n",encoding="utf-8")
        for mode,leaf in (("M-A","A"),("M-B","B")):
            root=pair/leaf;shutil.copytree(t,root)
            binding_marker(root,pair.name+"/"+leaf,mode,args.source,exe_sha)
            source=root/"mundos"/SLUG/"mundo.dvxl"
            env=environment(mode,root,jar)
            run(exe,["--techcraft-launch-root-check"],root,env,True,f"TECHCRAFT_LAUNCH_ROOT_OK mode={mode}")
            run(exe,[PROBE],root,env,False,"PEARL_RUNTIME_PROCESS_REFUSED")
            assert sha(source)==original
        env=environment("T",t,jar)
        run(exe,["--techcraft-launch-root-check"],t,env,True,"TECHCRAFT_LAUNCH_ROOT_OK mode=T")
        marker=t/"mundos"/SLUG/"qa-pearl-world.txt"
        old=marker.read_bytes();marker.write_bytes(b"wrong scene marker")
        run(exe,[PROBE],t,env,False,"PEARL_RUNTIME_PROCESS_REFUSED")
        assert sha(scene)==original
        marker.write_bytes(old)
        run(exe,[PROBE],t,env,True,"PEARL_RUNTIME_PROCESS_OK authenticated_t=1 debit=1 cooldown=1 sprite_vertices=12 interpolation=1 prl1_reopen=1 impact=1 damage5=1 portal_refused=2 settled_plain=1")
        assert sha(scene)!=original and scene.read_bytes().startswith(b"DVXL")
        print("PEARL_RUNTIME_MODES_OK normal_off=1 n_off=1 s_off=1 ma_off=1 mb_off=1 bad_marker=1 t=1")
if __name__=="__main__":main()
