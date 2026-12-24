"""Creates a QA-only synthetic tabby sheet. No game assets are used."""
import pathlib
import struct
import sys
import zipfile
import zlib


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


path = pathlib.Path(sys.argv[1])
rows = bytearray()
for y in range(32):
    rows.append(0)
    for x in range(64):
        # Two highly distinguishable palettes. Fully opaque fixture keeps
        # the silhouette measurement independent of the test pattern.
        rows.extend((238, 40, 25, 255) if (x // 4 + y // 4) % 2 else (20, 55, 240, 255))

png = b"\x89PNG\r\n\x1a\n"
png += chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 32, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(rows))
png += chunk(b"IEND", b"")
with zipfile.ZipFile(path, "x", compression=zipfile.ZIP_DEFLATED) as archive:
    archive.writestr("assets/minecraft/textures/entity/cat/tabby.png", png)
