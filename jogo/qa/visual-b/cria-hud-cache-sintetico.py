"""Pacote sintético só para a bancada de CPU; não são recursos do Minecraft."""
import struct
import sys
import zlib
import zipfile

def png(w, h, seed):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    pixels = bytearray()
    for y in range(h):
        pixels.append(0)
        for x in range(w):
            a = 0 if (x+y+seed)%17 == 0 else 255
            pixels.extend(((x*19+y*7+seed*3)%256, (x*11+y*23+seed)%256, (x*31+y*5+seed*9)%256, a))
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR", struct.pack(">IIBBBBB", w,h,8,6,0,0,0))+chunk(b"IDAT",zlib.compress(pixels))+chunk(b"IEND",b"")

base="assets/minecraft/textures/"
sprites={
    "gui/sprites/hud/hotbar":(182,22),
    "gui/sprites/hud/hotbar_selection":(24,23),
    "gui/sprites/hud/heart/container":(9,9),
    "gui/sprites/hud/heart/full":(9,9),
    "gui/sprites/hud/heart/half":(9,9),
    "gui/sprites/hud/food_empty":(9,9),
    "gui/sprites/hud/food_full":(9,9),
    "gui/sprites/hud/food_half":(9,9),
    "gui/sprites/hud/food_empty_hunger":(9,9),
    "gui/sprites/hud/food_full_hunger":(9,9),
    "gui/sprites/hud/food_half_hunger":(9,9),
    "gui/sprites/hud/experience_bar_background":(182,5),
    "gui/sprites/hud/experience_bar_progress":(182,5),
}
for name in ["stone","rail","sand"]:
    sprites["block/"+name]=(16,16)
for name in ["iron_sword","carrot","fishing_rod","bread","rotten_flesh","compass_00"]:
    sprites["item/"+name]=(16,16)
with zipfile.ZipFile(sys.argv[1],"x") as z:
    for i,(name,(w,h)) in enumerate(sprites.items()):
        z.writestr(base+name+".png",png(w,h,i))
