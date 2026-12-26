"""Verify factual Java 1.21.1 tag membership and summarize numeric facts.

The archive and mappings are runner-local inputs only. No class, raw tag,
mapping or disassembly is emitted. The caller deletes the temporary tree.
"""
import hashlib
import io
import json
import re
import subprocess
import sys
import zipfile
from pathlib import Path

server, mapping, inner = map(Path, sys.argv[1:4])
raw = server.read_bytes()
assert hashlib.sha1(raw).hexdigest() == "59353fb40c36d304f2035d51e7d6e6baa98dc05c"
names = mapping.read_bytes()
assert hashlib.sha1(names).hexdigest() == "03f8985492bda0afc0898465341eb0acef35f570"
audio = (".ogg", ".wav", ".mp3", ".flac", ".m4a", ".mid", ".midi", ".opus")
def no_audio(z):
    assert not any(n.lower().endswith(audio) for n in z.namelist())

with zipfile.ZipFile(io.BytesIO(raw)) as outer:
    no_audio(outer)
    nested = [n for n in outer.namelist() if n.startswith("META-INF/versions/") and n.endswith(".jar")]
    assert len(nested) == 1
    data = outer.read(nested[0])
with zipfile.ZipFile(io.BytesIO(data)) as z:
    no_audio(z)
    def resolve(tag, stack=()):
        assert tag not in stack and len(stack) < 16
        result = set()
        for entry in json.loads(z.read("data/minecraft/tags/entity_type/" + tag + ".json"))["values"]:
            if isinstance(entry, dict):
                assert entry.get("required", True)
                entry = entry["id"]
            if entry.startswith("#minecraft:"):
                result |= resolve(entry.removeprefix("#minecraft:"), stack + (tag,))
            else:
                assert entry.startswith("minecraft:")
                result.add(entry.removeprefix("minecraft:"))
        return result
    undead = resolve("undead")
    admitted = {"zombie", "zombified_piglin", "skeleton", "wither_skeleton",
        "husk", "drowned", "zombie_villager", "stray", "bogged", "zoglin", "wither", "phantom"}
    excluded = {"creeper", "spider", "cave_spider", "piglin", "cow"}
    assert admitted <= undead, sorted(admitted - undead)
    assert not (excluded & undead)
    print("ARMADILLO_UNDEAD_SOURCE_OK admitted=" + str(len(admitted))
        + " excluded=" + str(len(excluded)) + " unresolved=" + ",".join(sorted(undead - admitted)) + " audio=0")
inner.write_bytes(data)

# Inspect numeric facts, not implementations: make a bounded summary of
# constants for selected Armadillo methods to guide a separate future patch.
section = None
methods = {}
for line in names.decode().splitlines():
    if line and not line[0].isspace() and not line.startswith("#"):
        m = re.match(r"(.+) -> (.+):$", line)
        section = m.group(2) if m and m.group(1) == "net.minecraft.world.entity.animal.armadillo.Armadillo" else None
        if section:
            cls = section
        continue
    if not section:
        continue
    m = re.search(r"\b([A-Za-z_$][\w$]*)\([^)]*\).* -> (\w+)$", line)
    if m and any(t in m.group(1).lower() for t in ("scute", "roll", "hurt", "threat", "danger", "aiStep".lower())):
        methods.setdefault(m.group(2), set()).add(m.group(1))
assert methods and cls
output = subprocess.run(["javap", "-p", "-c", "-classpath", str(inner), cls],
                        check=True, capture_output=True, text=True).stdout
current = None
values = {}
for line in output.splitlines():
    if line.startswith("  ") and not line.startswith("    ") and "(" in line and line.rstrip().endswith(";"):
        m = re.search(r"\s(\w+)\(", line)
        current = m.group(1) if m else None
    elif current in methods:
        m = re.match(r"\s*\d+:\s+(iconst_[m\d]+|[fd]const_\d+|[bs]ipush\s+-?\d+)", line)
        if m:
            values.setdefault(current, set()).add(m.group(1))
        else:
            m = re.match(r"\s*\d+:\s+ldc(?:_w|2_w)?\s+#\d+\s+//\s+(?:int|float|double|long)\s+([-+0-9.eEfdl]+)", line)
            if m:
                values.setdefault(current, set()).add(m.group(1))
assert values, "no method numeric facts identified"
for key, vals in sorted(values.items()):
    print("ARMADILLO_NUMERIC_REFERENCE methods=" + ",".join(sorted(methods[key])) + " literals=" + ",".join(sorted(vals)))
print("ARMADILLO_NUMERIC_REFERENCE_OK methods=" + str(len(values)))
