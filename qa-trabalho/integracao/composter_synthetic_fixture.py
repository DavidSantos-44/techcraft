#!/usr/bin/env python3
"""Original synthetic face shapes and solid-color PNGs. No Minecraft assets."""
import json, struct, sys, zlib, zipfile
from pathlib import Path
def png(r):
    def chunk(tag, data):
        return struct.pack('>I',len(data))+tag+data+struct.pack('>I',zlib.crc32(tag+data))
    raw=(bytes([0])+bytes([r,19,53,255])*16)*16
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',16,16,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw,0))+chunk(b'IEND',b'')
p=Path(sys.argv[1]).resolve()
version=sys.argv[2] if len(sys.argv)>2 else '1.21.1'
assert version in ('1.21.1','1.21.8')
with zipfile.ZipFile(p,'x',compression=zipfile.ZIP_STORED) as jar:
    def put(path,obj):jar.writestr(path,json.dumps(obj,separators=(',',':')))
    put('version.json',{'id':version})
    put('assets/minecraft/lang/pt_br.json',{'block.minecraft.stone':'Pedra QA'})
    parts=[{'apply':{'model':'minecraft:block/qa_base'}}]
    put('assets/minecraft/models/block/qa_base.json',{'textures':{'side':'minecraft:block/qa_side'},'elements':[{'from':[0,0,0],'to':[16,16,16],'faces':{face:{'texture':'#side'} for face in ('north','south','west','east','down')}}]})
    for level in range(1,9):
        h=min(level,7)*2;name=f'qa_level_{level}';tex='qa_ready' if level==8 else 'qa_fill'
        parts.append({'when':{'level':str(level)},'apply':{'model':'minecraft:block/'+name}})
        put('assets/minecraft/models/block/'+name+'.json',{'textures':{'fill':'minecraft:block/'+tex},'elements':[{'from':[2,h,2],'to':[14,h+1,14],'faces':{'up':{'texture':'#fill'}}}]})
    put('assets/minecraft/blockstates/composter.json',{'multipart':parts})
    for i,name in enumerate('qa_side qa_fill qa_ready stone dirt grass_block_top grass_block_side grass_block_side_overlay sand gravel oak_log oak_leaves water_still'.split()):
        jar.writestr('assets/minecraft/textures/block/'+name+'.png',png(11+i))
print(f'COMPOSTER_SYNTHETIC_ONLY {p}')
