"""Prove narrow source/feature scope instead of relying on a green build."""
import json, subprocess, tomllib
from pathlib import Path
root=Path(__file__).resolve().parents[2]
m=json.loads((Path(__file__).parent/"astra_native_199_204_manifest.json").read_text(encoding="utf-8"))
def git(*a):return subprocess.check_output(["git","-C",str(root),*a],text=True,encoding="utf-8").strip()
def raw(ref,p):return subprocess.check_output(["git","-C",str(root),"show",f"{ref}:{p}"])
assert git("rev-parse","HEAD^")=="36789ffe72a73093c20806680a1544e17d23d560"
assert git("rev-parse","HEAD^^")=="53e47af2d960d72cf9096730847ac762f5dccbe2"
assert git("rev-parse","HEAD^^^")=="e2f7f353df1dda27093bda6419ed5b98969a3be7"
assert git("rev-parse","HEAD^^^^")=="9a844d54bb558daf07482980a406b47917c9460c"
assert git("rev-parse","HEAD^^^^^")=="1d49617ce04863cbadf0f9fa2ea7104e4ae28c21"
assert git("rev-parse","HEAD^^^^^^")==m["base"]
changed=set(git("diff","--name-only",m["base"],"HEAD").splitlines())
assert changed==set(m["paths"]),(changed-set(m["paths"]),set(m["paths"])-changed)
for p,e in m["rigs"].items():
    assert git("rev-parse",f"{e['head']}:{p}")==e["sha"],p
    assert not git("ls-tree",m["base"],"--",p),p
    if e["exact"]:assert git("rev-parse",f"HEAD:{p}")==e["sha"],p
old=tomllib.loads(raw(m["base"],"jogo/Cargo.toml").decode("utf-8"))
new=tomllib.loads(raw("HEAD","jogo/Cargo.toml").decode("utf-8"))
assert new["features"].pop("visual-approved-native-rigs")==["render"]
assert new==old,"changed feature graph or dependency/target"
assert len(m["rigs"])==24
assert sum(e["exact"] for e in m["rigs"].values())==20
assert all(p.endswith((".rs",".wgsl")) for p in m["rigs"])
for p in ("jogo/src/mobs.rs","jogo/src/farm_save.rs","jogo/src/save.rs","jogo/src/world.rs","jogo/src/aldeia_zumbi.rs","jogo/src/horse.rs","jogo/src/render/cat_arena.rs","jogo/src/mob_model.rs","jogo/src/texture.rs","jogo/src/audio.rs","jogo/src/soundpack.rs","jogo/src/render/pigs_ui.rs","jogo/Cargo.lock"):
    assert raw(m["base"],p)==raw("HEAD",p),p
print("NATIVE_RIG_SOURCE_SCOPE_OK originals=24 exact=20 adapted=4 gameplay_files_changed=0 default_feature_unchanged=1 local_cat_qa_unchanged=1")
