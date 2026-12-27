//! Isolated single-player population-admission contract; no natural spawning
//! activation. An explicit eligibility witness is separate from mere chunk
//! residency, and global/local counts are supplied by a future audited census.
//! Integer scaling and group-before-admission behavior are documented in
//! QA-SLIME-SPAWN-SITE.md; no reproduction of the original implementation.
use crate::{chunk::ChunkPos,dimension::Dimension,mobs::Mob,slime_spawn::{self,Route,SiteInput},world::World};
const RADIUS:i64=8;
const EDGE:usize=17;
const AREA:usize=EDGE*EDGE;
/// O(1) bit membership in a 17 by 17 witness around one player.
/// Caller must supply genuine simulation-eligible chunks, never all cached
/// or renderable chunks. Missing/out-of-window data refuses the snapshot.
#[derive(Clone,Debug)]
pub struct Eligibility{center:ChunkPos,words:[u64;5],count:u16}
impl Eligibility{
    fn bit(&self,p:ChunkPos)->Option<(usize,u64)>{
        let dx=i64::from(p.x)-i64::from(self.center.x)+RADIUS;
        let dz=i64::from(p.z)-i64::from(self.center.z)+RADIUS;
        if !(0..EDGE as i64).contains(&dx)||!(0..EDGE as i64).contains(&dz){return None;}
        let index=dz as usize*EDGE+dx as usize;Some((index/64,1u64<<(index%64)))
    }
    pub fn checked(world:&World,center:ChunkPos,eligible:impl IntoIterator<Item=ChunkPos>)->Option<Self>{
        if world.dimension!=Dimension::Overworld{return None;}
        let mut s=Self{center,words:[0;5],count:0};
        for p in eligible{
            if world.chunk(p).is_none(){return None;}
            let(word,bit)=s.bit(p)?;
            if s.words[word]&bit==0{s.words[word]|=bit;s.count+=1;}
        }
        Some(s)
    }
    pub fn contains(&self,p:ChunkPos)->bool{self.bit(p).is_some_and(|(w,b)|self.words[w]&b!=0)}
    pub fn count(&self)->u16{self.count}
    #[cfg(feature="qa-slime-scheduler-native")]
    pub(crate) fn chunks(&self)->impl Iterator<Item=ChunkPos>+'_ {
        (-8..=8).flat_map(move|z|(-8..=8).map(move|x|self.center.offset(x,z))).filter(|&p|self.contains(p))
    }
}
/// Pure reference arithmetic, avoiding floating-point rounding. Limits are
/// inputs: no assertion that a TechCraft category/census already matches Java.
pub fn scaled_cap(limit:u16,eligible:u16)->Option<u32>{
    if usize::from(eligible)>AREA{return None;}
    Some(u32::from(limit)*u32::from(eligible)/AREA as u32)
}
#[derive(Clone,Debug)]
pub struct Population{eligible:Eligibility,limit:u16,global:u32,local:u32}
impl Population{
    pub fn new(eligible:Eligibility,limit:u16,global:u32,local:u32)->Option<Self>{
        if local>global{return None;}
        Some(Self{eligible,limit,global,local})
    }
    pub fn counts(&self)->(u32,u32){(self.global,self.local)}
    pub fn cap(&self)->u32{scaled_cap(self.limit,self.eligible.count()).expect("bounded eligibility")}
    /// Check once when beginning a proposed group. A successful group can
    /// cross the global threshold; a later group must observe its receipt.
    /// Supplied group size is a separate audited input, not a guessed rate.
    pub fn begin(&mut self,site:ChunkPos,max_successes:u8)->Option<Permit<'_>>{
        if max_successes==0||!self.eligible.contains(site)||self.global>=self.cap()||self.local>=u32::from(self.limit){return None;}
        Some(Permit{budget:self,left:max_successes})
    }
}
pub struct Permit<'a>{budget:&'a mut Population,left:u8}
impl Permit<'_>{
    #[cfg(feature="qa-mooshroom-first-admission")]
    pub(crate) fn try_mooshroom_first(&mut self,w:&World,mobs:&mut Vec<Mob>,extra:&[crate::math::Aabb],
        group:&mut crate::mooshroom_natural_site::FirstAdult,at:crate::math::IVec3,sky:u8,id:u64,
        origin:crate::armadillo_natural::SharedOrigin,active:impl Fn(ChunkPos)->bool,draw:&mut impl slime_spawn::NaturalDraws)->bool{
        if self.left==0||self.budget.limit!=crate::armadillo_natural::CREATURE_LIMIT||group.committed()||
            !self.budget.eligible.contains(ChunkPos::from_world(at.x,at.z)){return false;}
        let Some(global)=self.budget.global.checked_add(1)else{return false;};let Some(local)=self.budget.local.checked_add(1)else{return false;};
        let eligible=&self.budget.eligible;
        let Some(body)=group.stage(w,mobs,extra,at,sky,id,origin,|p|eligible.contains(p)&&active(p),draw)else{return false;};
        mobs.push(body);group.mark_committed();self.budget.global=global;self.budget.local=local;self.left-=1;true
    }
    /// Commit actual resident geometry and mob insertion before advancing
    /// counts. A refused candidate spends no group receipt. The legacy cap
    /// is intentionally not rechecked per member; local group limits are
    /// explicit. This API is never reached by the ordinary scheduler.
    pub fn try_spawn(&mut self,world:&World,mobs:&mut Vec<Mob>,input:SiteInput)->Option<Route>{
        if self.left==0||input.hostile_cap==0||!self.budget.eligible.contains(ChunkPos::from_world(input.at.x,input.at.z)){return None;}
        let (route,mob)=slime_spawn::try_site_geometry(world,mobs,input)?;
        if mobs.iter().any(|m|m.id==mob.id){return None;}
        let global=self.budget.global.checked_add(1)?;let local=self.budget.local.checked_add(1)?;
        #[cfg(feature="qa-slime-census-native")]
        let mob={let mut mob=mob;mob.positive_ordinary_spawn();mob};
        mobs.push(mob);self.budget.global=global;self.budget.local=local;self.left-=1;Some(route)
    }
    #[cfg(feature="qa-parrot-natural-scheduler")]
    pub(crate) fn try_parrot(&mut self,world:&World,mobs:&mut Vec<Mob>,at:crate::math::IVec3,sky:u8,id:u64,pick:u32,
        origin:crate::armadillo_natural::SharedOrigin,extra:&[crate::math::Aabb],mut bounded:impl FnMut(u32)->Option<u32>)->bool{
        use crate::{parrot_contract::{Habitat,spawn_site},vehicle};
        if self.left==0||!Habitat::Jungle.selected(pick)||mobs.iter().any(|m|m.id==id)||!self.budget.eligible.contains(ChunkPos::from_world(at.x,at.z))
            ||!origin.admits(at,|p|self.budget.eligible.contains(p)){return false;}
        let Some(pos)=spawn_site::natural_site(world,at,sky,|p|self.budget.eligible.contains(ChunkPos::from_world(p.x,p.z)))else{return false;};
        let body=vehicle::body(pos,0.25,0.9);
        if mobs.iter().any(|m|m.health>0.&&body.intersects(m.aabb()))||extra.iter().any(|b|body.intersects(*b)){return false;}
        let Some(mob)=Mob::new_selected_parrot(pos,id,|n|bounded(n))else{return false;};
        let Some(global)=self.budget.global.checked_add(1)else{return false;};
        let Some(local)=self.budget.local.checked_add(1)else{return false;};
        mobs.push(mob);self.budget.global=global;self.budget.local=local;self.left-=1;true
    }

    #[cfg(feature="qa-donkey-natural-site")]
    pub(crate) fn try_donkey(&mut self,w:&World,mobs:&[Mob],fleet:&mut crate::horse::HorseFleet,at:crate::math::IVec3,sky:u8,id:u32,
        origin:crate::armadillo_natural::SharedOrigin,extra:&[crate::math::Aabb],group:&mut crate::donkey_natural::Group,draw:&mut impl crate::slime_spawn::NaturalDraws)->bool{
        use crate::{donkey_natural,vehicle};
        if self.left==0||group.left()==0||!self.budget.eligible.contains(ChunkPos::from_world(at.x,at.z))||
            !origin.admits(at,|p|self.budget.eligible.contains(p))||fleet.records().iter().any(|h|h.id==id){return false}
        let Some(pos)=donkey_natural::site(w,at,sky,group.habitat,|p|self.budget.eligible.contains(ChunkPos::from_world(p.x,p.z)))else{return false};
        let body=vehicle::body(pos,1.396484375_f32*0.5,1.5);
        if mobs.iter().any(|m|m.health>0.&&body.intersects(m.aabb()))||extra.iter().any(|b|body.intersects(*b))||fleet.has_live_body_intersection(body){return false}
        let Some(global)=self.budget.global.checked_add(1)else{return false};let Some(local)=self.budget.local.checked_add(1)else{return false};
        let Some(row)=group.next(id,draw)else{return false};
        if !fleet.admit_selected_donkey(id,pos,row){return false}
        group.committed();self.budget.global=global;self.budget.local=local;self.left-=1;true
    }
    /// Category admission reuses the existing cap witness. This is an
    /// explicitly supplied creature census, not an assertion that every
    /// production entity carrier has been classified.
    #[cfg(feature="qa-creature-group-budget")]
    pub(crate) fn try_armadillo_group(&mut self,world:&World,mobs:&mut Vec<Mob>,
        plan:crate::armadillo_natural::GroupPlan,active:impl Fn(ChunkPos)->bool)->Option<Vec<u64>>{
        let n=plan.len();
        if n==0||n>usize::from(self.left){return None;}
        let global=self.budget.global.checked_add(n as u32)?;
        let local=self.budget.local.checked_add(n as u32)?;
        let eligible=&self.budget.eligible;
        let ids=plan.commit(world,mobs,|p|eligible.contains(p)&&active(p))?;
        assert_eq!(ids.len(),n);
        self.budget.global=global;self.budget.local=local;self.left-=n as u8;
        Some(ids)
    }
    /// Revalidate the shared spawn origin immediately before the
    /// category receipt; no count or body mutation on stale distance.
    #[cfg(feature="qa-creature-shared-distance-app")]
    pub(crate) fn try_armadillo_group_with_distance(&mut self,world:&World,mobs:&mut Vec<Mob>,
        plan:crate::armadillo_natural::GroupPlan,origin:crate::armadillo_natural::SharedOrigin,
        active:impl Fn(ChunkPos)->bool,crossing_allowed:impl Fn(ChunkPos)->bool)->Option<Vec<u64>>{
        if !plan.distance_valid(origin,crossing_allowed){return None;}
        self.try_armadillo_group(world,mobs,plan,active)
    }
    #[cfg(feature="qa-slime-weighted-admission")]
    pub(crate) fn try_native(&mut self,world:&World,mobs:&mut Vec<Mob>,input:SiteInput,
      biome:crate::slime_biome_projection::Kind,effective:f32,rng:&mut impl slime_spawn::NaturalDraws)->Option<Route>{
        if self.left==0||!self.budget.eligible.contains(ChunkPos::from_world(input.at.x,input.at.z)){return None;}
        let (route,mut mob)=slime_spawn::try_native_site(world,mobs,input,biome,effective,rng)?;
        if mobs.iter().any(|m|m.id==mob.id){return None;}
        let global=self.budget.global.checked_add(1)?;let local=self.budget.local.checked_add(1)?;
        mob.positive_ordinary_spawn();mobs.push(mob);self.budget.global=global;self.budget.local=local;self.left-=1;Some(route)
    }
    #[cfg(feature="qa-creeper-scheduler-native")]
    pub(crate) fn try_creeper(&mut self,world:&World,mobs:&mut Vec<Mob>,extra:&[crate::math::Aabb],
        input:crate::creeper_ground::Context,rng:&mut impl crate::creeper_finalize::FinalizeDraws)->bool{
        if self.left==0||!self.budget.eligible.contains(ChunkPos::from_world(input.at.x,input.at.z)){return false;}
        let Ok(mut mob)=crate::creeper_ground::candidate(world,mobs,extra,input,rng)else{return false;};
        if !crate::creeper_finalize::apply(&mut mob,rng){return false;}
        let Some(global)=self.budget.global.checked_add(1)else{return false;};
        let Some(local)=self.budget.local.checked_add(1)else{return false;};
        mob.positive_ordinary_spawn();
        if !crate::creeper_native_archive::confirmed(&mob){return false;}
        mobs.push(mob);self.budget.global=global;self.budget.local=local;self.left-=1;true
    }
    #[cfg(feature="qa-slime-scheduler-native")]
    pub(crate) fn try_scheduled(&mut self,world:&World,mobs:&mut Vec<Mob>,input:SiteInput,
      biome:crate::slime_biome_projection::Kind,effective:f32,rng:&mut impl slime_spawn::NaturalDraws)->Option<Route>{
        if self.left==0||!self.budget.eligible.contains(ChunkPos::from_world(input.at.x,input.at.z)){return None;}
        let (route,mut mob)=slime_spawn::try_scheduled_site(world,mobs,input,biome,effective,rng)?;
        if mobs.iter().any(|m|m.id==mob.id){return None;}
        let global=self.budget.global.checked_add(1)?;let local=self.budget.local.checked_add(1)?;
        mob.positive_ordinary_spawn();mobs.push(mob);self.budget.global=global;self.budget.local=local;self.left-=1;Some(route)
    }
}

#[test]
fn slime_population_scaled_cap_java_integer_reference(){
    let mut bytes=Vec::new();let mut n=0;
    for limit in [0,1,5,10,15,20,70,255,65535]{
        for count in 0..=289{
            let value=scaled_cap(limit,count).unwrap();bytes.extend_from_slice(&value.to_le_bytes());n+=1;
        }
    }
    let sha=crate::updater::sha256_hex(&bytes);
    assert_eq!(n,2610);assert_eq!(scaled_cap(70,289),Some(70));assert_eq!(scaled_cap(70,169),Some(40));
    assert_eq!(scaled_cap(70,4),Some(0));assert_eq!(scaled_cap(70,5),Some(1));assert_eq!(scaled_cap(70,290),None);
    assert_eq!(sha,"9ec476d1d78d10375ca63c2380bb1d820847f273281a9055bf184decf44c4c84");
    println!("SLIME_POPULATION_CAP_OK rows={n} sha={sha} formula=integer no_scheduler=1");
}
#[test]
fn slime_population_real_world_group_receipts(){
    use crate::{block::{AIR,STONE,WATER_FLOWING},chunk::Chunk,math::{IVec3,Vec3},mobs::MobKind};
    let seed=73;
    let(cx,cz)=(-20..0).flat_map(|z|(-20..0).map(move|x|(x,z))).find(|&(x,z)|slime_spawn::slime_chunk(seed,x,z)).unwrap();
    let cp=ChunkPos::new(cx,cz);let mut w=World::new(seed);
    let positions=[cp,cp.offset(1,0),cp.offset(0,1),cp.offset(-1,0),cp.offset(0,-1)];
    for p in positions{w.insert_chunk(Chunk::new(p));}
    let outside=cp.offset(8,8);w.insert_chunk(Chunk::new(outside));
    // There are six resident chunks, but only five supplied as eligible.
    // Duplicates do not increase cap and the extra resident chunk is excluded.
    let eligible=Eligibility::checked(&w,cp,positions.into_iter().chain([cp])).unwrap();
    assert_eq!(w.chunk_count(),6);assert_eq!(eligible.count(),5);assert!(!eligible.contains(outside));
    assert!(Eligibility::checked(&w,cp,[cp.offset(7,7)]).is_none());
    assert!(Eligibility::checked(&w,cp.offset(30,30),[cp]).is_none());
    assert!(Population::new(eligible.clone(),70,0,1).is_none());
    let at=IVec3::new(cx*16+4,100,cz*16+4);
    let second=at+IVec3::new(6,0,0);
    for p in [at,second]{
        for dz in -1..=1{for dx in -1..=1{for y in -1..=2{
            w.set_block_quiet(p+IVec3::new(dx,y,dz),if y==-1{STONE}else{AIR});
        }}}
    }
    w.relight_chunk(cp);
    let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    let mut i=SiteInput{at,player:pos+Vec3::new(-30.,0.,0.),spawn:pos+Vec3::new(0.,0.,30.),moon_phase:4,sky_darken:0,hostile_cap:70,size:1,mob_seed:83,surface_coin:0.99,moon_draw:0.99,light_draw:0,underground_draw:0};
    let mut mobs=Vec::new();let mut budget=Population::new(eligible,70,0,0).unwrap();
    assert_eq!(budget.cap(),1);assert!(budget.begin(outside,2).is_none());
    {
        let mut permit=budget.begin(cp,2).unwrap();
        w.set_block_quiet(at,WATER_FLOWING);assert!(permit.try_spawn(&w,&mut mobs,i).is_none());assert!(mobs.is_empty());
        w.set_block_quiet(at,AIR);assert_eq!(permit.try_spawn(&w,&mut mobs,i),Some(Route::UndergroundChunk));
        assert!(permit.try_spawn(&w,&mut mobs,i).is_none());assert_eq!(mobs.len(),1);
        i.at=second;i.mob_seed=84;
        assert_eq!(permit.try_spawn(&w,&mut mobs,i),Some(Route::UndergroundChunk));
        assert!(permit.try_spawn(&w,&mut mobs,i).is_none());
    }
    assert_eq!(mobs.len(),2);assert!(mobs.iter().all(|m|m.kind==MobKind::Slime&&m.slime_size()==Some(1)));
    #[cfg(feature="qa-slime-census-native")]
    assert!(mobs.iter().all(|m|m.native_census_persistence()==Persistence::No));
    assert_eq!(budget.counts(),(2,2));assert!(budget.begin(cp,2).is_none());
    assert_eq!(w.chunk_count(),6);
    println!("SLIME_POPULATION_GROUP_OK resident=6 eligible=5 cap=1 group=2 received=2 rejected_water=1 rejected_collision=1 subsequent_group_refused=1 no_new_chunks=1 normal_disabled=1");
}

/// Actual engine-active witness, not every chunk retained in World's
/// cache, not the render frustum, not a requested/in-flight worker chunk.
/// TechCraft has no distinct Java simulation-distance ticket manager yet.
pub fn engine_eligible(world:&World,streamer:&crate::streaming::ChunkStreamer,player:crate::math::Vec3)->Option<Eligibility>{
    if !crate::vehicle::finite(player){return None;}
    let p=player.block_pos();let center=ChunkPos::from_world(p.x,p.z);
    Eligibility::checked(world,center,(-8..=8).flat_map(|z|(-8..=8).map(move|x|center.offset(x,z))).filter(|&p|streamer.is_active(p)))
}

/// Typed persistence evidence instead of treating all retained mobs as
/// Java isPersistenceRequired. The real native sources must supply it.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Persistence{No,Yes,Unknown}
/// Categories in known Java 1.21.1 overlap only. Creaking is not part of
/// that version; refuse claiming a census for it rather than misclassify.
fn monster_kind(kind:crate::mobs::MobKind)->Option<bool>{
    use crate::mobs::MobKind::*;
    match kind{
        Zombie|PigZombie|Enderman|Blaze|Spider|Ghast|WitherSkeleton|Skeleton|Creeper|Witch|Slime|MagmaCube|Husk|CaveSpider|Stray|
        Piglin|PiglinBrute|Hoglin|Zoglin|Guardian|ElderGuardian|Pillager|Evoker|Vindicator|Vex|Drowned|ZombieVillager|Bogged|Ravager=>Some(true),
        Pig|Sheep|Villager|Golem|Rabbit|Cow|Chicken|Squid|GlowSquid|MooshroomRed|MooshroomBrown|Wolf|Armadillo|Strider|Cat|
        Camel|Sniffer|Allay|Axolotl|Goat|Turtle|Dolphin|Fox|PolarBear|Panda=>Some(false),
        Creaking=>None,
        #[cfg(feature="qa-parrot-body")] Parrot=>Some(false), // source creature category, not a monster
        #[cfg(feature="qa-ocelot-body")] Ocelot=>Some(false), // actual EntityType CREATURE despite weighted MONSTER spawn-list entry
        #[cfg(feature="qa-bat-native")] Bat=>Some(false),
        #[cfg(feature="qa-endermite-native")] Endermite=>Some(true),
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Counts{pub global:u32,pub local:u32}
/// A census of the actual Mob carrier plus a separately authenticated
/// snapshot of other entity carriers is needed for a full cap. This
/// function measures just the Mob carrier, and explicitly excludes
/// cached/non-active bodies. The external monster owners (phantom,
/// shulker, silverfish, trial and bosses) are not implicitly zero.
pub fn engine_mob_counts(world:&World,streamer:&crate::streaming::ChunkStreamer,eligible:&Eligibility,mobs:&[Mob],
    mut evidence:impl FnMut(&Mob)->Persistence)->Option<Counts>{
    let mut result=Counts{global:0,local:0};let mut seen=std::collections::HashSet::with_capacity(mobs.len());
    for m in mobs{
        if !m.health.is_finite()||!crate::vehicle::finite(m.pos)||!seen.insert(m.id){return None;}
        if m.health<=0.{continue;}
        let p=m.pos.block_pos();let chunk=ChunkPos::from_world(p.x,p.z);
        if !streamer.is_active(chunk){continue;}
        if world.chunk(chunk).is_none(){return None;}
        if !monster_kind(m.kind)?{continue;}
        match evidence(m){Persistence::Yes=>continue,Persistence::Unknown=>return None,Persistence::No=>{}}
        result.global=result.global.checked_add(1)?;
        if eligible.contains(chunk){result.local=result.local.checked_add(1)?;}
    }
    Some(result)
}

/// Actual positive-source census of the Mob carrier only. Returns None
/// for unsupported live monsters, not an artificially lowered count.
#[cfg(feature="qa-slime-census-native")]
pub fn native_mob_counts(world:&World,streamer:&crate::streaming::ChunkStreamer,eligible:&Eligibility,mobs:&[Mob])->Option<Counts>{
    engine_mob_counts(world,streamer,eligible,mobs,Mob::native_census_persistence)
}

/// Other native carriers are kept out of the Mob vector. Every active row
/// must have a classified source; never silently count unknown as zero.
#[cfg(feature="qa-slime-census-carriers")]
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct ExternalBody{pub pos:crate::math::Vec3,pub health:f32,pub evidence:Persistence}
#[cfg(feature="qa-slime-census-carriers")]
pub(crate) fn external_census(world:&World,streamer:&crate::streaming::ChunkStreamer,eligible:&Eligibility,
    mut counts:Counts,bodies:impl IntoIterator<Item=ExternalBody>)->Option<Counts>{
    for b in bodies{
        if !b.health.is_finite()||!crate::vehicle::finite(b.pos){return None;}
        if b.health<=0.{continue;}
        let p=b.pos.block_pos();let cp=ChunkPos::from_world(p.x,p.z);
        if !streamer.is_active(cp){continue;}
        if world.chunk(cp).is_none(){return None;}
        match b.evidence{Persistence::Yes=>continue,Persistence::Unknown=>return None,Persistence::No=>{}}
        counts.global=counts.global.checked_add(1)?;
        if eligible.contains(cp){counts.local=counts.local.checked_add(1)?;}
    }
    Some(counts)
}

/// Ordinary complete-history candidate. Uses the existing Java occupation
/// arithmetic with real engine-active chunks; the ledger is not yet saved
/// or connected to new-world initialization. Cannot be initialized over
/// an older world's elapsed clock and claim zeros for its prior history.
#[derive(Clone,Default,Debug,PartialEq,Eq)]
pub struct EngineOccupation{
    sampled_ticks:u64,known:bool,
    body:crate::phantom_attempt::JavaChunkOccupation,
}
pub const MAX_OCCUPIED_ROWS:usize=1<<20;
impl EngineOccupation{
    pub fn new(clock:crate::native_world_clock::Clock)->Option<Self>{
        (clock.simulated_ticks()==0).then(||Self{known:true,..Self::default()})
    }
    pub fn known(&self)->bool{self.known}
    pub fn sampled_ticks(&self)->u64{self.sampled_ticks}
    pub fn invalidate(&mut self,clock:crate::native_world_clock::Clock){
        self.known=false;self.body=Default::default();self.sampled_ticks=clock.simulated_ticks();
    }
    pub fn restore(clock:crate::native_world_clock::Clock,known:bool,sampled_ticks:u64,rows:&[(ChunkPos,u64)])->Option<Self>{
        let lim=crate::dimension::Dimension::Overworld.coord_limit()/16+1;
        if sampled_ticks!=clock.simulated_ticks()||rows.len()>MAX_OCCUPIED_ROWS||(!known&&!rows.is_empty())
           ||rows.iter().any(|(p,_)|p.x.unsigned_abs()>lim as u32||p.z.unsigned_abs()>lim as u32){return None;}
        let body=crate::phantom_attempt::JavaChunkOccupation::from_records(clock.java(),rows)?;
        Some(Self{sampled_ticks,known,body})
    }
    pub fn completed(&mut self,world:&World,streamer:&crate::streaming::ChunkStreamer,player:crate::math::Vec3,
        clock:crate::native_world_clock::Clock)->bool{
        let Some(delta)=clock.simulated_ticks().checked_sub(self.sampled_ticks)else{return false;};
        // Never backfill omitted frames. Existing global clock contributes
        // at most two completed game ticks per frame.
        if delta>2{return false;}
        if !self.known||world.dimension!=Dimension::Overworld||delta==0{
            self.sampled_ticks=clock.simulated_ticks();return true;
        }
        let Some(eligible)=engine_eligible(world,streamer,player)else{return false;};
        let center=eligible.center;
        let players=[[f64::from(player.x),f64::from(player.z)]];
        // Refuse before partial mutation if the bounded native history
        // cannot store every newly eligible positive row for this step.
        if self.body.len()>MAX_OCCUPIED_ROWS-AREA{
            let mut new=0;
            for z in -8..=8{for x in -8..=8{let p=center.offset(x,z);
                if eligible.contains(p)&&!self.body.contains(p)
                    &&crate::phantom_attempt::java_chunk_occupation_delta(delta,p,true,true,players)>0{new+=1;}
            }}
            if self.body.len()+new>MAX_OCCUPIED_ROWS{return false;}
        }
        for z in -8..=8{for x in -8..=8{let p=center.offset(x,z);
            if eligible.contains(p){self.body.record(delta,p,true,true,players);}
        }}
        self.sampled_ticks=clock.simulated_ticks();true
    }
    pub fn at(&self,p:ChunkPos,world:&World,streamer:&crate::streaming::ChunkStreamer)->Option<u64>{
        self.body.at(p,self.known&&world.dimension==Dimension::Overworld&&streamer.is_active(p)&&world.chunk(p).is_some())
    }
    pub fn records(&self)->Vec<(ChunkPos,u64)>{self.body.records()}
}

#[test]
fn slime_population_engine_active_census_and_occupation(){
    use crate::{chunk::Chunk,math::Vec3,mobs::MobKind,streaming::{ChunkStreamer,StreamConfig},native_world_clock::Clock};
    let mut world=World::new(199);let mut streamer=ChunkStreamer::new(StreamConfig::default());
    let center=ChunkPos::new(0,0);
    for z in -1..=1{for x in -1..=1{world.insert_chunk(Chunk::new(ChunkPos::new(x,z)));}}
    let cached=ChunkPos::new(2,0);world.insert_chunk(Chunk::new(cached));
    let distant=ChunkPos::new(8,0);world.insert_chunk(Chunk::new(distant));
    let beyond=ChunkPos::new(9,0);world.insert_chunk(Chunk::new(beyond));
    streamer.prime(&mut world,center,1);streamer.prime(&mut world,distant,0);streamer.prime(&mut world,beyond,0);
    assert_eq!(world.chunk_count(),12);assert_eq!(streamer.active_count(),11);
    let p=Vec3::new(8.,80.,8.);let eligible=engine_eligible(&world,&streamer,p).unwrap();
    assert_eq!(eligible.count(),10);assert!(!eligible.contains(cached));assert!(!eligible.contains(beyond));
    let pos=|c:ChunkPos|Vec3::new(c.x as f32*16.+8.,80.,c.z as f32*16.+8.);
    let mut mobs=vec![Mob::new(MobKind::Enderman,p,1),Mob::new(MobKind::PigZombie,pos(distant),3),
      Mob::new(MobKind::Spider,pos(beyond),5),Mob::new(MobKind::Zombie,pos(cached),7),
      Mob::new(MobKind::Golem,p,9),Mob::new(MobKind::Creeper,p,11),Mob::new(MobKind::Slime,p,13)];
    mobs[6].health=0.;
    let evidence=|m:&Mob|if m.id==11{Persistence::Yes}else{Persistence::No};
    assert_eq!(engine_mob_counts(&world,&streamer,&eligible,&mobs,evidence),Some(Counts{global:3,local:2}));
    assert!(engine_mob_counts(&world,&streamer,&eligible,&mobs,|_|Persistence::Unknown).is_none());
    let copy=mobs[0];mobs.push(copy);
    assert!(engine_mob_counts(&world,&streamer,&eligible,&mobs,evidence).is_none());mobs.pop();
    let mut clock=Clock::fresh();let mut t=EngineOccupation::new(clock).unwrap();
    clock.advance_completed_frame(0.02).unwrap();assert!(t.completed(&world,&streamer,p,clock));assert!(t.records().is_empty());
    clock.advance_completed_frame(0.03).unwrap();assert!(t.completed(&world,&streamer,p,clock));
    assert_eq!(t.records().len(),9);assert_eq!(t.at(center,&world,&streamer),Some(1));assert_eq!(t.at(distant,&world,&streamer),Some(0));
    assert_eq!(t.at(cached,&world,&streamer),None);
    assert!(EngineOccupation::new(clock).is_none());
    clock.advance_completed_frame(0.05).unwrap();clock.set_daylight(false);assert!(t.completed(&world,&streamer,p,clock));
    assert_eq!(t.at(center,&world,&streamer),Some(2));
    let records=t.records();
    for _ in 0..3{clock.advance_completed_frame(0.05).unwrap();}
    assert!(!t.completed(&world,&streamer,p,clock));assert_eq!(t.records(),records);
    assert_eq!(world.chunk_count(),12);
    println!("SLIME_ENGINE_CENSUS_OK resident=12 active=11 eligible=10 global=3 local=2 neutral_monster=2 persistent_excluded=1 cached_excluded=1 unknown_refused=1 occupation=9 edge_strict=1 gap_refused=1 no_load=1 no_scheduler=1");
}

#[cfg(all(test,feature="qa-slime-census-native"))]
#[test]
fn slime_native_positive_source_real_spawner(){
    use crate::{block::STONE,chunk::Chunk,math::Vec3,mobs::{MobKind,Spawner},streaming::{ChunkStreamer,StreamConfig}};
    let mut world=World::new(77);let center=ChunkPos::new(0,0);
    // Real resident flat floor for every possible legacy 18..36 ring draw.
    for z in -3..=3{for x in -3..=3{
        let cp=ChunkPos::new(x,z);let mut chunk=Chunk::new(cp);
        for zz in 0..16{for xx in 0..16{chunk.set(xx,100,zz,STONE);}}
        world.insert_chunk(chunk);
    }}
    let mut streamer=ChunkStreamer::new(StreamConfig::default());streamer.prime(&mut world,center,3);
    let player=Vec3::new(8.5,101.,8.5);let eligible=engine_eligible(&world,&streamer,player).unwrap();
    assert_eq!(eligible.count(),49);
    let mut spawner=Spawner::new(917);let mut natural=Vec::new();
    for _ in 0..100{
        if let Some(m)=spawner.tick_difficulty_passivos(&world,&natural,player,-1.,2.,5,false){
            assert!(matches!(m.kind,MobKind::Zombie|MobKind::Skeleton|MobKind::Spider|MobKind::Creeper|MobKind::Enderman));
            assert_eq!(m.native_census_persistence(),Persistence::No);natural.push(m);
        }
        if natural.len()==5{break;}
    }
    assert_eq!(natural.len(),5);
    assert_eq!(native_mob_counts(&world,&streamer,&eligible,&natural),Some(Counts{global:5,local:5}));
    let mut unrelated=Mob::new(natural[0].kind,player,987);unrelated.id=987;
    assert_eq!(unrelated.native_census_persistence(),Persistence::Unknown);
    natural.push(unrelated);assert!(native_mob_counts(&world,&streamer,&eligible,&natural).is_none());natural.pop();
    // A changed carrier kind or retained state cannot inherit a false receipt.
    let mut changed=natural[0];changed.id=989;changed.kind=MobKind::Witch;
    natural.push(changed);assert!(native_mob_counts(&world,&streamer,&eligible,&natural).is_none());natural.pop();
    let mut retained=natural[0];retained.id=991;retained.farm_kept=true;
    natural.push(retained);assert!(native_mob_counts(&world,&streamer,&eligible,&natural).is_none());natural.pop();
    // Inactive unknown body does not corrupt the active census.
    let cache=ChunkPos::new(7,7);world.insert_chunk(Chunk::new(cache));unrelated.pos=Vec3::new(120.,101.,120.);
    natural.push(unrelated);assert_eq!(native_mob_counts(&world,&streamer,&eligible,&natural),Some(Counts{global:5,local:5}));
    // Mansion post is positively attached by its actual restore path, not an ID rule;
    // verify the persistence classification separately, without a fake active post.
    assert_eq!(Mob::new(MobKind::Vindicator,player,997).native_census_persistence(),Persistence::Unknown);
    println!("SLIME_NATIVE_PROVENANCE_OK actual_natural=5 unknown_refused=1 changed_refused=1 farm_refused=1 cached_refused=1 no_external_claim=1");
}
