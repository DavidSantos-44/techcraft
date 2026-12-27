//! Selected original mycelium block and source per-voxel growth rules.
//! Source factual audit 52047948081. No source client assets included.
//! Runtime local texture lookup uses the same explicit asset mapping as
//! the user's existing resource pack. Unknown light shapes defer.
use crate::{block::{self,BlockDef,BlockId,ToolKind,AIR,DIRT,GRASS,SNOW_LAYER,SNOW_BLOCK},
    item::{ItemDef,ItemId,ITEM_DIRT},math::IVec3,texture,world::World};
pub const ITEM:ItemId=ItemId(4201);
pub const NAME:&str="micélio";
pub const DRY:BlockId=BlockId(4204);
pub const SNOWY:BlockId=BlockId(4205);
pub const TOP:u16=texture::ATLAS_LAYERS as u16+19;
pub const SIDE:u16=TOP+1;
pub const SNOW_SIDE:u16=TOP+2;
pub const STATES:[(BlockId,&str);2]=[(DRY,"false"),(SNOWY,"true")];
pub const TILES:[(u16,&str);3]=[(TOP,"block/mycelium_top"),(SIDE,"block/mycelium_side"),(SNOW_SIDE,"block/grass_block_snow")];
pub const fn snowy(id:BlockId)->Option<bool>{match id.0{4204=>Some(false),4205=>Some(true),_=>None}}
pub const fn state(snow:bool)->BlockId{if snow{SNOWY}else{DRY}}
fn snow_above(id:BlockId)->bool{matches!(id,SNOW_LAYER|SNOW_BLOCK)}
pub fn block_def(snow:bool)->BlockDef{
    BlockDef{name:NAME,solid:true,opaque:true,breakable:true,colors:[[1.;3];3],alpha:1.,emission:0,light_attenuation:15,
        tiles:[TOP,if snow{SNOW_SIDE}else{SIDE},texture::TILE_DIRT],hardness:0.6,preferred_tool:Some(ToolKind::Shovel),min_tool_tier:0,drop:Some((ITEM_DIRT,1,1)),xp_drop:(0,0)}
}
pub fn item_def()->ItemDef{
    ItemDef{id:ITEM,name:NAME,max_stack:64,places:Some(DRY),tool:None,armor:None,food:None,color:[1.;3],tile:TOP}
}
pub fn normalize_at(w:&World,p:IVec3,id:BlockId)->BlockId{
    if snowy(id).is_some(){state(snow_above(w.get_block(p+IVec3::new(0,1,0))))}else{id}
}
pub fn below_update(w:&World,changed:IVec3)->Option<(IVec3,BlockId)>{
    let below=changed+IVec3::new(0,-1,0);
    if !w.is_resident(below){return None}
    let old=w.get_block(below);let _=snowy(old)?;
    let next=normalize_at(w,below,old);(next!=old).then_some((below,next))
}
pub fn append_atlas(out:&mut Vec<u8>){
    let size=texture::TILE_SIZE;assert_eq!(out.len(),usize::from(TOP)*(size*size*4)as usize);
    for k in 0..3u32{for y in 0..size{for x in 0..size{
        // Authored local fallback. Gray-purple mat over separate dirt;
        // actual user pack replaces all three pages without tint.
        let h=(x/4).wrapping_mul(73)^(y/4).wrapping_mul(131)^((x+y)/8).wrapping_mul(41);
        let q=(h%29)as u8;
        let edge=(y<12+((x/4*7)%8));
        let color=if k==0{[98+q,89+q,107+q,255]}else if edge&&k==2{[211+q,214+q,220+q,255]}else if edge{[98+q,89+q,107+q,255]}else{[102+q,69+q,43+q/2,255]};
        out.extend_from_slice(&color);
    }}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Cover{Keep,Decay,Unknown}
fn cover(w:&World,p:IVec3)->Cover{
    let a=p+IVec3::new(0,1,0);
    if !w.is_resident(a){return Cover::Unknown}
    let id=w.get_block(a);
    // Audited full-fluid=8, one-layer snow special, known simple opaque
    // cubes and known transparent full glass/air. Unknown partial shapes
    // and waterlogged not represented here: defer rather than destroy.
    match id{
        AIR|SNOW_LAYER|block::GLASS|block::ICE=>Cover::Keep,
        block::WATER|block::WATER_FALLING|block::STONE|DIRT|GRASS|block::SAND|block::COBBLESTONE|block::DEEPSLATE|block::GRAVEL|SNOW_BLOCK=>Cover::Decay,
        _ if snowy(id).is_some()=>Cover::Decay,
        _=>Cover::Unknown
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Tick{NotMycelium,Deferred,Decay,Stable,Spread(u8)}
/// Actual native transaction at one completed block random tick. Source
/// uses four candidate offsets of 3/5/3, exact plain dirt and raw light
/// above source >=9; no fallback roll or chunk generation.
pub fn random_tick(w:&mut World,p:IVec3,sky_darken:u8,mut bounded:impl FnMut(u32)->Option<u32>,mut changed:impl FnMut(IVec3))->Tick{
    if !w.is_resident(p)||snowy(w.get_block(p)).is_none(){return Tick::NotMycelium}
    if sky_darken>15{return Tick::Deferred}
    match cover(w,p){
        Cover::Unknown=>return Tick::Deferred,
        Cover::Decay=>{w.set_block(p,DIRT);changed(p);return Tick::Decay},
        Cover::Keep=>{}
    }
    let(sky,block)=w.get_light(p+IVec3::new(0,1,0));
    if sky.saturating_sub(sky_darken).max(block)<9{return Tick::Stable}
    // Validate all draws before committing any spread.
    let mut candidates=[p;4];
    for c in &mut candidates{
        let Some(x)=bounded(3).filter(|v|*v<3)else{return Tick::Deferred};
        let Some(y)=bounded(5).filter(|v|*v<5)else{return Tick::Deferred};
        let Some(z)=bounded(3).filter(|v|*v<3)else{return Tick::Deferred};
        *c=p+IVec3::new(x as i32-1,y as i32-3,z as i32-1);
    }
    let mut count=0;
    for at in candidates{
        if !w.is_resident(at)||w.get_block(at)!=DIRT||cover(w,at)!=Cover::Keep{continue}
        if block::is_water(w.get_block(at+IVec3::new(0,1,0))){continue}
        w.set_block(at,DRY);changed(at);count+=1;
    }
    if count==0{Tick::Stable}else{Tick::Spread(count)}
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{block::BlockRegistry,item::{ItemRegistry,ItemStack,ITEM_IRON_SHOVEL},chunk::{Chunk,ChunkPos},enchant::Enchantment};
    #[test]fn mycelium_native_registry_source_loot_and_original_atlas(){
        let blocks=BlockRegistry::new();let items=ItemRegistry::new();assert_eq!(blocks.len(),4206);
        assert_eq!(items.ids().filter(|id|*id==ITEM).count(),1);assert_eq!(items.get(ITEM).unwrap().places,Some(DRY));
        for (id,name) in STATES{
            let d=blocks.get(id);assert!(block::is_full_cube(id)&&d.solid&&d.opaque);assert_eq!(d.hardness,0.6);assert_eq!(d.preferred_tool,Some(ToolKind::Shovel));assert_eq!(d.drop,Some((ITEM_DIRT,1,1)));assert_eq!(items.item_for_block(id),Some(ITEM));
            assert_eq!(crate::vanilla_loot::block_state_props(id),vec![("snowy",name)]);
            let at=IVec3::new(0,220,0);
            assert_eq!(crate::survival::block_drops_with(None,id,d,at,None,&items,None,true),vec![ItemStack::new(&items,ITEM_DIRT,1)]);
            let mut tool=ItemStack::new(&items,ITEM_IRON_SHOVEL,1);tool.enchants.set(Enchantment::SilkTouch,1);
            assert_eq!(crate::survival::block_drops_with(None,id,d,at,Some(tool),&items,None,true),vec![ItemStack::new(&items,ITEM,1)]);
        }
        assert_eq!(crate::vanilla_data::IdResolver::new().item("minecraft:mycelium"),Some(ITEM));
        for(tile,key) in TILES{assert_eq!(crate::texpack::tile_for_texture_path(key),Some(tile));}
        let bytes=crate::texture::generate_atlas();assert_eq!(bytes.len(),(texture::atlas_layers()*texture::TILE_SIZE*texture::TILE_SIZE*4)as usize);
        println!("MYCELIUM_NATIVE_REGISTRY_OK block_states=2 one_item=1 source_silk_dirt=2 real_model_keys=2 local_tiles=3 old_atlas_prefix=1");
    }
    #[test]fn mycelium_native_actual_snow_and_four_source_spread(){
        let mut w=World::new(73);let cp=ChunkPos::new(0,0);w.insert_chunk(Chunk::new(cp));
        let p=IVec3::new(8,220,8);let a=p+IVec3::new(1,0,0);let b=p+IVec3::new(-1,0,0);let c=p+IVec3::new(0,0,1);
        w.set_block_quiet(p,DRY);assert_eq!(w.get_block(p),DRY);
        w.set_block(p+IVec3::new(0,1,0),SNOW_LAYER);assert_eq!(w.get_block(p),SNOWY);
        w.set_block_quiet(p+IVec3::new(0,1,0),AIR);assert_eq!(w.get_block(p),DRY);
        for at in [a,b,c]{w.set_block_quiet(at,DIRT);}
        w.set_block_quiet(a+IVec3::new(0,1,0),SNOW_LAYER);
        w.set_block_quiet(b+IVec3::new(0,1,0),block::WATER);
        w.set_block_quiet(c+IVec3::new(0,1,0),block::STONE);w.relight_area(cp);
        assert_eq!(random_tick(&mut w,p,15,|_|panic!("dark no draws"),|_|panic!("dark no edits")),Tick::Stable);
        let mut q:std::collections::VecDeque<_>=[(3,2),(5,3),(3,1),(3,0),(5,3),(3,1),(3,1),(5,3),(3,2),(3,2),(5,3),(3,1)].into();
        let mut changed=Vec::new();
        assert_eq!(random_tick(&mut w,p,0,|n|{let(k,v)=q.pop_front()?;assert_eq!(k,n);Some(v)},|x|changed.push(x)),Tick::Spread(1));
        assert!(q.is_empty());assert_eq!(changed,[a]);assert_eq!(w.get_block(a),SNOWY);assert_eq!(w.get_block(b),DIRT);assert_eq!(w.get_block(c),DIRT);
        w.set_block_quiet(p+IVec3::new(0,1,0),block::STONE);
        assert_eq!(random_tick(&mut w,p,0,|_|panic!("decay no draws"),|_|{}),Tick::Decay);assert_eq!(w.get_block(p),DIRT);
        assert_eq!(w.chunk_count(),1);
        println!("MYCELIUM_NATIVE_SPREAD_OK actual_snow_neighbor=1 draw_bounds_3_5_3=12 exact_dirt=1 water_opaque_refused=2 duplicate_once=1 dark_no_rng=1 decay=1 no_chunk_load=1");
    }
}
