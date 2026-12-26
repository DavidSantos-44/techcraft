//! Selected actual resident Jungle placement. Java 1.21.1 facts
//! 52005062435/52008677719: ON_GROUND/MOTION_BLOCKING; random nextInt(3)
//! not zero, feet at or above sea level, grass block or leaves below,
//! unobstructed and no liquid. Only represented block states and Jungle
//! (not an invented BambooJungle) are admitted. The source's MONSTER
//! weighted selection and actual CREATURE entity category stay separate;
//! no ordinary global scheduler here.
use crate::{math::{IVec3,Vec3},block::{self,BlockId},world::World,mobs::Mob,vehicle,biome::{self,Biome},chunk::WORLD_HEIGHT,dimension::Dimension,ocelot_contract::Habitat};
pub(crate) fn support(id:BlockId)->bool{
    use crate::block::*;
    matches!(id,GRASS|LEAVES|SPRUCE_LEAVES|JUNGLE_LEAVES|ACACIA_LEAVES|DARK_OAK_LEAVES)||id==crate::betula::LEAVES
}
pub(crate) fn rule(mut bounded:impl FnMut(u32)->Option<u32>)->bool{matches!(bounded(3),Some(1|2))}
fn motion_top(w:&World,at:IVec3)->Option<i32>{
    if !w.is_resident(at){return None;}
    (0..WORLD_HEIGHT).rev().find(|&y|{
        let b=w.get_block(IVec3::new(at.x,y,at.z));
        w.registry.get(b).solid||block::fluid_info(b).is_some()
    })
}
pub(crate) fn site(w:&World,at:IVec3,require_motion_top:bool,mut active:impl FnMut(IVec3)->bool)->Option<Vec3>{
    if w.dimension!=Dimension::Overworld||at.y<crate::generation::SEA_LEVEL||at.y>=WORLD_HEIGHT-1
        ||biome::biome_at(w.seed,at.x,at.z)!=Biome::Jungle{return None;}
    let below=at+IVec3::new(0,-1,0);
    if ![at,below].into_iter().all(|p|active(p)&&w.is_resident(p)){return None;}
    if !support(w.get_block(below))||!w.is_solid(below)||w.get_block(at)!=block::AIR{return None;}
    if require_motion_top&&motion_top(w,at)?!=at.y-1{return None;}
    let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    let body=vehicle::body(pos,0.30,0.70);
    if vehicle::blocked(w,body,true)||block::fluid_info(w.get_block(at)).is_some(){return None;}Some(pos)
}
pub(crate) fn admit(w:&World,at:IVec3,id:u64,pick:u32,remaining_selected_category:u32,active:impl FnMut(IVec3)->bool,mobs:&mut Vec<Mob>,bounded:impl FnMut(u32)->Option<u32>)->bool{
    let(total,range)=Habitat::Jungle.weight_interval();
    if pick>=total||!range.contains(&pick)||remaining_selected_category==0||mobs.iter().any(|m|m.id==id){return false;}
    let Some(pos)=site(w,at,false,active)else{return false;};
    let body=vehicle::body(pos,0.30,0.70);if mobs.iter().any(|m|m.health>0.&&body.intersects(m.aabb())){return false;}
    if !rule(bounded){return false;}
    let Some(m)=Mob::new_selected_ocelot(pos,id)else{return false;};mobs.push(m);true
}
#[test]
fn ocelot_site_actual_jungle_sea_support_rule_and_native_body(){
    use crate::{chunk::ChunkPos,block::{AIR,GRASS,JUNGLE_LOG,JUNGLE_LEAVES,WATER,STONE},mobs::MobKind};
    let seed=73;
    let(x,z)=(-64..=64).flat_map(|z|(-64..=64).map(move|x|(x*32,z*32))).find(|&(x,z)|biome::biome_at(seed,x,z)==Biome::Jungle).unwrap();
    let mut w=World::new(seed);let cp=ChunkPos::from_world(x,z);w.generate_area(cp,1);
    let at=IVec3::new(x,220,z);let below=at+IVec3::new(0,-1,0);
    for y in at.y..WORLD_HEIGHT{w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    for b in [GRASS,JUNGLE_LEAVES]{w.set_block_quiet(below,b);assert!(site(&w,at,true,|_|true).is_some());}
    for b in [JUNGLE_LOG,STONE,AIR]{w.set_block_quiet(below,b);assert!(site(&w,at,false,|_|true).is_none());}
    w.set_block_quiet(below,GRASS);w.set_block_quiet(at,WATER);assert!(site(&w,at,false,|_|true).is_none());w.set_block_quiet(at,AIR);
    w.set_block_quiet(at+IVec3::new(0,3,0),STONE);assert!(site(&w,at,true,|_|true).is_none());assert!(site(&w,at,false,|_|true).is_some());
    let sea=crate::generation::SEA_LEVEL;let low=IVec3::new(x,sea-1,z);
    w.set_block_quiet(low+IVec3::new(0,-1,0),GRASS);w.set_block_quiet(low,AIR);assert!(site(&w,low,false,|_|true).is_none());
    let at_sea=IVec3::new(x,sea,z);w.set_block_quiet(low,GRASS);w.set_block_quiet(at_sea,AIR);assert!(site(&w,at_sea,false,|_|true).is_some());
    let mut mobs=Vec::new();let chunks=w.chunk_count();
    assert!(!admit(&w,at,931001,514,1,|_|true,&mut mobs,|_|panic!("another weighted entry")));
    assert!(!admit(&w,at,931001,515,0,|_|true,&mut mobs,|_|panic!("selected category cap exhausted")));
    assert!(!admit(&w,at,931001,515,1,|_|false,&mut mobs,|_|panic!("inactive")));
    assert!(!admit(&w,at,931001,515,1,|_|true,&mut mobs,|n|{assert_eq!(n,3);Some(0)}));assert!(mobs.is_empty());
    assert!(admit(&w,at,931001,515,1,|_|true,&mut mobs,|n|{assert_eq!(n,3);Some(2)}));
    assert_eq!(mobs[0].kind,MobKind::Ocelot);assert_eq!(mobs[0].health,10.);assert!(!mobs[0].ocelot_trusting);
    assert!(!admit(&w,at,931003,516,1,|_|true,&mut mobs,|_|panic!("native body obstruction")));
    assert_eq!(w.chunk_count(),chunks);assert_eq!(mobs.len(),1);
    println!("OCELOT_SITE_OK actual_jungle=1 sea_boundary=1 grass_leaves=1 water_refused=1 motion_top_distinct=1 source_rule_bound3=1 monster_weight=1 native_creature_body=1 no_load=1");
}
