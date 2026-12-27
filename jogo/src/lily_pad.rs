//! Candidate own implementation. Official Mojang lily pad article confirms
//! water/ice placement and fishing; official snapshot 20w13a confirms
//! lily pads are permissible above open-water fishing volumes.
//! Actual 1.21.1 shape and boat collision still require independent proof.
use crate::{block::{AIR,ICE,WATER,LILY_PAD},math::IVec3,world::World};
pub const MIN:[f32;3]=[1./16.,0.,1./16.];
pub const MAX:[f32;3]=[15./16.,1.5/16.,15./16.];
pub fn supported(world:&World,at:IVec3)->bool{
    let below=at+IVec3::new(0,-1,0);
    world.is_resident(at)&&world.is_resident(below)&&matches!(world.get_block(below),WATER|ICE)
}
pub fn place(world:&mut World,at:IVec3)->bool{
    if !supported(world,at)||world.get_block(at)!=AIR{return false;}
    world.set_block(at,LILY_PAD);world.get_block(at)==LILY_PAD
}
/// Only resident voxels overlapping the actual TechCraft hull. No full
/// world scan, and contacts from different boats are deduped by fleet.
pub(crate) fn contacts(world:&World,hull:crate::math::Aabb,out:&mut Vec<IVec3>){
    use crate::math::Vec3;
    let min=hull.min.block_pos();let max=(hull.max-Vec3::new(1e-5,1e-5,1e-5)).block_pos();
    for x in min.x..=max.x{for z in min.z..=max.z{for y in min.y..=max.y{
        let p=IVec3::new(x,y,z);if world.get_block(p)!=LILY_PAD{continue;}
        let base=Vec3::new(x as f32,y as f32,z as f32);
        let shape=crate::math::Aabb{min:base+Vec3::new(MIN[0],MIN[1],MIN[2]),max:base+Vec3::new(MAX[0],MAX[1],MAX[2])};
        if shape.intersects(hull){out.push(p);}
    }}}
}
#[test]
fn lily_pad_source_ice_shape_and_open_water_contract(){
    use crate::{block::{STONE,WATER_FLOWING,BlockRegistry},fishing,item::{ItemRegistry,ITEM_LILY_PAD}};
    let mut world=World::new(73);let p=IVec3::new(8,150,8);
    world.set_block_quiet(p,STONE);
    assert!(!place(&mut world,p+IVec3::new(0,1,0)));
    world.set_block_quiet(p,WATER_FLOWING);assert!(!place(&mut world,p+IVec3::new(0,1,0)));
    world.set_block_quiet(p,ICE);assert!(place(&mut world,p+IVec3::new(0,1,0)));
    assert!(!place(&mut world,p+IVec3::new(0,1,0)));
    world.set_block_quiet(p+IVec3::new(0,1,0),AIR);world.set_block_quiet(p,WATER);
    assert!(place(&mut world,p+IVec3::new(0,1,0)));
    let reg=BlockRegistry::new();let items=ItemRegistry::new();assert!(reg.get(LILY_PAD).solid&&!reg.get(LILY_PAD).opaque);
    assert_eq!(reg.get(LILY_PAD).drop,Some((ITEM_LILY_PAD,1,1)));assert_eq!(items.item_for_block(LILY_PAD),Some(ITEM_LILY_PAD));
    let target=p+IVec3::new(0,1,0);assert_eq!(world.collision_boxes(target)[0].max.y,target.y as f32+MAX[1]);
    let mut pond=World::new(73);
    for z in -2..=2{for x in -2..=2{for y in -1..=2{
        pond.set_block_quiet(p+IVec3::new(x,y,z),if y<=0{WATER}else{AIR});
    }}}
    assert!(fishing::open_water(p,&|q|fishing::world_cell(&pond,q)));
    assert!(place(&mut pond,p+IVec3::new(2,1,2)));
    assert!(fishing::open_water(p,&|q|fishing::world_cell(&pond,q)));
    pond.set_block_quiet(p+IVec3::new(1,1,0),STONE);assert!(!fishing::open_water(p,&|q|fishing::world_cell(&pond,q)));
    assert!(!place(&mut pond,IVec3::new(128,151,128)));assert!(!pond.is_resident(IVec3::new(128,151,128)));
    println!("LILY_PAD_CORE_OK source=1 ice=1 flowing_refused=1 occupied_refused=1 unloaded_refused=1 shape=1 open_water=1");
}
