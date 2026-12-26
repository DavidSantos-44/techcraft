//! Candidate natural Slime eligibility kernel, no world scheduler or
//! normal spawn activation. The official habitat description and 1.21.1
//! API establish swamp/underground slime chunks; the numeric candidate
//! expression is cross-checked against real java.util.Random separately.
//! Exact block collision/light and regional group RNG await App evidence.
const MASK:u64=(1u64<<48)-1;
const MULT:u64=0x5deece66d;
const ADD:u64=0xb;
const SCRAMBLE:u64=987_234_911;
struct JavaRandom(u64);
impl JavaRandom{
    fn new(seed:u64)->Self{Self((seed^MULT)&MASK)}
    fn next(&mut self,bits:u32)->u32{self.0=(self.0.wrapping_mul(MULT).wrapping_add(ADD))&MASK;(self.0>>(48-bits))as u32}
    fn ten(&mut self)->u32{loop{
        let bits=self.next(31)as i32;let val=bits%10;
        if bits.wrapping_sub(val).wrapping_add(9)>=0{return val as u32;}
    }}
}
/// Candidate Java chunk expression, retaining signed 32-bit intermediates
/// before widening, and 64-bit overflow exactly. Coordinates are chunks,
/// not blocks; negative divisions must use floor/div_euclid.
pub fn slime_chunk(seed:u64,x:i32,z:i32)->bool{
    let a=x.wrapping_mul(x).wrapping_mul(4_987_142)as i64 as u64;
    let b=x.wrapping_mul(5_947_611)as i64 as u64;
    let c=(z.wrapping_mul(z)as i64).wrapping_mul(4_392_871)as u64;
    let d=z.wrapping_mul(389_711)as i64 as u64;
    JavaRandom::new(seed.wrapping_add(a).wrapping_add(b).wrapping_add(c).wrapping_add(d)^SCRAMBLE).ten()==0
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Route{SurfaceSwamp,UndergroundChunk}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Context{
    pub seed:u64,pub x:i32,pub y_internal:i32,pub z:i32,
    pub swamp:bool,pub moon_phase:u8,pub raw_light:u8,pub peaceful:bool,
}
pub const fn phase_quarters(phase:u8)->Option<u8>{
    match phase{0=>Some(4),1|7=>Some(3),2|6=>Some(2),3|5=>Some(1),4=>Some(0),_=>None}
}
impl Context{
    /// Only habitat-dependent eligibility is decided here, and only
    /// for natural spawn. Caller still needs resident terrain, collision,
    /// fluid-free volume and population bounds. No exact RNG consumption
    /// claim: all caller-supplied samples are independent named draws.
    pub fn decide(self,surface_coin:f32,moon_draw:f32,light_draw:u8,underground_draw:u8)->Option<Route>{
        if self.peaceful||self.raw_light>15||light_draw>7||underground_draw>9||
            !(0.0..1.0).contains(&surface_coin)||!(0.0..1.0).contains(&moon_draw){return None;}
        let moon=phase_quarters(self.moon_phase)? as f32*0.25;
        let y=self.y_internal.checked_sub(64)?;
        if self.swamp&&(51..=69).contains(&y)&&surface_coin<0.5&&moon_draw<moon&&self.raw_light<=light_draw{
            return Some(Route::SurfaceSwamp);
        }
        if y<40&&underground_draw==0&&slime_chunk(self.seed,self.x.div_euclid(16),self.z.div_euclid(16)){
            return Some(Route::UndergroundChunk);
        }
        None
    }
}
#[cfg(test)]
#[test]
fn slime_chunk_java_random_reference_expression_exact(){
    let mut bytes=Vec::new();let mut hits=0u32;
    for j in 0..64u64{let seed=0x9e37_79b9_7f4a_7c15u64.wrapping_mul(j);
        for z in -32..32{for x in -32..32{let b=slime_chunk(seed,x,z);bytes.push(u8::from(b));hits+=u32::from(b);}}
    }
    let edges=[i32::MIN,i32::MAX,-1_875_000,1_875_000,-46_341,46_341,-1,0,1];
    for seed in [i64::MIN as u64,i64::MAX as u64,u64::MAX,0,1]{for z in edges{for x in edges{let b=slime_chunk(seed,x,z);bytes.push(u8::from(b));hits+=u32::from(b);}}}
    let digest=crate::updater::sha256_hex(&bytes);
    assert_eq!(bytes.len(),262_549);
    println!("SLIME_CHUNK_CANDIDATE_JAVA_RANDOM count={} hits={hits} sha={digest}",bytes.len());
    // Filled with independently executed Java reference expression.
    assert_eq!(digest,"3f08f4d677b3ce5e659c1a4053024b97bbd19ce4faf26066dd4b48fa100e5ac3");assert_eq!(hits,26374);
}
#[cfg(test)]
#[test]
fn slime_spawn_candidate_swamp_moon_light_height_and_cave(){
    let s=Context{seed:73,x:-24,y_internal:127,z:-33,swamp:true,moon_phase:0,raw_light:4,peaceful:false};
    assert_eq!(s.decide(0.49,0.99,4,1),Some(Route::SurfaceSwamp));
    assert_eq!(s.decide(0.5,0.,7,1),None);assert_eq!(s.decide(0.,0.,3,1),None);
    assert_eq!(Context{moon_phase:4,..s}.decide(0.,0.,7,1),None);
    assert_eq!(Context{moon_phase:2,..s}.decide(0.,0.5,7,1),None);
    assert_eq!(Context{moon_phase:2,..s}.decide(0.,0.49,7,1),Some(Route::SurfaceSwamp));
    for y in [50,70]{assert_eq!(Context{y_internal:y+64,..s}.decide(0.,0.,7,1),None);}
    for y in [51,69]{assert_eq!(Context{y_internal:y+64,..s}.decide(0.,0.,7,1),Some(Route::SurfaceSwamp));}
    assert_eq!(Context{peaceful:true,..s}.decide(0.,0.,7,1),None);
    assert_eq!(Context{swamp:false,..s}.decide(0.,0.,7,1),None);
    let (cx,cz)=(-20..0).flat_map(|z|(-20..0).map(move|x|(x,z))).find(|&(x,z)|slime_chunk(s.seed,x,z)).unwrap();
    let cave=Context{x:cx*16+15,z:cz*16+15,y_internal:103,swamp:false,raw_light:15,moon_phase:4,..s};
    assert_eq!(cave.decide(0.9,0.9,0,0),Some(Route::UndergroundChunk));assert_eq!(cave.decide(0.,0.,0,1),None);
    assert_eq!(Context{y_internal:104,..cave}.decide(0.,0.,0,0),None);
    for invalid in [8,255]{assert_eq!(Context{moon_phase:invalid,..s}.decide(0.,0.,7,0),None);}
    assert_eq!(s.decide(f32::NAN,0.,7,1),None);
    println!("SLIME_SPAWN_CANDIDATE_OK moon=8 height=4 light_boundary=1 peaceful=1 underground_ignores_light=1 negative_chunk=1 no_scheduler=1");
}

/// Runtime terrain adapter for one proposed location, not a spawn
/// scheduler. Sky darkening, moon phase, size and RNG draws are explicit
/// inputs until the Java scheduler/time integration is audited.
#[cfg(feature="qa-slime-spawn-site")]
#[derive(Clone,Copy,Debug)]
pub struct SiteInput{
    pub at:crate::math::IVec3,pub player:crate::math::Vec3,pub spawn:crate::math::Vec3,
    pub moon_phase:u8,pub sky_darken:u8,pub hostile_cap:usize,pub size:u8,pub mob_seed:u64,
    pub surface_coin:f32,pub moon_draw:f32,pub light_draw:u8,pub underground_draw:u8,
}
#[cfg(feature="qa-slime-spawn-site")]
pub fn try_site(world:&crate::world::World,mobs:&[crate::mobs::Mob],i:SiteInput)->Option<(Route,crate::mobs::Mob)>{
    let hostile=mobs.iter().filter(|m|m.health>0.&&(m.def().hostile||m.kind==crate::mobs::MobKind::Enderman)).count();
    if hostile>=i.hostile_cap{return None;}
    try_site_geometry(world,mobs,i)
}
/// Resident geometry kernel. The ordinary spawner remains disabled; the
/// population bench can reuse this after its explicit group-admission check.
#[cfg(feature="qa-slime-spawn-site")]
pub(crate) fn try_site_geometry(world:&crate::world::World,mobs:&[crate::mobs::Mob],i:SiteInput)->Option<(Route,crate::mobs::Mob)>{
    use crate::{block::{self,AIR},chunk::WORLD_HEIGHT,dimension::Dimension,math::{Aabb,IVec3,Vec3},mobs::{Mob,MobKind}};
    if world.dimension!=Dimension::Overworld||i.hostile_cap==0||i.sky_darken>15||i.at.y<=0||i.at.y>=WORLD_HEIGHT||!world.is_resident(i.at){return None;}
    for p in [i.player,i.spawn]{if !p.x.is_finite()||!p.y.is_finite()||!p.z.is_finite(){return None;}}
    let pos=Vec3::new(i.at.x as f32+0.5,i.at.y as f32,i.at.z as f32+0.5);
    let p=pos-i.player;let s=pos-i.spawn;
    if p.dot(p)<=24.*24.||p.dot(p)>128.*128.||s.dot(s)<=24.*24.{return None;}
    let(sky,block_light)=world.get_light(i.at);
    let raw_light=block_light.max(sky.saturating_sub(i.sky_darken));
    let swamp=crate::biome::biome_at(world.seed,i.at.x,i.at.z)==crate::biome::Biome::Swamp;
    let context=Context{seed:world.seed,x:i.at.x,y_internal:i.at.y,z:i.at.z,swamp,moon_phase:i.moon_phase,raw_light,peaceful:false};
    let route=context.decide(i.surface_coin,i.moon_draw,i.light_draw,i.underground_draw)?;
    let support=i.at+IVec3::new(0,-1,0);
    if !world.is_resident(support)||!world.is_solid(support)||!block::is_full_cube(world.get_block(support)){return None;}
    let mob=Mob::new_slime(MobKind::Slime,pos,i.mob_seed,i.size)?;let bb=mob.aabb();
    // Air-only is conservative, no false collision claims for partially
    // solid blocks. No terrain load; any unknown edge rejects the site.
    for y in bb.min.y.floor()as i32..bb.max.y.ceil()as i32{for z in bb.min.z.floor()as i32..bb.max.z.ceil()as i32{for x in bb.min.x.floor()as i32..bb.max.x.ceil()as i32{
        let p=IVec3::new(x,y,z);
        if y<0||y>=WORLD_HEIGHT||!world.is_resident(p){return None;}
        if bb.intersects(Aabb::block(p))&&world.get_block(p)!=AIR{return None;}
    }}}
    if mobs.iter().any(|m|m.health>0.&&bb.intersects(m.aabb())){return None;}
    Some((route,mob))
}
#[cfg(all(test,feature="qa-slime-spawn-site"))]
#[test]
fn slime_spawn_site_real_terrain_collision_cap_and_residency(){
    use crate::{block::{AIR,STONE,WATER_FLOWING},chunk::ChunkPos,math::{IVec3,Vec3},mobs::{Mob,MobKind},world::World,dimension::Dimension};
    let seed=73;
    let (cx,cz)=(-20..0).flat_map(|z|(-20..0).map(move|x|(x,z))).find(|&(x,z)|slime_chunk(seed,x,z)).unwrap();
    let at=IVec3::new(cx*16+8,100,cz*16+8);
    let mut world=World::new(seed);let cp=ChunkPos::new(cx,cz);
    for dz in -2..=2{for dx in -2..=2{for dy in -1..=3{
        let p=at+IVec3::new(dx,dy,dz);world.set_block_quiet(p,if dy==-1{STONE}else{AIR});
    }}}
    world.relight_chunk(cp);
    let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    let i=SiteInput{at,player:pos+Vec3::new(30.,0.,0.),spawn:pos+Vec3::new(0.,0.,30.),moon_phase:4,sky_darken:0,hostile_cap:10,size:4,mob_seed:83,surface_coin:0.99,moon_draw:0.99,light_draw:0,underground_draw:0};
    let (route,mob)=try_site(&world,&[],i).expect("real negative slime chunk within resident terrain");
    assert_eq!(route,Route::UndergroundChunk);assert_eq!(mob.slime_size(),Some(4));assert_eq!(mob.health,16.);assert_eq!(mob.pos,pos);
    assert!(try_site(&world,&[],SiteInput{size:3,..i}).is_none());assert!(try_site(&world,&[],SiteInput{hostile_cap:0,..i}).is_none());
    assert!(try_site(&world,&[],SiteInput{player:pos,..i}).is_none());assert!(try_site(&world,&[],SiteInput{spawn:pos,..i}).is_none());
    assert!(try_site(&world,&[],SiteInput{player:pos+Vec3::new(129.,0.,0.),..i}).is_none());
    assert!(try_site(&world,&[Mob::new(MobKind::Zombie,pos+Vec3::new(10.,0.,0.),12)],SiteInput{hostile_cap:1,..i}).is_none());
    assert!(try_site(&world,&[Mob::new(MobKind::Cow,pos,12)],i).is_none());
    let obstacle=at+IVec3::new(1,1,0);
    world.set_block_quiet(obstacle,STONE);assert!(try_site(&world,&[],i).is_none());
    world.set_block_quiet(obstacle,WATER_FLOWING);assert!(try_site(&world,&[],i).is_none());
    world.set_block_quiet(obstacle,AIR);assert!(try_site(&world,&[],i).is_some());
    let below=at+IVec3::new(0,-1,0);world.set_block_quiet(below,AIR);assert!(try_site(&world,&[],i).is_none());
    world.set_block_quiet(below,STONE);world.remove_chunk(cp).unwrap();assert!(try_site(&world,&[],i).is_none());
    assert!(!world.is_resident(at));assert!(try_site(&World::new_dimension(seed,Dimension::Infernal),&[],i).is_none());
    println!("SLIME_SITE_NATIVE_CANDIDATE_OK real_chunk=1 real_mob_size4=1 fluid_volume_refused=1 collision_refused=1 cap_refused=1 distance_refused=3 unloaded_refused=1 no_scheduler=1");
}

#[cfg(all(test,feature="qa-slime-spawn-site"))]
#[test]
fn slime_spawn_site_real_swamp_light_and_moon(){
    use crate::{block::{AIR,STONE,GLOWSTONE},math::{IVec3,Vec3},world::World};
    let seed=191;let cp=crate::swamp_native::find_wet_site(seed).expect("real wetland");
    let(x,z)=cp.origin();
    assert_eq!(crate::biome::biome_at(seed,x,z),crate::biome::Biome::Swamp);
    let at=IVec3::new(x,126,z);let mut world=World::new(seed);
    for dz in -2..=2{for dx in -2..=2{for y in 125..=133{
        world.set_block_quiet(IVec3::new(x+dx,y,z+dz),if y==125{STONE}else{AIR});
    }}}
    world.relight_area(cp);
    let pos=Vec3::new(x as f32+0.5,126.,z as f32+0.5);
    let i=SiteInput{at,player:pos+Vec3::new(30.,0.,0.),spawn:pos+Vec3::new(0.,0.,30.),moon_phase:0,sky_darken:15,hostile_cap:10,size:1,mob_seed:83,surface_coin:0.,moon_draw:0.,light_draw:7,underground_draw:1};
    assert_eq!(world.get_light(at).1,0);let (route,mob)=try_site(&world,&[],i).expect("actual swamp at full moon");
    assert_eq!(route,Route::SurfaceSwamp);assert_eq!(mob.slime_size(),Some(1));
    assert!(try_site(&world,&[],SiteInput{moon_phase:4,..i}).is_none());
    assert!(try_site(&world,&[],SiteInput{surface_coin:0.5,..i}).is_none());
    let glowing=at+IVec3::new(1,0,0);world.set_block(glowing,GLOWSTONE);world.relight_area(cp);
    assert!(world.get_light(at).1>7);assert!(try_site(&world,&[],i).is_none());
    world.set_block(glowing,AIR);world.relight_area(cp);assert!(try_site(&world,&[],i).is_some());
    println!("SLIME_SITE_SWAMP_NATIVE_OK natural_biome=1 full_moon=1 new_moon_refused=1 real_block_light_refused=1 after_light_removed=1 no_scheduler=1");
}
