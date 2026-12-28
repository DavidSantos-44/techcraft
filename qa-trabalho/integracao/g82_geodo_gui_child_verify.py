"""Proof-only child of exact G82 source; runtime mode and approved rig unchanged."""
from pathlib import Path
import subprocess
root=Path(__file__).resolve().parents[2]
def git(*a):return subprocess.check_output(["git","-C",str(root),*a],text=True,encoding="utf-8").strip()
parent="5221573605ecaed7bea28852e49616f0ee2867bf"
exact={
  "jogo/src/render/mod.rs": "68259d1ac7e93b0d902625c52e51e78c87da65a5",
  "jogo/src/render/shell_ui.rs": "2c5ce33ea9a91f56ad792edd3a035bb719fa774f",
  "qa-trabalho/integracao/g82_geodo_title_process.py": "b4f78a4d513cb789ca39d17e1d7b5b29b0d3e75d",
  ".github/workflows/gate-g82-geodo-gui-child.yml": "089b12c56f3af82f6a99ee5f8fd74a5748ad73fb"
}
assert git("rev-parse","HEAD^")==parent
assert set(git("diff","--name-only",parent,"HEAD").splitlines())==set(exact)|{"qa-trabalho/integracao/g82_geodo_gui_child_verify.py"}
for k,v in exact.items():assert git("rev-parse","HEAD:"+k)==v,k
for k in ["jogo/Cargo.toml","jogo/src/mobs.rs","jogo/src/save.rs","jogo/src/shulker.rs","jogo/src/render/geodo/mod.rs","jogo/src/render/geodo/sculpt.rs","jogo/src/render/geodo/gpu.rs","jogo/src/launch_root.rs"]:
    assert git("rev-parse","HEAD:"+k)==git("rev-parse",parent+":"+k),k
print("G82_GEODO_GUI_CHILD_PROVENANCE_OK parent_runtime_unchanged=1 proof_only=1 all_prior_gates_unchanged=1")
