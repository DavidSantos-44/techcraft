//! Audited subset of ordinary Java 1.21.1 Creeper ON_GROUND admission.
//! Actual resident bodies and collision geometry; unknown block properties
//! are deferred. No scheduler, insertion, or finalization/trait claim.
use crate::{block::{self,BlockId,AIR,STONE,DIRT,GRASS,SAND,COBBLESTONE,DEEPSLATE,GRAVEL,GLASS,BEDROCK,TALL_GRASS,FLOWER,DANDELION},chunk::WORLD_HEIGHT,dimension::Dimension,math::{Aabb,IVec3,Vec3},mobs::{Mob,MobKind},monster_spawn_light::Light,slime_spawn::{self,NaturalDraws},world::World};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Rejection{World,Distance,Unloaded,Support,UnmappedSupport,Empty,UnmappedEmpty,Darkness,InvalidDraw,WalkLight,Collision,Identity}
#[derive(Clone,Copy,Debug)]
pub(crate) struct Context{pub at:IVec3,pub player:Vec3,pub spawn:Vec3,pub sky_darken:u8,pub thunder:bool,pub peaceful:bool,pub seed:u64}
fn ground(world:&World,p:IVec3)->Result<(),Rejection>{
    let id=world.get_block(p);
    match id{
        // These blocks use the reference's ordinary upward sturdy face
        // and emission<14 predicate; preserve the engine's real shapes.
        STONE|DIRT|GRASS|SAND|COBBLESTONE|DEEPSLATE|GRAVEL=>{
            if world.registry.get(id).solid&&block::is_full_cube(id)&&world.registry.get(id).emission<14{Ok(())}else{Err(Rejection::Support)}
        }
        // Glass and bedrock explicitly override isValidSpawn to false.
        AIR|GLASS|BEDROCK=>Err(Rejection::Support),
        _=>Err(Rejection::UnmappedSupport),
    }
}
fn empty_id(id:BlockId)->Result<(),Rejection>{
    match id{
        // Authored engine mappings for audited no-collision flowers/grass.
        AIR|TALL_GRASS|FLOWER|DANDELION=>Ok(()),
        // Full cubes, fluids and the reference prevent-spawning-inside
        // rails tag are known refusals. Unknown blocks aren't guessed.
        STONE|DIRT|GRASS|SAND|COBBLESTONE|DEEPSLATE|GRAVEL|GLASS|BEDROCK|
        block::WATER|block::WATER_FLOWING|block::WATER_FALLING|block::LAVA|block::LAVA_FLOWING|block::LAVA_FALLING|
        block::RAIL|block::POWERED_RAIL_OFF|block::POWERED_RAIL_ON|block::DETECTOR_RAIL_OFF|block::DETECTOR_RAIL_ON|block::ACTIVATOR_RAIL_OFF|block::ACTIVATOR_RAIL_ON=>Err(Rejection::Empty),
        _=>Err(Rejection::UnmappedEmpty),
    }
}
/// Instance Monster pathfinding value is -(light-dependent magic value
/// -0.5). Overworld ambient light is zero; use ordinary sky darkening
/// here, independently of the thunder-specific static darkness check.
fn walk_light(light:Light)->bool{
    #[cfg(feature="qa-monster-mix-body-clearance")]
    {return light.walk_target_allowed().unwrap_or(false);}
    #[cfg(not(feature="qa-monster-mix-body-clearance"))]
    {
        let raw=light.block.max(light.sky.saturating_sub(light.sky_darken));
        let f=f32::from(raw)/15.;
        (0.5-f/(4.-3.*f))>=0.
    }
}
/// Diagnostic shared resident shape preflight only. Uses this engine's
/// actual Mob AABB, not claimed reference dimensions/registration. In
/// particular a spider covers neighbour columns and an enderman can
/// reach a third vertical cell. World occupancy is not spawn permission.
#[cfg(feature="qa-monster-mix-body-clearance")]
fn resident_shape_fit(world:&World,body:&Mob)->Result<(),Rejection>{
    let bb=body.aabb();
    if !crate::vehicle::finite(bb.min)||!crate::vehicle::finite(bb.max){return Err(Rejection::World);}
    let limit=world.dimension.coord_limit()as f32;
    if bb.min.x< -limit||bb.max.x>limit||bb.min.z< -limit||bb.max.z>limit||bb.min.y<0.||bb.max.y>WORLD_HEIGHT as f32{return Err(Rejection::World);}
    let x0=bb.min.x.floor()as i32;let x1=bb.max.x.ceil()as i32-1;
    let y0=bb.min.y.floor()as i32;let y1=bb.max.y.ceil()as i32-1;
    let z0=bb.min.z.floor()as i32;let z1=bb.max.z.ceil()as i32-1;
    if x0>x1||y0>y1||z0>z1||y0<0||y1>=WORLD_HEIGHT
        ||i64::from(x1)-i64::from(x0)>4||i64::from(y1)-i64::from(y0)>4||i64::from(z1)-i64::from(z0)>4{
        return Err(Rejection::World);
    }
    // Check the entire actual footprint before inspecting collision. A
    // missing neighbour is unknown, not empty. No chunk creation/streaming.
    for y in y0..=y1{for z in z0..=z1{for x in x0..=x1{
        if !world.is_resident(IVec3::new(x,y,z)){return Err(Rejection::Unloaded);}
    }}}
    for y in y0..=y1{for z in z0..=z1{for x in x0..=x1{
        if world.collision_boxes(IVec3::new(x,y,z)).iter().any(|&shape|shape.intersects(bb)){
            return Err(Rejection::Collision);
        }
    }}}
    Ok(())
}
/// Returns a genuine candidate body only; caller MUST NOT insert it as a
/// complete natural Creeper until finalization/other carriers are audited.
pub(crate) fn candidate(world:&World,mobs:&[Mob],extra:&[Aabb],c:Context,rng:&mut impl NaturalDraws)->Result<Mob,Rejection>{
    if world.dimension!=Dimension::Overworld||c.at.y<=0||c.at.y>=WORLD_HEIGHT-1{return Err(Rejection::World);}
    let limit=i64::from(world.dimension.coord_limit());
    if i64::from(c.at.x).abs()>=limit||i64::from(c.at.z).abs()>=limit{return Err(Rejection::World);}
    if !slime_spawn::scheduled_distance(c.at,c.player,c.spawn){return Err(Rejection::Distance);}
    let below=c.at+IVec3::new(0,-1,0);let head=c.at+IVec3::new(0,1,0);
    for p in [below,c.at,head]{if !world.is_resident(p){return Err(Rejection::Unloaded);}}
    ground(world,below)?;empty_id(world.get_block(c.at))?;empty_id(world.get_block(head))?;
    let(sky,block)=world.get_light(c.at);let light=Light{sky,block,sky_darken:c.sky_darken,thunder:c.thunder,peaceful:c.peaceful};
    if !light.natural(rng).ok_or(Rejection::InvalidDraw)?{return Err(Rejection::Darkness);}
    let pos=Vec3::new(c.at.x as f32+0.5,c.at.y as f32,c.at.z as f32+0.5);
    let body=Mob::new(MobKind::Creeper,pos,c.seed);let bb=body.aabb();
    #[cfg(feature="qa-monster-mix-body-clearance")]
    resident_shape_fit(world,&body)?;
    #[cfg(not(feature="qa-monster-mix-body-clearance"))]
    if [c.at,head].iter().any(|&p|world.collision_boxes(p).iter().any(|&shape|shape.intersects(bb))){return Err(Rejection::Collision);}
    if !walk_light(light){return Err(Rejection::WalkLight);}
    if mobs.iter().any(|m|m.id==body.id){return Err(Rejection::Identity);}
    if mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(bb))||extra.iter().any(|&obstacle|obstacle.intersects(bb)){return Err(Rejection::Collision);}
    Ok(body)
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{chunk::{Chunk,ChunkPos},block::{GLOWSTONE,RAIL,WATER,COBBLESTONE_WALL}};
    struct Script{draws:std::collections::VecDeque<u32>,bounds:Vec<u32>}
    impl Script{fn new(v:impl IntoIterator<Item=u32>)->Self{Self{draws:v.into_iter().collect(),bounds:vec![]}}}
    impl NaturalDraws for Script{fn unit(&mut self)->Option<f32>{panic!("unexpected draw")}
      fn bounded(&mut self,bound:u32)->Option<u32>{self.bounds.push(bound);self.draws.pop_front()}}
    #[test]
    fn creeper_ground_native_actual_resident_and_ordered_refusal(){
        let cp=ChunkPos::new(-2,1);let mut world=World::new(81);world.insert_chunk(Chunk::new(cp));
        let at=IVec3::new(-24,150,24);let p=Vec3::new(-23.5,150.,24.5);
        let below=at+IVec3::new(0,-1,0);let above=at+IVec3::new(0,1,0);
        let c=Context{at,player:p+Vec3::new(35.,0.,0.),spawn:p+Vec3::new(0.,0.,35.),sky_darken:11,thunder:false,peaceful:false,seed:87};
        let no_draw=|w:&World,c:Context,reason:Rejection|{let mut r=Script::new([]);assert_eq!(candidate(w,&[],&[],c,&mut r).err(),Some(reason));assert!(r.bounds.is_empty());};
        no_draw(&world,c,Rejection::Support);
        for invalid in [GLASS,BEDROCK]{world.set_block_quiet(below,invalid);no_draw(&world,c,Rejection::Support);}
        world.set_block_quiet(below,COBBLESTONE_WALL);no_draw(&world,c,Rejection::UnmappedSupport);
        world.set_block_quiet(below,STONE);
        for block_id in [WATER,RAIL,STONE]{world.set_block_quiet(at,block_id);no_draw(&world,c,Rejection::Empty);}
        world.set_block_quiet(at,AIR);world.set_block_quiet(above,STONE);no_draw(&world,c,Rejection::Empty);
        world.set_block_quiet(above,AIR);world.set_block_quiet(at,TALL_GRASS);world.relight_area(cp);
        let (sky,block)=world.get_light(at);assert_eq!(block,0);assert!(sky<=15);
        let mut r=Script::new([31,7]);let body=candidate(&world,&[],&[],c,&mut r).unwrap();assert_eq!(r.bounds,[32,8]);
        assert_eq!(body.kind,MobKind::Creeper);assert_eq!(body.pos,p);let bb=body.aabb();assert!((bb.max.x-bb.min.x-0.6).abs()<0.00001);assert!((bb.max.y-bb.min.y-1.7).abs()<0.00002);
        assert_eq!(body.health,20.);
        let occupant=Mob::new(MobKind::Cow,p,91);
        assert_eq!(candidate(&world,&[occupant],&[],c,&mut Script::new([31,7])).err(),Some(Rejection::Collision));
        assert_eq!(candidate(&world,&[],&[bb],c,&mut Script::new([31,7])).err(),Some(Rejection::Collision));
        let lamp=at+IVec3::new(1,0,0);world.set_block(lamp,GLOWSTONE);world.relight_area(cp);let mut r=Script::new([31]);
        assert_eq!(candidate(&world,&[],&[],c,&mut r).err(),Some(Rejection::Darkness));assert_eq!(r.bounds,[32]);
        world.set_block(lamp,AIR);world.set_block_quiet(at,AIR);world.relight_area(cp);
        // Static thunder permits sky 15 with its fixed subtraction 10,
        // but the later instance check rejects an ordinary raw light 15.
        assert_eq!(candidate(&world,&[],&[],Context{sky_darken:0,thunder:true,..c},&mut Script::new([31,7])).err(),Some(Rejection::WalkLight));
        no_draw(&world,Context{player:p,..c},Rejection::Distance);no_draw(&world,Context{peaceful:true,..c},Rejection::Darkness);
        let missing=Context{at:at+IVec3::new(-16,0,0),..c};no_draw(&world,missing,Rejection::Unloaded);
        let count=world.chunk_count();assert!(candidate(&world,&[],&[],c,&mut Script::new([31,7])).is_ok());assert_eq!(world.chunk_count(),count);
        println!("CREEPER_GROUND_NATIVE_OK actual_body=1 glass_bedrock_refused=1 rail_fluid_refused=1 plant_valid=1 lamp_rng_order=1 thunder_walk=1 real_collision=1 no_load=1 no_insertion=1");
    }
}

#[cfg(all(test,feature="qa-monster-mix-body-clearance"))]
#[test]
fn monster_mix_shared_resident_shape_footprint(){
    use crate::chunk::{Chunk,ChunkPos};
    let cp=ChunkPos::new(0,0);let mut w=World::new(73);w.insert_chunk(Chunk::new(cp));
    let kinds=[MobKind::Creeper,MobKind::Spider,MobKind::Zombie,MobKind::Skeleton,MobKind::Enderman];
    let pos=Vec3::new(8.5,150.,8.5);
    for kind in kinds{let m=Mob::new(kind,pos,71);assert_eq!(resident_shape_fit(&w,&m),Ok(()));}
    // The spider's actual width occupies the adjacent column. The other
    // narrow bodies do not touch that block.
    let side=IVec3::new(9,150,8);w.set_block_quiet(side,STONE);
    for kind in kinds{let m=Mob::new(kind,pos,73);
        assert_eq!(resident_shape_fit(&w,&m),if kind==MobKind::Spider{Err(Rejection::Collision)}else{Ok(())});
    }
    w.set_block_quiet(side,AIR);
    // Tall Enderman intersects a third voxel; Skeleton's exact upper
    // boundary at y=152 is not penetration into the next cell.
    let top=IVec3::new(8,152,8);w.set_block_quiet(top,STONE);
    for kind in kinds{let m=Mob::new(kind,pos,75);
        assert_eq!(resident_shape_fit(&w,&m),if kind==MobKind::Enderman{Err(Rejection::Collision)}else{Ok(())});
    }
    w.set_block_quiet(top,AIR);
    let edge=Vec3::new(15.5,150.,8.5);
    let spider=Mob::new(MobKind::Spider,edge,77);let creeper=Mob::new(MobKind::Creeper,edge,79);
    assert_eq!(resident_shape_fit(&w,&spider),Err(Rejection::Unloaded));assert_eq!(resident_shape_fit(&w,&creeper),Ok(()));
    assert_eq!(w.chunk_count(),1);
    w.insert_chunk(Chunk::new(cp.offset(1,0)));
    assert_eq!(resident_shape_fit(&w,&spider),Ok(()));
    w.set_block_quiet(IVec3::new(16,150,8),STONE);
    assert_eq!(resident_shape_fit(&w,&spider),Err(Rejection::Collision));
    assert_eq!(resident_shape_fit(&w,&creeper),Ok(()));
    assert_eq!(w.chunk_count(),2);
    println!("MONSTER_MIX_SHARED_FIT_OK actual_bodies=5 spider_adjacent=1 enderman_third=1 skeleton_boundary=1 unloaded_refused=1 no_spawn=1 no_load=1");
}
