"""Synthetic authored fixture for G47 process proof; never packaged.
No Java classes, game art, sound, or original structure template content.
"""
import gzip
import json
import struct
import sys
import zipfile
import zlib
from pathlib import Path

SIZES = {
    "base_floor": (10,4,10), "base_roof": (12,2,12), "bridge_end": (5,6,2),
    "bridge_gentle_stairs": (5,7,8), "bridge_piece": (5,6,4), "bridge_steep_stairs": (5,7,4),
    "fat_tower_base": (13,4,13), "fat_tower_middle": (13,8,13), "fat_tower_top": (17,6,17),
    "second_floor_1": (12,8,12), "second_floor_2": (12,8,12), "second_roof": (14,2,14),
    "ship": (13,24,29), "third_floor_1": (14,8,14), "third_floor_2": (14,8,14),
    "third_roof": (16,2,16), "tower_base": (7,7,7), "tower_floor": (7,4,7),
    "tower_piece": (7,4,7), "tower_top": (9,5,9),
}
def txt(s):
    b=s.encode("utf8")
    return struct.pack(">H",len(b))+b
def field(tag,name,data): return bytes([tag])+txt(name)+data
def string(name,value): return field(8,name,txt(value))
def integer(name,value): return field(3,name,struct.pack(">i",value))
def compound(name,data): return field(10,name,data+b"\0")
def seq(name,kind,values): return field(9,name,bytes([kind])+struct.pack(">i",len(values))+b"".join(values))
def tuple3(name,pos): return seq(name,3,[struct.pack(">i",p) for p in pos])
def palette(name,props=None):
    return string("Name",name)+(compound("Properties",b"".join(string(k,v) for k,v in props.items())) if props else b"")+b"\0"
def cell(pos,index,mark=None):
    return tuple3("pos",pos)+integer("state",index)+(compound("nbt",string("metadata",mark)) if mark else b"")+b"\0"
def template(name,size):
    cells=[cell((0,0,0),0)]
    if name=="base_floor":
        cells=[cell((x,0,z),0) for x in range(size[0]) for z in range(size[2])]
    if name=="third_floor_1":
        cells += [cell((3,5,3),1),cell((3,6,3),2,"Chest")]
    if name=="ship":
        cells += [cell((3,3,2),0),cell((3,3,3),2,"Elytra")]
        for x in (5,7):
            cells += [cell((x,1,5),1),cell((x,2,5),2,"Chest")]
    states=[palette("minecraft:purpur_block"),
            palette("minecraft:chest",{"facing":"north","type":"single","waterlogged":"false"}),
            palette("minecraft:structure_block",{"mode":"data"})]
    body=b"\x0a\0\0"+tuple3("size",size)+seq("palette",10,states)+seq("blocks",10,cells)+seq("entities",10,[])+b"\0"
    return gzip.compress(body,mtime=0)
def png():
    def chunk(kind,data): return struct.pack(">I",len(data))+kind+data+struct.pack(">I",zlib.crc32(kind+data)&0xffffffff)
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",16,16,8,6,0,0,0))+chunk(b"IDAT",zlib.compress((b"\0"+bytes([120,120,120,255])*16)*16))+chunk(b"IEND",b"")
def make(path):
    with zipfile.ZipFile(path,"w",zipfile.ZIP_STORED) as jar:
        for name,size in SIZES.items():
            jar.writestr(f"data/minecraft/structure/end_city/{name}.nbt",template(name,size))
        jar.writestr("data/minecraft/worldgen/structure_set/end_cities.json",json.dumps({
            "placement":{"type":"minecraft:random_spread","spacing":20,"separation":11,"salt":17,"spread_type":"triangular"},
            "structures":[{"structure":"minecraft:end_city","weight":1}]
        },separators=(",",":")))
        for name in ["stone","dirt","grass_block_top","grass_block_side","sand","gravel","oak_log","oak_leaves","water_still"]:
            jar.writestr(f"assets/minecraft/textures/block/{name}.png",png())
    print(f"G47_SYNTHETIC_END_FIXTURE_OK templates={len(SIZES)} authored=1 path={path}")
if __name__=="__main__":
    make(Path(sys.argv[1]).resolve())
