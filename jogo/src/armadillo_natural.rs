//! Isolated Java 1.21.1 natural creature category facts and one actual
//! resident Savanna site. The engine's simplified biome map does not
//! represent Badlands, Savanna Plateau or Windswept Savanna separately.
//! Do not equate them, renormalize missing donkey/horse/wolf entries or
//! activate a production group scheduler here.
use crate::{biome::{self,Biome},block::{self as b,BlockId,AIR,GRASS},
    chunk::WORLD_HEIGHT,dimension::Dimension,math::{Aabb,IVec3,Vec3},
    mobs::{Mob,MobKind},slime_spawn::NaturalDraws,world::World};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SourceBiome{Savanna,SavannaPlateau,WindsweptSavanna,Badlands,WoodedBadlands,ErodedBadlands}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SourceRow{pub total:u32,pub start:u32,pub end:u32,pub minimum:u8,pub maximum:u8}
impl SourceBiome{
    pub const fn row(self)->SourceRow{
        match self{
            Self::Savanna|Self::WindsweptSavanna=>SourceRow{total:52,start:42,end:52,minimum:2,maximum:3},
            Self::SavannaPlateau=>SourceRow{total:68,start:42,end:52,minimum:2,maximum:3},
            Self::Badlands|Self::ErodedBadlands=>SourceRow{total:6,start:0,end:6,minimum:1,maximum:2},
            Self::WoodedBadlands=>SourceRow{total:8,start:0,end:6,minimum:1,maximum:2},
        }
    }
    pub fn projected(kind:Biome)->Option<Self>{(kind==Biome::Savanna).then_some(Self::Savanna)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Choice{Other,Armadillo{requested:u8}}
/// One exact weighted table draw. An armadillo draw then consumes one
/// bounded group-size sample. Other species keep their original mass;
/// this function never retries or silently chooses an implemented mob.
pub fn choose(kind:SourceBiome,rng:&mut impl NaturalDraws)->Option<Choice>{
    let row=kind.row();
    let ticket=rng.bounded(row.total)?;
    if ticket>=row.total{return None;}
    if !(row.start..row.end).contains(&ticket){return Some(Choice::Other);}
    let bound=u32::from(row.maximum-row.minimum)+1;
    let draw=rng.bounded(bound)?;
    if draw>=bound{return None;}
    Some(Choice::Armadillo{requested:row.minimum+draw as u8})
}
/// Only four verified source-tag members currently available as these
/// actual block IDs. Ordinary sand, dirt and blue terracotta are not
/// substitutes for red sand or the other source-tag colours.
pub fn mapped_floor(id:BlockId)->bool{
    matches!(id,GRASS|crate::arqueologia::COARSE_DIRT|crate::arqueologia::TERRACOTTA|crate::estruturas_restantes::ORANGE_TERRACOTTA)
}
/// Source Animal brightness predicate queries raw brightness at sky
/// darken=0. No dependence on display fog, day brightness or shader.
pub fn bright_enough(sky:u8,block_light:u8)->bool{
    sky<=15&&block_light<=15&&sky.max(block_light)>8
}
/// Verify a single candidate site against actual resident terrain. The
/// caller owns category cap, shared spawn distance, crossing chunk
/// eligibility and candidate offsets; no production group RNG claim.
/// No chunk loading, edit, entity insertion, light recomputation or
/// archive mutation occurs here. Conservative occupied cell refusal.
pub fn candidate_at(world:&World,mobs:&[Mob],at:IVec3,mob_seed:u64)->Option<Mob>{
    if world.dimension!=Dimension::Overworld||at.y<=0||at.y>=WORLD_HEIGHT
        ||!world.is_resident(at)||SourceBiome::projected(biome::biome_at(world.seed,at.x,at.z))!=Some(SourceBiome::Savanna){
        return None;
    }
    let floor=at+IVec3::new(0,-1,0);
    if !world.is_resident(floor)||!mapped_floor(world.get_block(floor))||!b::is_full_cube(world.get_block(floor))||!world.is_solid(floor){return None;}
    let(sky,block_light)=world.get_light(at);
    if !bright_enough(sky,block_light){return None;}
    let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    let mob=Mob::new(MobKind::Armadillo,pos,mob_seed);let bb=mob.aabb();
    for y in bb.min.y.floor()as i32..bb.max.y.ceil()as i32{for z in bb.min.z.floor()as i32..bb.max.z.ceil()as i32{for x in bb.min.x.floor()as i32..bb.max.x.ceil()as i32{
        let p=IVec3::new(x,y,z);
        if !world.is_resident(p)||bb.intersects(Aabb::block(p))&&world.get_block(p)!=AIR{return None;}
    }}}
    if mobs.iter().any(|m|m.id==mob.id||m.health>0.&&bb.intersects(m.aabb())){return None;}
    Some(mob)
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::chunk::ChunkPos;
    struct Draws{samples:Vec<u32>,bounds:Vec<u32>}
    impl NaturalDraws for Draws{
        fn unit(&mut self)->Option<f32>{panic!("no float draw in weighted/count contract")}
        fn bounded(&mut self,b:u32)->Option<u32>{self.bounds.push(b);if self.samples.is_empty(){None}else{Some(self.samples.remove(0))}}
    }
    #[test]
    fn armadillo_natural_weighted_exact(){
        let rows=[SourceBiome::Savanna,SourceBiome::SavannaPlateau,SourceBiome::WindsweptSavanna,
            SourceBiome::Badlands,SourceBiome::WoodedBadlands,SourceBiome::ErodedBadlands];
        let mut case_count=0;
        for kind in rows{
            let row=kind.row();let mut hits=0;
            for ticket in 0..row.total{
                for pack in 0..=1{
                    let mut rng=Draws{samples:vec![ticket,pack],bounds:vec![]};
                    let result=choose(kind,&mut rng).unwrap();
                    if (row.start..row.end).contains(&ticket){
                        hits+=1;assert_eq!(result,Choice::Armadillo{requested:row.minimum+pack as u8});
                        assert_eq!(rng.bounds,vec![row.total,2]);assert!(rng.samples.is_empty());
                    }else{assert_eq!(result,Choice::Other);assert_eq!(rng.bounds,vec![row.total]);assert_eq!(rng.samples,vec![pack]);}
                    case_count+=1;
                }
            }
            assert_eq!(hits,(row.end-row.start)*2);
            let mut invalid=Draws{samples:vec![row.total],bounds:vec![]};assert!(choose(kind,&mut invalid).is_none());
        }
        assert_eq!(SourceBiome::projected(Biome::Savanna),Some(SourceBiome::Savanna));
        for kind in [Biome::Desert,Biome::Plains,Biome::Forest,Biome::Jungle,Biome::Ocean]{
            assert_eq!(SourceBiome::projected(kind),None);
        }
        println!("ARMADILLO_WEIGHTED_CONTRACT_OK cases={case_count} six_source_rows=1 no_renormalization=1 pack_range=1 only_savanna_mapped=1");
    }
    fn savanna_chunk(seed:u64)->ChunkPos{
        for z in -64..=64{for x in -64..=64{
            let cp=ChunkPos::new(x,z);let (bx,bz)=cp.origin();
            if biome::biome_at(seed,bx+8,bz+8)==Biome::Savanna{return cp;}
        }}panic!("no actual Savanna in bounded seed fixture")
    }
    #[test]
    fn armadillo_natural_site_real_world_no_load(){
        for s in 0..16{for b in 0..16{assert_eq!(bright_enough(s,b),s.max(b)>8);}}
        assert!(!bright_enough(16,0));assert!(!bright_enough(0,16));
        for id in [GRASS,crate::arqueologia::COARSE_DIRT,crate::arqueologia::TERRACOTTA,crate::estruturas_restantes::ORANGE_TERRACOTTA]{assert!(mapped_floor(id));}
        for id in [b::DIRT,b::SAND,b::STONE,b::SNOW_LAYER,crate::estruturas_restantes::BLUE_TERRACOTTA]{assert!(!mapped_floor(id));}
        let seed=73;let cp=savanna_chunk(seed);let (x,z)=cp.origin();let mut w=World::new(seed);
        w.generate_area(cp,1);let chunks=w.chunk_count();
        // At least one exact actual generated dry site, not a fake
        // biome flag. Refuse if the generator cannot provide one.
        let real=(x..x+16).flat_map(|xx|(z..z+16).map(move|zz|(xx,zz))).find_map(|(xx,zz)|{
            let y=w.surface_height(xx,zz)+1;
            let p=IVec3::new(xx,y,zz);
            candidate_at(&w,&[],p,101).map(|m|(p,m))
        }).expect("natural Savanna support/brightness missing");
        assert_eq!(real.1.kind,MobKind::Armadillo);assert!(!real.1.armadillo_source_threat_selected());
        assert!(candidate_at(&w,&[real.1],real.0,103).is_none());
        assert_eq!(w.chunk_count(),chunks);
        let at=IVec3::new(x+8,250,z+8);let floor=at+IVec3::new(0,-1,0);
        for yy in 248..256{for zz in z+5..=z+11{for xx in x+5..=x+11{w.set_block_quiet(IVec3::new(xx,yy,zz),AIR);}}}
        w.set_block_quiet(floor,GRASS);w.relight_area(cp);
        assert!(candidate_at(&w,&[],at,105).is_some());
        w.set_block_quiet(floor,b::DIRT);assert!(candidate_at(&w,&[],at,105).is_none());
        w.set_block_quiet(floor,GRASS);w.set_block_quiet(at,b::WATER);assert!(candidate_at(&w,&[],at,105).is_none());
        w.set_block_quiet(at,AIR);
        // Fully cover and surround the cell: actual resident light
        // becomes below admission while body volume stays clear.
        for yy in 249..=251{for zz in z+7..=z+9{for xx in x+7..=x+9{
            let p=IVec3::new(xx,yy,zz);
            if p!=at&&p!=floor{w.set_block_quiet(p,b::STONE);}
        }}}
        w.relight_area(cp);let(s,l)=w.get_light(at);assert!(s.max(l)<=8);
        assert!(candidate_at(&w,&[],at,105).is_none());
        w.set_block_quiet(at+IVec3::new(0,1,0),b::GLOWSTONE);w.relight_area(cp);
        assert!(bright_enough(w.get_light(at).0,w.get_light(at).1));
        assert!(candidate_at(&w,&[],at,105).is_some());
        let before=w.chunk_count();assert!(candidate_at(&w,&[],IVec3::new(x+4096,250,z),107).is_none());assert_eq!(before,w.chunk_count());
        println!("ARMADILLO_NATURAL_SITE_OK actual_savanna=1 actual_generated_support=1 floor_tag=4 brightness_boundary=8 dark_refused=1 light_admit=1 fluid_refused=1 collision_refused=1 no_load=1 no_ordinary_scheduler=1");
    }
}

/// Explicit candidate offsets and seeds belong to a caller. This is a
/// transactional App admission adapter, not a claim of Java's complete
/// natural candidate random walk, cap policy or persistent scheduling.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct GroupPlan{pub requested:u8,sites:Vec<(IVec3,u64)>}
pub(crate) fn plan_group(world:&World,mobs:&[Mob],choice:Choice,budget:usize,sites:&[(IVec3,u64)],
    active:impl Fn(crate::chunk::ChunkPos)->bool)->Option<GroupPlan>{
    let Choice::Armadillo{requested}=choice else{return None;};
    if !(1..=3).contains(&requested)||sites.len()>16||budget==0{return None;}
    let mut staged=Vec::<Mob>::new();let mut selected=Vec::new();
    for &(at,seed) in sites{
        if selected.len()>=budget.min(usize::from(requested)){break;}
        if !active(crate::chunk::ChunkPos::from_world(at.x,at.z)){continue;}
        let Some(m)=candidate_at(world,mobs,at,seed)else{continue;};
        if staged.iter().any(|old|old.id==m.id||old.aabb().intersects(m.aabb())){continue;}
        staged.push(m);selected.push((at,seed));
    }
    if selected.is_empty(){return None;}
    Some(GroupPlan{requested,sites:selected})
}
impl GroupPlan{
    pub(crate) fn len(&self)->usize{self.sites.len()}
    pub(crate) fn commit(self,world:&World,mobs:&mut Vec<Mob>,active:impl Fn(crate::chunk::ChunkPos)->bool)->Option<Vec<u64>>{
        if self.sites.is_empty()||self.sites.len()>usize::from(self.requested){return None;}
        let mut staged=Vec::<Mob>::new();
        for (at,seed) in self.sites{
            if !active(crate::chunk::ChunkPos::from_world(at.x,at.z)){return None;}
            let m=candidate_at(world,mobs,at,seed)?;
            if staged.iter().any(|old|old.id==m.id||old.aabb().intersects(m.aabb())){return None;}
            staged.push(m);
        }
        let ids=staged.iter().map(|m|m.id).collect();mobs.extend(staged);Some(ids)
    }
}


/// Exact Java 1.21.1 CREATURE category cap; independent eligibility
/// and census witnesses remain explicit. Group admission checks the
/// threshold before insertion, not per individual, like the existing
/// source-verified population contract.
#[cfg(feature="qa-creature-group-budget")]
pub(crate) const CREATURE_LIMIT:u16=10;
#[cfg(all(test,feature="qa-creature-group-budget"))]
#[test]
fn creature_group_actual_category_budget_and_receipt(){
    use crate::{chunk::ChunkPos,slime_population::{Eligibility,Population,scaled_cap},slime_spawn::SchedulerRandom};
    for n in 0..=289{assert_eq!(scaled_cap(CREATURE_LIMIT,n),Some(u32::from(n)*10/289));}
    assert_eq!(scaled_cap(CREATURE_LIMIT,28),Some(0));assert_eq!(scaled_cap(CREATURE_LIMIT,29),Some(1));
    let seed=73;
    let cp=(-64..=64).find_map(|z|(-64..=64).find_map(|x|{
        let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();
        (biome::biome_at(seed,bx+8,bz+8)==Biome::Savanna).then_some(p)
    })).unwrap();
    let(x,z)=cp.origin();let mut w=World::new(seed);w.generate_area(cp,3);
    let eligible=Eligibility::checked(&w,cp,(-3..=3).flat_map(|z|(-3..=3).map(move|x|cp.offset(x,z)))).unwrap();
    assert_eq!(eligible.count(),49);
    let mut population=Population::new(eligible,CREATURE_LIMIT,0,0).unwrap();
    assert_eq!(population.cap(),1);
    let mut sites=Vec::new();
    for xx in x..x+16{for zz in z..z+16{
        let at=IVec3::new(xx,w.surface_height(xx,zz)+1,zz);let id=901+2*sites.len()as u64;
        if candidate_at(&w,&[],at,id).is_some(){sites.push((at,id));if sites.len()>=6{break;}}
    }if sites.len()>=6{break;}}
    let choice=(0..256).find_map(|tick|{
        let mut rng=SchedulerRandom::for_chunk(seed,tick,cp);
        let c=choose(SourceBiome::Savanna,&mut rng)?;
        (c==(Choice::Armadillo{requested:3})).then_some(c)
    }).unwrap();
    let mut bodies=Vec::new();let plan=plan_group(&w,&bodies,choice,3,&sites,|p|p==cp).unwrap();
    assert_eq!(plan.len(),3);let chunks=w.chunk_count();
    let mut permit=population.begin(cp,3).unwrap();
    assert!(permit.try_armadillo_group(&w,&mut bodies,plan.clone(),|_|false).is_none());assert!(bodies.is_empty());
    assert_eq!(permit.try_armadillo_group(&w,&mut bodies,plan,|p|p==cp).unwrap().len(),3);
    drop(permit);assert_eq!(population.counts(),(3,3));assert_eq!(bodies.len(),3);assert_eq!(w.chunk_count(),chunks);
    assert!(population.begin(cp,3).is_none());assert_eq!(population.counts(),(3,3));assert_eq!(bodies.len(),3);
    println!("CREATURE_GROUP_CAP_OK cap10=1 integer_rows=290 eligible49_cap1=1 actual_group_crosses_to3=1 inactive_atomic=1 later_refused=1 no_load=1 supplied_census=1");
}

/// Isolated native completed-clock cadence. The source server's
/// creature attempt gate uses game time modulo 400, not daylight.
/// This is merely an admission timestamp, not a world scheduler.
#[cfg(feature="qa-creature-cadence")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct CreatureCadence{last:u64}
#[cfg(feature="qa-creature-cadence")]
impl CreatureCadence{
    pub(crate) fn cold(clock:crate::native_world_clock::Clock)->Self{Self{last:clock.simulated_ticks()}}
    pub(crate) fn complete(&mut self,before:u64,clock:crate::native_world_clock::Clock)->Option<Option<u64>>{
        let end=clock.simulated_ticks();
        if before!=self.last||end<before||end-before>2{return None;}
        let due=if before==end{None}else{
            // Work in relative distances to avoid overflow at u64::MAX.
            let distance=400-before%400;
            (distance<=end-before).then(||before+distance)
        };
        self.last=end;Some(due)
    }
}
#[cfg(all(test,feature="qa-creature-cadence"))]
#[test]
fn creature_completed_clock_cadence_exact_and_no_replay(){
    use crate::native_world_clock::Clock;
    for fps in [20,60,180]{
        let mut clock=Clock::fresh();let mut gate=CreatureCadence::cold(clock);let mut due=Vec::new();
        for _ in 0..80*fps{
            let before=clock.simulated_ticks();clock.advance_completed_frame(1./fps as f32).unwrap();
            if let Some(tick)=gate.complete(before,clock).unwrap(){due.push(tick);}
        }
        assert_eq!(clock.simulated_ticks(),1600);assert_eq!(due,[400,800,1200,1600]);
    }
    let mut clock=Clock::from_parts(23998,399,0,true).unwrap();
    let mut gate=CreatureCadence::cold(clock);
    clock.accepted_sleep().unwrap();assert_eq!(clock.day_ticks(),24000);assert_eq!(gate.complete(399,clock),Some(None));
    clock.set_daylight(false);clock.advance_completed_frame(0.1).unwrap();assert_eq!(clock.day_ticks(),24000);
    assert_eq!(gate.complete(399,clock),Some(Some(400)));
    let stable=gate;assert_eq!(gate.complete(399,clock),None);assert_eq!(gate,stable);
    let mut cold=CreatureCadence::cold(clock);assert_eq!(cold.complete(401,clock),Some(None));
    assert_eq!(cold.complete(399,clock),None);
    let future=Clock::from_parts(24000,404,0,false).unwrap();
    assert_eq!(cold.complete(401,future),None);assert_eq!(cold,CreatureCadence::cold(clock));
    let mut end=Clock::from_parts(24000,u64::MAX-1,0,false).unwrap();let mut bound=CreatureCadence::cold(end);
    end.advance_completed_frame(0.05).unwrap();assert_eq!(bound.complete(u64::MAX-1,end),Some(None));
    println!("CREATURE_CADENCE_CORE_OK fps20_60_180=1 exact400=1 two_tick_crossing=1 daylight_sleep_independent=1 cold_no_replay=1 gap_refused=1 overflow_safe=1");
}

/// Shared Java natural-spawn lower-distance gate. The creature type's
/// far-spawn/despawn predicate is deliberately not asserted here.
/// Coordinates are measured from the candidate feet point and from the
/// center of the supplied shared world-spawn block, never the player's
/// respawn bed. The caller supplies real crossing eligibility.
#[cfg(feature="qa-creature-shared-distance")]
#[derive(Clone,Copy,Debug)]
pub(crate) struct SharedOrigin{
    pub(crate) player:Vec3,
    pub(crate) spawn:IVec3,
    pub(crate) origin:crate::chunk::ChunkPos,
}
#[cfg(feature="qa-creature-shared-distance")]
impl SharedOrigin{
    pub(crate) fn admits(self,at:IVec3,crossing_allowed:impl Fn(crate::chunk::ChunkPos)->bool)->bool{
        if !crate::vehicle::finite(self.player)||at.y<=0||at.y>=WORLD_HEIGHT{return false;}
        let feet=[f64::from(at.x)+0.5,f64::from(at.y),f64::from(at.z)+0.5];
        let p=[f64::from(self.player.x),f64::from(self.player.y),f64::from(self.player.z)];
        let center=[f64::from(self.spawn.x)+0.5,f64::from(self.spawn.y)+0.5,f64::from(self.spawn.z)+0.5];
        let squared=|q:[f64;3]|(feet[0]-q[0]).powi(2)+(feet[1]-q[1]).powi(2)+(feet[2]-q[2]).powi(2);
        if squared(p)<=576.||squared(center)<576.{return false;}
        let cp=crate::chunk::ChunkPos::from_world(at.x,at.z);
        cp==self.origin||crossing_allowed(cp)
    }
}
#[cfg(feature="qa-creature-shared-distance")]
pub(crate) fn plan_distance_group(world:&World,mobs:&[Mob],choice:Choice,budget:usize,sites:&[(IVec3,u64)],
    origin:SharedOrigin,active:impl Fn(crate::chunk::ChunkPos)->bool,crossing_allowed:impl Fn(crate::chunk::ChunkPos)->bool)->Option<GroupPlan>{
    if sites.len()>16{return None;}
    let filtered:Vec<_>=sites.iter().copied().filter(|(at,_)|origin.admits(*at,&crossing_allowed)).collect();
    plan_group(world,mobs,choice,budget,&filtered,active)
}
#[cfg(feature="qa-creature-shared-distance")]
impl GroupPlan{
    pub(crate) fn distance_valid(&self,origin:SharedOrigin,crossing_allowed:impl Fn(crate::chunk::ChunkPos)->bool)->bool{
        self.sites.iter().all(|(at,_)|origin.admits(*at,&crossing_allowed))
    }
    pub(crate) fn commit_with_distance(self,world:&World,mobs:&mut Vec<Mob>,origin:SharedOrigin,
        active:impl Fn(crate::chunk::ChunkPos)->bool,crossing_allowed:impl Fn(crate::chunk::ChunkPos)->bool)->Option<Vec<u64>>{
        if !self.distance_valid(origin,crossing_allowed){return None;}
        self.commit(world,mobs,active)
    }
}

#[cfg(all(test,feature="qa-creature-shared-distance"))]
#[test]
fn creature_shared_distance_boundaries_actual_generated_revalidation(){
    use crate::chunk::ChunkPos;
    let at=IVec3::new(0,64,0);let start=ChunkPos::new(0,0);
    let mut witness=SharedOrigin{player:Vec3::new(24.5,64.,0.5),spawn:IVec3::new(24,64,0),origin:start};
    assert!(!witness.admits(at,|_|true));witness.player.x=24.5001;
    assert!(witness.admits(at,|_|panic!("same chunk must not query crossing")));
    witness.spawn=IVec3::new(23,64,0);assert!(!witness.admits(at,|_|true));
    witness.spawn=IVec3::new(24,64,0);witness.player=Vec3::new(0.5,88.,0.5);
    assert!(!witness.admits(at,|_|true));witness.player.y=88.0001;assert!(witness.admits(at,|_|true));
    witness.player=Vec3::new(f32::NAN,0.,0.);assert!(!witness.admits(at,|_|true));
    let neg=IVec3::new(-1,64,-1);
    witness.player=Vec3::new(40.,64.,0.);witness.spawn=IVec3::new(40,64,0);
    assert!(!witness.admits(neg,|_|false));
    assert!(witness.admits(neg,|p|p==ChunkPos::new(-1,-1)));

    let seed=73;
    let cp=(-64..=64).find_map(|z|(-64..=64).find_map(|x|{
        let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();
        (biome::biome_at(seed,bx+8,bz+8)==Biome::Savanna).then_some(p)
    })).unwrap();
    let(x,z)=cp.origin();let mut w=World::new(seed);w.generate_area(cp,2);
    let mut sites=Vec::new();
    for xx in x..x+16{for zz in z..z+16{
        let p=IVec3::new(xx,w.surface_height(xx,zz)+1,zz);let id=901+2*sites.len()as u64;
        if candidate_at(&w,&[],p,id).is_some(){sites.push((p,id));if sites.len()>=6{break;}}
    }if sites.len()>=6{break;}}
    let first=sites[0].0;
    let far=SharedOrigin{player:Vec3::new((x+50)as f32,first.y as f32,z as f32),spawn:IVec3::new(x-50,first.y,z),origin:cp};
    let near=SharedOrigin{player:Vec3::new(first.x as f32+0.5,first.y as f32,first.z as f32+0.5),..far};
    let choice=Choice::Armadillo{requested:3};let mut bodies=Vec::new();let count=w.chunk_count();
    assert!(plan_distance_group(&w,&bodies,choice,3,&sites[..1],near,|p|p==cp,|_|false).is_none());
    let plan=plan_distance_group(&w,&bodies,choice,3,&sites,far,|p|p==cp,|_|false).unwrap();
    assert_eq!(plan.len(),3);
    assert!(plan.clone().commit_with_distance(&w,&mut bodies,near,|p|p==cp,|_|false).is_none());
    assert!(bodies.is_empty());assert_eq!(w.chunk_count(),count);
    assert_eq!(plan.commit_with_distance(&w,&mut bodies,far,|p|p==cp,|_|false).unwrap().len(),3);
    assert_eq!(bodies.len(),3);assert_eq!(w.chunk_count(),count);
    println!("CREATURE_SHARED_DISTANCE_OK strict_player24=1 spawn_center=1 vertical=1 nonfinite_refused=1 negative_crossing=1 real_generated_group3=1 stale_distance_atomic=1 no_load=1 no_far_range_claim=1");
}
