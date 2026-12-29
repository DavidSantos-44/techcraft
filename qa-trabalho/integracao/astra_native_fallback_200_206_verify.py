"""Exact narrow native fallback source allowlist. No gameplay migration."""
import json,subprocess,tomllib
from pathlib import Path
root=Path(__file__).resolve().parents[2]
m=json.loads((Path(__file__).parent/"astra_native_fallback_200_206_manifest.json").read_text(encoding="utf-8"))
def git(*args):return subprocess.check_output(["git","-C",str(root),*args],text=True,encoding="utf-8").strip()
def raw(ref,p):return subprocess.check_output(["git","-C",str(root),"show",f"{ref}:{p}"])
assert git("rev-parse","HEAD^")=="e6e9540825f07dfbb0b2f60f0b90aacf63957bdd"
assert git("rev-parse","HEAD^^")=="b9476c09c83be79431712512f0b45bdc1211eee8"
assert git("rev-parse","HEAD^^^")=="9c51197c1dff72429d8565ae91d4e2d3177e506a"
assert git("rev-parse","HEAD^^^^")==m["base"]
changed=set(git("diff","--name-only",m["base"],"HEAD").splitlines())
assert changed==set(m["paths"]),(changed-set(m["paths"]),set(m["paths"])-changed)
for p,e in m["rigs"].items():
    assert git("rev-parse",f"{e['head']}:{p}")==e["sha"],p
    assert not git("ls-tree",m["base"],"--",p),p
    if e["exact"]:assert git("rev-parse",f"HEAD:{p}")==e["sha"],p
assert len(m["rigs"])==17 and sum(x["exact"] for x in m["rigs"].values())==14
assert all(p.endswith((".rs",".wgsl")) for p in m["rigs"])
old=tomllib.loads(raw(m["base"],"jogo/Cargo.toml").decode("utf-8"))
new=tomllib.loads(raw("HEAD","jogo/Cargo.toml").decode("utf-8"))
assert new["features"].pop("visual-approved-native-fallback")==["render"]
assert new==old
for p in ("jogo/src/mobs.rs","jogo/src/horse.rs","jogo/src/equine_cargo.rs","jogo/src/farm_save.rs","jogo/src/save.rs","jogo/src/world.rs","jogo/src/texpack.rs","jogo/src/render/equine_visual.rs","jogo/src/render/ocelot_visual_app.rs","jogo/src/render/skeleton_trap_app.rs","jogo/src/render/marfim/mod.rs","jogo/src/audio.rs","jogo/src/soundpack.rs","jogo/src/launch_root.rs","jogo/src/render/spawn_egg_app.rs","jogo/src/render/equine_egg_app.rs","jogo/Cargo.lock"):
    assert raw(m["base"],p)==raw("HEAD",p),p
print("NATIVE_FALLBACK_SOURCE_SCOPE_OK originals=17 exact=14 adapted=3 default_unchanged=1 no_gameplay_files=1 local_native_uv_files_exact=1")
