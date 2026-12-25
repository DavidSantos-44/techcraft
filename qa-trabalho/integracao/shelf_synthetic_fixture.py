#!/usr/bin/env python3
# Test-only synthetic model and solid-color PNGs; no Minecraft assets.
import json, struct, sys, zlib, zipfile
from pathlib import Path
version = sys.argv[2] if len(sys.argv)>2 else '1.21.8'
assert version in ('1.21.1','1.21.8')
def png(r):
    def chunk(tag, data):
        return struct.pack('>I',len(data))+tag+data+struct.pack('>I',zlib.crc32(tag+data))
    raw=(bytes([0])+bytes([r,19,53,255])*16)*16
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',16,16,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw,0))+chunk(b'IEND',b'')
p=Path(sys.argv[1]).resolve()
with zipfile.ZipFile(p,'x',compression=zipfile.ZIP_STORED) as jar:
    def put(path,obj):jar.writestr(path,json.dumps(obj,separators=(',',':')))
    put('version.json',{'id':version})
    put('assets/minecraft/lang/pt_br.json',{'block.minecraft.stone':'Pedra'})
    put('data/minecraft/tags/item/planks.json',{'values':['minecraft:oak_planks','minecraft:spruce_planks']})
    put('data/minecraft/tags/item/wooden_slabs.json',{'values':['minecraft:oak_slab']})
    put('data/minecraft/advancement/recipes/redstone/chiseled_bookshelf.json',{'criteria':{'has_planks':{'trigger':'minecraft:inventory_changed','conditions':{'items':[{'items':'#minecraft:planks'}]}},'has_the_recipe':{'trigger':'minecraft:recipe_unlocked','conditions':{'recipe':'minecraft:chiseled_bookshelf'}}},'requirements':[['has_planks','has_the_recipe']],'rewards':{'recipes':['minecraft:chiseled_bookshelf']}})
    key={k:('#minecraft:'+tag if version=='1.21.8' else {'tag':'minecraft:'+tag}) for k,tag in [('P','planks'),('S','wooden_slabs')]}
    put('data/minecraft/recipe/chiseled_bookshelf.json',{'type':'minecraft:crafting_shaped','category':'redstone','pattern':['PPP','SSS','PPP'],'key':key,'result':{'id':'minecraft:chiseled_bookshelf','count':1}})
    parts=[]
    for facing,angle in [('north',0),('east',90),('south',180),('west',270)]:
        for slot in range(6):
            for occupied in (False,True):
                name=f'qa_{slot}_{int(occupied)}'; x,y=slot%3*5,slot//3*8
                parts.append({'when':{'facing':facing,f'slot_{slot}_occupied':str(occupied).lower()},'apply':{'model':'minecraft:block/'+name,'y':angle}})
                if facing=='north':
                    put('assets/minecraft/models/block/'+name+'.json',{'textures':{'face':'minecraft:block/qa_'+('full' if occupied else 'empty')},'elements':[{'from':[x,y,0],'to':[x+5,y+8,1],'faces':{'north':{'texture':'#face'}}}]})
    put('assets/minecraft/blockstates/chiseled_bookshelf.json',{'multipart':parts})
    if version=='1.21.8':put('assets/minecraft/items/chiseled_bookshelf.json',{'model':{'type':'minecraft:model','model':'minecraft:item/chiseled_bookshelf'}})
    elements=[{'from':[0,0,0],'to':[16,16,16],'faces':{face:{'texture':'#face'} for face in ('up','down','west','east','south')}}]
    for slot in range(6):
        x,y=slot%3*5,slot//3*8;elements.append({'from':[x,y,0],'to':[x+5,y+8,1],'faces':{'north':{'texture':'#face'}}})
    put('assets/minecraft/models/item/chiseled_bookshelf.json',{'textures':{'face':'minecraft:block/qa_empty'},'display':{'gui':{'rotation':[30,225,0],'scale':[0.625,0.625,0.625]}},'elements':elements})
    for i,name in enumerate('qa_full qa_empty stone dirt grass_block_top grass_block_side grass_block_side_overlay sand gravel oak_log oak_leaves water_still'.split()):
        jar.writestr('assets/minecraft/textures/block/'+name+'.png',png(11+i))
print(f'SYNTHETIC FIXTURE ONLY: {p}')
