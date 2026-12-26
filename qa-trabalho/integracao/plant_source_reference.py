"""Isolated official server data reference (no client/audio contents).

The caller supplies the already SHA-verified server archive. Only the
runner-local nested server jar is materialized for the actual parser;
nothing is included in any preview. The surrounding workflow removes it.
"""
import hashlib, io, sys, zipfile
from pathlib import Path
source=Path(sys.argv[1]);target=Path(sys.argv[2])
raw=source.read_bytes()
assert hashlib.sha1(raw).hexdigest()=="59353fb40c36d304f2035d51e7d6e6baa98dc05c"
audio=(".ogg",".mp3",".wav",".flac",".m4a",".mid",".midi",".opus")
def no_audio(z):
    assert not any(n.lower().endswith(audio) for n in z.namelist())
with zipfile.ZipFile(io.BytesIO(raw)) as outer:
    no_audio(outer)
    nested=[n for n in outer.namelist() if n.startswith("META-INF/versions/") and n.endswith(".jar")]
    assert len(nested)==1
    inner=outer.read(nested[0])
expected={
    "dirt":"9222e5df0ffbb258af7ad3c42a563b432d46bdaf398bf505eccd1df89db24d25",
    "poppy":"e761f16795a5de8d57bf14714ee46cfbb27034479a9756ac24d9b04ee2781607",
    "dandelion":"a931c6ea6f41eb37d705672d4f5f9411df42095513c85440b7ced3d2f178817b",
    "oak_sapling":"7330c98ab549e9f9734456d51ed3a46a3b7b8d521bd2e9d00ae5e99d4033cc4a",
    "birch_sapling":"5b869a98f6c197f14732f7efaa2b4bc9a64cfabbcb4c8eed4c5cb64c556f17ba",
    "short_grass":"42fb3dc22af8f27da0465428ea966a2b2a385e98247b08e955ad0f56f2cb3ec4",
}
with zipfile.ZipFile(io.BytesIO(inner)) as z:
    no_audio(z)
    for name,digest in expected.items():
        path=f"data/minecraft/loot_table/blocks/{name}.json"
        assert hashlib.sha256(z.read(path)).hexdigest()==digest
target.write_bytes(inner)
print("PLANT_SOURCE_REFERENCE_OK exact_tables=6 audio=0")
