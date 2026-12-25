"""Convert a real WGPU surface readback to a lossless PNG; stdlib only."""
import struct
import sys
import zlib
from pathlib import Path

raw = Path(sys.argv[1]).read_bytes()
magic, dims, scale, pixels = raw.split(b"\n", 3)
assert magic == b"P6" and scale == b"255"
w, h = map(int, dims.split())
assert 320 <= w <= 4096 and 240 <= h <= 4096
assert len(pixels) == w * h * 3
# Ignore HUD and require many non-background samples in the actual view.
center = [pixels[(y*w+x)*3:(y*w+x)*3+3]
          for y in range(h//8, h*7//8, 5)
          for x in range(w//8, w*7//8, 5)]
assert len(set(center)) >= 32, "Blank/flat gameplay frame"

def chunk(tag, payload):
    return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload))
scan = b"".join(b"\0" + pixels[y*w*3:(y+1)*w*3] for y in range(h))
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(scan, 9)) + chunk(b"IEND", b"")
Path(sys.argv[2]).write_bytes(png)
print(f"G50_ACTUAL_RENDER_PNG_OK {w}x{h} center_colors={len(set(center))}")
