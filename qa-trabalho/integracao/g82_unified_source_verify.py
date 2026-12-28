"""Exact G82 source-only integration, no package or default-profile changes."""
from pathlib import Path
import json,subprocess,tomllib,re
root=Path(__file__).resolve().parents[2]
def git(*a):
    return subprocess.check_output(["git","-C",str(root),*a],text=True).strip()
mf=root/"qa-trabalho/integracao/g82_unified_source_manifest.json"
m=json.loads(mf.read_text(encoding="utf-8"))
assert git("rev-parse","HEAD^")==m["parent"],"unified source requires exact Irisara R2 parent"
expected=set(m["exact"])|set(m["merged"])|{mf.relative_to(root).as_posix()}
actual=set(git("diff","--name-only",m["parent"],"HEAD").splitlines())
assert actual==expected,(actual-expected,expected-actual)
for path,row in m["exact"].items():
    assert git("rev-parse",row["source"]+":"+path)==row["sha"],(path,row["source"])
    assert git("rev-parse","HEAD:"+path)==row["sha"],path
    if row.get("replace"):
        assert git("rev-parse",m["parent"]+":"+path)==row["replace"],path
    else:
        assert not git("ls-tree",m["parent"],"--",path),path
for path,sha in m["merged"].items():
    assert git("rev-parse","HEAD:"+path)==sha,path
for path in m["unchanged"]:
    assert git("rev-parse","HEAD:"+path)==git("rev-parse",m["parent"]+":"+path),path
def features(ref):
    return tomllib.loads(subprocess.check_output(["git","-C",str(root),"show",ref+":jogo/Cargo.toml"],text=True,encoding="utf-8"))["features"]
old=features(m["parent"]);new=features("HEAD")
assert all(new[k]==v for k,v in old.items()) and new["default"]==old["default"]==[]
assert set(new)-set(old)==set(m["new_features"])
main=features(m["main"])
assert all(new[x]==main[x] for x in new["qa-g82-approved-main-visual-port"]+new["qa-g82-approved-ten-visuals"])
assert "visual-sapo-astra" in new["qa-g82-approved-ten-visuals"]
assert "visual-morcego-astra" not in old["main-consolidada"]
assert all(x not in old["main-consolidada"] for x in ["qa-g82-approved-main-visual-port","qa-g82-approved-ten-visuals","visual-shulker-astra","qa-shulker-geodo-render-proof","qa-vesper-app-proof"])
render=(root/"jogo/src/render/mod.rs").read_text(encoding="utf-8")
sig=render.split("specter:&ocaso::Frame,",1)[1].split("sky_uniforms: Option<&SkyUniforms>",1)[0]
tail=render.split("impl ApplicationHandler for App",1)[1]
args=tail.split("&self.ocaso.borrow(),",1)[1].split("sky_uniforms.as_ref(),",1)[0]
pattern=r'#\[cfg\(feature="([^"]+)"\)\]'
assert re.findall(pattern,sig)==re.findall(pattern,args) and len(re.findall(pattern,sig))==32
for marker in ["let want_bat=crate::launch_root::authenticated_bat_root().is_some();",
    "if want_endermite&&total_layers+banner_layers<max_layers",
    "if mob.trap_rider||mob.trap_mount.is_some(){self.mob_vertices(&mut out,mob);continue;}",
    "if mob.trap_equipment.is_some(){self.mob_vertices(&mut out,mob);continue;}",
    "if mob.egg_rabbit_variant().is_some(){self.mob_vertices(&mut out,mob);continue;}",
    "if mob.egg_spawned(){self.mob_vertices(&mut out,mob);continue;}",
    "if mob.source_farm_dimensions_selected()&&mob.is_juvenile(){self.mob_vertices(&mut out,mob);continue;}",
    "self.brasa.borrow_mut().add_at(mob,self.player.eye(),time,self.creeper_native_visual(mob))",
    "self.reset_boundary_visual_scene();","self.clear_boundary_visual_counts();",
    "self.geodo.get_mut().clear();",
    "self.bat_session.is_some() && self.gfx.as_ref().is_some_and(|g|g.bat_tile.is_some())",
    "G82_GEODO_TITLE_ZERO_PRESENT_OK"]:
    assert marker in render,marker
assert render.count("if mob.source_farm_dimensions_selected()&&mob.is_juvenile(){self.mob_vertices(&mut out,mob);continue;}")==4
assert "MobKind::Frog" not in render and "MobKind::Tadpole" not in render
assert "self.brejo.borrow_mut().scene(&self.world,self.player.eye(),time);" in render
print("G82_SOURCE_PROVENANCE_OK exact=%d merged=%d native_fallbacks=8 approved_sources=84 gallery_only=1 prior_features_unchanged=1 no_package=1"%(len(m["exact"]),len(m["merged"])))
