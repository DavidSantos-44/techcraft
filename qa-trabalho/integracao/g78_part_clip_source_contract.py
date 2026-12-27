"""The proof is scoped only to G78 exact immutable rig geometry/shaders.
Do not silently permit source drift or a new rig shadow path."""
import json, subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[2]
expected={
  "jogo/src/render/carving.rs": "aef70a16e43824d5842fc347ec2cba9f4b0b7fcd",
  "jogo/src/render/brasa/skin.wgsl": "fb85a2bddee2f2a314600693868d503aa489030b",
  "jogo/src/render/brasa/mod.rs": "9f7eae7d56c1577edc97ad26dd9c9163a85b5e61",
  "jogo/src/render/brasa/sculpt.rs": "260ce259cff2f61be7aaa9bc197288e033f69b96",
  "jogo/src/render/trama/skin.wgsl": "34c72f2b9d41712ed3f455bc7947166fe91e5400",
  "jogo/src/render/trama/mod.rs": "89d3ee80a4b9695185ea2cacf5b5c03a9ec31a7c",
  "jogo/src/render/trama/sculpt.rs": "f02527d4adedcba9bef2139a52a42fecb1b8baf8",
  "jogo/src/render/forja/skin.wgsl": "138bd2ddc1b785f1e2a307b24153b9edf72b2a2b",
  "jogo/src/render/forja/mod.rs": "436373acc01f8137e56b0be8cff7d3a69dc148ab",
  "jogo/src/render/forja/sculpt.rs": "a270a6717ebe91ef9625f80f72f4a9522146fc4d",
  "jogo/src/render/alazao/skin.wgsl": "9df00480efb8e367855553a4f8a55cade1c943f5",
  "jogo/src/render/alazao/mod.rs": "896715bf8be185f960dc1b768575d6117f60bbff",
  "jogo/src/render/alazao/sculpt.rs": "e18b7e75fb967f293a12d88af98bc5f873353e48"
}
for path,sha in expected.items():
    actual=subprocess.check_output(["git","-C",str(root),"rev-parse","HEAD:"+path],text=True).strip()
    if path.endswith("skin.wgsl"):
        assert "instance_index" not in (root/path).read_text(encoding="utf-8"), "Instance ordinal now affects shader; don't compact"
    if actual!=sha:raise SystemExit(f"Unreviewed shader/geometry/state change {path}: {actual} vs {sha}")
base=subprocess.check_output(["git","-C",str(root),"show","05b72b4ec4f5d018978511b19dd2764f443f4295:jogo/src/render/mod.rs"],text=True,encoding="utf-8")
current=(root/"jogo/src/render/mod.rs").read_text(encoding="utf-8")
def shadow(s):
    start=s.index("        // 0) Shadow map do sol")
    end=s.index("        {\n            let mut pass = encoder.begin_render_pass",start)
    return s[start:end]
assert shadow(base)==shadow(current),"World-only shadow pass drifted; do not assume no dynamic shadows"
assert "self.chunks.iter()" in shadow(base)
assert "pass.draw_indexed" in shadow(base)
assert "self.brasa" not in shadow(base) and "self.trama" not in shadow(base) and "self.forja" not in shadow(base) and "self.alazao" not in shadow(base)
print("G78_PART_CLIP_IMMUTABLE_SHADER_STATE_AND_WORLD_ONLY_SHADOW_OK")
