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
    fn bounded(&mut self,bound:u32)->u32{
        assert!(bound>0&&bound<=i32::MAX as u32);
        if bound.is_power_of_two(){return ((u64::from(bound)*u64::from(self.next(31)))>>31)as u32;}
        loop{let bits=self.next(31)as i32;let val=bits%bound as i32;
            if bits.wrapping_sub(val).wrapping_add(bound as i32-1)>=0{return val as u32;}}
    }
    fn ten(&mut self)->u32{self.bounded(10)}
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
    use crate::{chunk::WORLD_HEIGHT,dimension::Dimension,math::Vec3};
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
    finish_geometry(world,mobs,i,pos,route)
}
#[cfg(feature="qa-slime-spawn-site")]
fn support_valid(world:&crate::world::World,at:crate::math::IVec3)->bool{
    let support=at+crate::math::IVec3::new(0,-1,0);
    world.is_resident(support)&&world.is_solid(support)&&crate::block::is_full_cube(world.get_block(support))
}
#[cfg(feature="qa-slime-spawn-site")]
fn finish_geometry(world:&crate::world::World,mobs:&[crate::mobs::Mob],i:SiteInput,pos:crate::math::Vec3,route:Route)->Option<(Route,crate::mobs::Mob)>{
    use crate::{block::AIR,chunk::WORLD_HEIGHT,math::{Aabb,IVec3},mobs::{Mob,MobKind}};
    if !support_valid(world,i.at){return None;}
    let mob=Mob::new_slime(MobKind::Slime,pos,i.mob_seed,i.size)?;let bb=mob.aabb();
    for y in bb.min.y.floor()as i32..bb.max.y.ceil()as i32{for z in bb.min.z.floor()as i32..bb.max.z.ceil()as i32{for x in bb.min.x.floor()as i32..bb.max.x.ceil()as i32{
        let p=IVec3::new(x,y,z);
        if y<0||y>=WORLD_HEIGHT||!world.is_resident(p){return None;}
        if bb.intersects(Aabb::block(p))&&world.get_block(p)!=AIR{return None;}
    }}}
    if mobs.iter().any(|m|m.health>0.&&bb.intersects(m.aabb())){return None;}
    Some((route,mob))
}
#[cfg(feature="qa-slime-weighted-admission")]
pub(crate) fn try_native_site(world:&crate::world::World,mobs:&[crate::mobs::Mob],i:SiteInput,
    biome:crate::slime_biome_projection::Kind,effective:f32,rng:&mut impl NaturalDraws)->Option<(Route,crate::mobs::Mob)>{
    try_native_site_inner(world,mobs,i,biome,effective,rng,false)
}
/// Java checks player feet distance >24 (<=128 for a monster),
/// then distance to the *center* of the shared spawn block >=24.
/// Do not substitute the player's current respawn or f32 accumulation.
#[cfg(feature="qa-slime-scheduler-native")]
pub(crate) fn scheduled_distance(at:crate::math::IVec3,player:crate::math::Vec3,spawn:crate::math::Vec3)->bool{
    if !crate::vehicle::finite(player)||!crate::vehicle::finite(spawn){return false;}
    let point=[f64::from(at.x)+0.5,f64::from(at.y),f64::from(at.z)+0.5];
    let block=spawn.block_pos();
    let squared=|other:[f64;3]| (point[0]-other[0]).powi(2)+(point[1]-other[1]).powi(2)+(point[2]-other[2]).powi(2);
    let p=squared([f64::from(player.x),f64::from(player.y),f64::from(player.z)]);
    let s=squared([f64::from(block.x)+0.5,f64::from(block.y)+0.5,f64::from(block.z)+0.5]);
    p>576.&&p<=16384.&&s>=576.
}
#[cfg(feature="qa-slime-scheduler-native")]
pub(crate) fn try_scheduled_site(world:&crate::world::World,mobs:&[crate::mobs::Mob],i:SiteInput,
    biome:crate::slime_biome_projection::Kind,effective:f32,rng:&mut impl NaturalDraws)->Option<(Route,crate::mobs::Mob)>{
    try_native_site_inner(world,mobs,i,biome,effective,rng,true)
}
#[cfg(feature="qa-slime-weighted-admission")]
fn try_native_site_inner(world:&crate::world::World,mobs:&[crate::mobs::Mob],mut i:SiteInput,
    biome:crate::slime_biome_projection::Kind,effective:f32,rng:&mut impl NaturalDraws,random_yaw:bool)->Option<(Route,crate::mobs::Mob)>{
    use crate::{dimension::Dimension,math::Vec3,chunk::WORLD_HEIGHT,slime_biome_projection::Kind};
    if world.dimension!=Dimension::Overworld||i.hostile_cap==0||i.sky_darken>15||i.at.y<=0||i.at.y>=WORLD_HEIGHT||!world.is_resident(i.at){return None;}
    if !crate::vehicle::finite(i.player)||!crate::vehicle::finite(i.spawn){return None;}
    let pos=Vec3::new(i.at.x as f32+0.5,i.at.y as f32,i.at.z as f32+0.5);
    #[cfg(feature="qa-slime-scheduler-native")]
    if random_yaw&&!scheduled_distance(i.at,i.player,i.spawn){return None;}
    if !random_yaw{
        let p=pos-i.player;let s=pos-i.spawn;
        if p.dot(p)<=24.*24.||p.dot(p)>128.*128.||s.dot(s)<=24.*24.{return None;}
    }
    let(sky,block)=world.get_light(i.at);
    let ctx=Context{seed:world.seed,x:i.at.x,y_internal:i.at.y,z:i.at.z,swamp:biome==Kind::Swamp,
        moon_phase:i.moon_phase,raw_light:block.max(sky.saturating_sub(i.sky_darken)),peaceful:false};
    let route=natural_route(ctx,rng,|_|support_valid(world,i.at))?;
    let yaw=if random_yaw{let u=rng.unit()?;if !(0.0..1.0).contains(&u){return None;}u*std::f32::consts::TAU}else{0.};
    i.size=natural_size(effective,rng)?;
    let(route,mut mob)=finish_geometry(world,mobs,i,pos,route)?;mob.yaw=yaw;Some((route,mob))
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

/// Explicit draw stream: the ordering from the 1.21.1 natural-spawn
/// predicate is preserved, but the world RNG implementation is not guessed.
pub trait NaturalDraws{
    fn unit(&mut self)->Option<f32>;
    fn bounded(&mut self,limit:u32)->Option<u32>;
    #[cfg(feature="qa-spawn-egg-goat-native")] fn source_double(&mut self)->Option<f64>{None}
    #[cfg(feature="qa-spawn-egg-goat-native")] fn source_boolean(&mut self)->Option<bool>{self.bounded(2).filter(|v|*v<2).map(|v|v!=0)}
}
/// Independent replayable per-chunk completed-tick RNG. JavaRandom
/// bounded/unit arithmetic, not the global Java level RNG sequence.
#[cfg(feature="qa-slime-scheduler-native")]
pub(crate) struct SchedulerRandom(JavaRandom);
#[cfg(feature="qa-slime-scheduler-native")]
impl SchedulerRandom{
    #[cfg(any(feature="qa-creeper-finalize-native",feature="qa-spawn-egg-spawner-clock"))]
    pub(crate) fn next_double(&mut self)->f64{
        let a=u64::from(self.0.next(26));let b=u64::from(self.0.next(27));
        ((a<<27)|b)as f64/9_007_199_254_740_992.0
    }
    #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-creeper-finalize-native"))]
    pub(crate) fn direct_reference_seed(seed:u64)->Self{Self(JavaRandom::new(seed))}
    pub(crate) fn for_chunk(seed:u64,tick:u64,cp:crate::chunk::ChunkPos)->Self{
        let key=seed^tick.wrapping_mul(0x9e3779b97f4a7c15)^
            (cp.x as i64 as u64).rotate_left(11)^(cp.z as i64 as u64).rotate_left(37);
        let key=(key^(key>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let key=(key^(key>>27)).wrapping_mul(0x94d049bb133111eb);
        Self(JavaRandom::new(key^(key>>31)))
    }
}
#[cfg(feature="qa-slime-scheduler-native")]
impl NaturalDraws for SchedulerRandom{
    #[cfg(feature="qa-spawn-egg-goat-native")] fn source_double(&mut self)->Option<f64>{Some(self.next_double())}
    #[cfg(feature="qa-spawn-egg-goat-native")] fn source_boolean(&mut self)->Option<bool>{Some(self.0.next(1)!=0)}
    fn unit(&mut self)->Option<f32>{Some(self.0.next(24)as f32/16_777_216.)}
    fn bounded(&mut self,n:u32)->Option<u32>{if n==0||n>i32::MAX as u32{None}else{Some(self.0.bounded(n))}}
}

/// Java 1.21.1 natural path (spawner/other spawn reasons excluded). The
/// generic placement rule supplied by the caller is terminal on either
/// matching habitat, including failure: no fallback after its rejection.
pub fn natural_route(ctx:Context,rng:&mut impl NaturalDraws,mut generic:impl FnMut(Route)->bool)->Option<Route>{
    if ctx.peaceful||ctx.raw_light>15{return None;}
    let y=ctx.y_internal.checked_sub(64)?;
    let moon=phase_quarters(ctx.moon_phase)? as f32*0.25;
    if ctx.swamp&&(51..=69).contains(&y){
        let a=rng.unit()?;if !(0.0..1.0).contains(&a){return None;}
        if a<0.5{
            let b=rng.unit()?;if !(0.0..1.0).contains(&b){return None;}
            if b<moon{
                let light=rng.bounded(8)?;if light>=8{return None;}
                if u32::from(ctx.raw_light)<=light{
                    return generic(Route::SurfaceSwamp).then_some(Route::SurfaceSwamp);
                }
            }
        }
    }
    let is_chunk=slime_chunk(ctx.seed,ctx.x.div_euclid(16),ctx.z.div_euclid(16));
    // The world draw occurs before checking the independent slime-chunk
    // predicate or the Y<40 bound. This matters for later draws.
    let draw=rng.bounded(10)?;if draw>=10{return None;}
    (draw==0&&is_chunk&&y<40&&generic(Route::UndergroundChunk)).then_some(Route::UndergroundChunk)
}
/// Special difficulty multiplier derived from the actual effective
/// (regional) difficulty. The existing phantom clock/occupation adapter
/// computes that difficulty separately; callers must not substitute mode.
pub fn special_multiplier(effective:f32)->Option<f32>{
    if !effective.is_finite()||effective<0.{return None;}
    Some(if effective<2.{0.}else if effective>4.{1.}else{(effective-2.)/2.})
}
pub fn natural_size(effective:f32,rng:&mut impl NaturalDraws)->Option<u8>{
    let special=special_multiplier(effective)?;
    let init=rng.bounded(3)?;if init>=3{return None;}
    let mut exp=init;
    if exp<2{let x=rng.unit()?;if !(0.0..1.0).contains(&x){return None;}if x<0.5_f32*special{exp+=1;}}
    Some(1u8<<exp)
}

#[cfg(test)]
struct Standard(JavaRandom);
#[cfg(test)]
impl NaturalDraws for Standard{
    fn unit(&mut self)->Option<f32>{Some(self.0.next(24)as f32/16_777_216.)}
    fn bounded(&mut self,n:u32)->Option<u32>{Some(self.0.bounded(n))}
}
#[test]
fn slime_natural_size_draw_order_java_standard_reference(){
    let mut out=Vec::new();let mut counts=[0u32;3];
    for j in 0..64u64{for difficulty in [0.,1.5,2.,2.5,3.,4.,6.75]{
        let mut r=Standard(JavaRandom::new(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(j)));
        for _ in 0..128{let size=natural_size(difficulty,&mut r).unwrap();counts[size.trailing_zeros()as usize]+=1;
            out.push(size);out.extend_from_slice(&r.0.next(31).to_le_bytes());
        }
    }}
    let sha=crate::updater::sha256_hex(&out);assert_eq!(out.len(),286720);
    assert_eq!(sha,"66fd1e93d414a5275fe16223ccf31225f42c09fd11a275dbb54d07bd07733bfc");assert_eq!(counts,[15410,18983,22951]);
    println!("SLIME_SIZE_DRAW_ORDER_OK rows=57344 counts={counts:?} sha={sha} special=0..1");
}
#[test]
fn slime_natural_route_consumes_only_actual_short_circuit_draws(){
    struct Script{f:std::collections::VecDeque<f32>,i:std::collections::VecDeque<(u32,u32)>,calls:Vec<u32>}
    impl Script{fn new(f:&[f32],i:&[(u32,u32)])->Self{Self{f:f.iter().copied().collect(),i:i.iter().copied().collect(),calls:Vec::new()}}}
    impl NaturalDraws for Script{
        fn unit(&mut self)->Option<f32>{self.calls.push(0);self.f.pop_front()}
        fn bounded(&mut self,n:u32)->Option<u32>{self.calls.push(n);let (bound,v)=self.i.pop_front()?;assert_eq!(n,bound);Some(v)}
    }
    let s=Context{seed:73,x:1,y_internal:126,z:1,swamp:true,moon_phase:0,raw_light:4,peaceful:false};
    let mut a=Script::new(&[0.1,0.2],&[(8,4)]);assert_eq!(natural_route(s,&mut a,|_|true),Some(Route::SurfaceSwamp));assert_eq!(a.calls,[0,0,8]);
    // Generic rejection after a successful habitat is terminal.
    let mut a=Script::new(&[0.1,0.2],&[(8,4)]);assert_eq!(natural_route(s,&mut a,|_|false),None);assert_eq!(a.calls,[0,0,8]);
    let mut a=Script::new(&[0.5],&[(10,0)]);assert_eq!(natural_route(s,&mut a,|_|true),None);assert_eq!(a.calls,[0,10]);
    let mut a=Script::new(&[0.2,0.],&[(10,0)]);assert_eq!(natural_route(Context{moon_phase:4,..s},&mut a,|_|true),None);assert_eq!(a.calls,[0,0,10]);
    let mut a=Script::new(&[0.2,0.],&[(8,3),(10,0)]);assert_eq!(natural_route(s,&mut a,|_|true),None);assert_eq!(a.calls,[0,0,8,10]);
    let (x,z)=(-20..0).flat_map(|z|(-20..0).map(move|x|(x,z))).find(|&(x,z)|slime_chunk(s.seed,x,z)).unwrap();
    let cave=Context{x:x*16,z:z*16,y_internal:103,swamp:false,..s};
    let mut a=Script::new(&[],&[(10,0)]);assert_eq!(natural_route(cave,&mut a,|_|true),Some(Route::UndergroundChunk));assert_eq!(a.calls,[10]);
    let mut a=Script::new(&[],&[(10,0)]);assert_eq!(natural_route(Context{y_internal:104,..cave},&mut a,|_|true),None);assert_eq!(a.calls,[10]);
    let mut a=Script::new(&[],&[]);assert_eq!(natural_route(Context{peaceful:true,..cave},&mut a,|_|true),None);assert!(a.calls.is_empty());
    println!("SLIME_NATURAL_DRAW_ORDER_OK paths=8 surface_terminal=1 underground_after_failure=1 peaceful_no_draw=1");
}
