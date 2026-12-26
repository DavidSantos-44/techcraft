//! Actual generated Jungle natural-selection slice, shared creature
//! admission rather than a parrot-specific count. Java factual source
//! gates: 51998664987 cadence/cap, 52000311395 categories and WORLD_SURFACE.
//! Unresolved persistence is INCLUDED in the conservative upper census.
//! No production activation, no invented claim of a Java RNG stream or
//! exact engine simulation-ticket manager.
use crate::{armadillo_natural::SharedOrigin,biome::{self,Biome},chunk::{ChunkPos,WORLD_HEIGHT},
    dimension::Dimension,math::{Aabb,IVec3,Vec3},mobs::{Mob,MobKind},
    parrot_contract::Habitat,slime_population::{self as pop,Counts,Eligibility,Population,Persistence},
    slime_spawn::{NaturalDraws,SchedulerRandom},streaming::ChunkStreamer,vehicle,world::World,horse::HorseRecord};
pub(crate) const LIMIT:u16=10;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Census{pub lower:Counts,pub upper:Counts,pub unresolved:u32}
fn category(kind:MobKind)->Option<bool>{
    use MobKind::*;
    Some(match kind{
        Pig|Sheep|Rabbit|Cow|Chicken|MooshroomRed|MooshroomBrown|Wolf|Armadillo|Strider|Cat|Camel|Sniffer|Allay|Goat|Turtle|Fox|PolarBear|Panda|Parrot=>true,
        Villager|Golem|Zombie|PigZombie|Enderman|Blaze|Spider|Ghast|WitherSkeleton|Skeleton|Creeper|Squid|GlowSquid|Witch|Slime|MagmaCube|Husk|CaveSpider|Stray|Piglin|PiglinBrute|Hoglin|Zoglin|Guardian|ElderGuardian|Pillager|Evoker|Vindicator|Vex|Drowned|ZombieVillager|Bogged|Axolotl|Dolphin|Ravager=>false,
        Creaking=>return None,
        #[cfg(feature="qa-ocelot-body")] Ocelot=>true, // actual CREATURE body category, not its biome list
        #[cfg(feature="qa-bat-native")] Bat=>false,
        #[cfg(feature="qa-endermite-native")] Endermite=>false,
    })
}
fn count_one(c:&mut Census,w:&World,s:&ChunkStreamer,e:&Eligibility,p:Vec3,health:f32,source:Persistence)->Option<()>{
    if !health.is_finite()||!vehicle::finite(p){return None;}
    if health<=0.{return Some(());}
    let at=p.block_pos();let cp=ChunkPos::from_world(at.x,at.z);
    if !s.is_active(cp){return Some(());}
    if w.chunk(cp).is_none(){return None;}
    if source==Persistence::Yes{return Some(());}
    c.upper.global=c.upper.global.checked_add(1)?;
    if e.contains(cp){c.upper.local=c.upper.local.checked_add(1)?;}
    if source==Persistence::No{
        c.lower.global=c.lower.global.checked_add(1)?;
        if e.contains(cp){c.lower.local=c.lower.local.checked_add(1)?;}
    }else{c.unresolved=c.unresolved.checked_add(1)?;}
    Some(())
}
pub(crate) fn actual_census(w:&World,s:&ChunkStreamer,e:&Eligibility,mobs:&[Mob],horses:&[HorseRecord],
    mut source:impl FnMut(&Mob)->Persistence)->Option<Census>{
    let mut c=Census{lower:Counts{global:0,local:0},upper:Counts{global:0,local:0},unresolved:0};
    let mut ids=std::collections::HashSet::new();
    for m in mobs{
        if !m.health.is_finite()||!vehicle::finite(m.pos)||!ids.insert(m.id){return None;}
        if m.health<=0.||!s.is_active(ChunkPos::from_world(m.pos.block_pos().x,m.pos.block_pos().z)){continue;}
        if category(m.kind)?{count_one(&mut c,w,s,e,m.pos,m.health,source(m))?;}
    }
    // Existing separate real carriers: all unresolved persistence counts
    // toward the conservative upper cap, rather than disappearing.
    let mut horse_ids=std::collections::HashSet::new();
    for h in horses{
        if !horse_ids.insert(h.id){return None;}count_one(&mut c,w,s,e,h.pos,h.health,Persistence::Unknown)?;
    }
    let mut bee_ids=std::collections::HashSet::new();
    for b in &w.bees.bees{
        if !bee_ids.insert(b.id)||!b.health.is_finite()||!vehicle::finite(b.pos){return None;}
        // Inside a hive is stored occupant data, not a live entity.
        if b.phase!=crate::bee::Phase::Inside{count_one(&mut c,w,s,e,b.pos,b.health,Persistence::Unknown)?;}
    }
    #[cfg(feature="qa-aldeia")]
    {
        for l in &w.aldeia.lhamas{count_one(&mut c,w,s,e,l.pos,l.vida,Persistence::Unknown)?;}
        if let Some(v)=&w.aldeia.visita{count_one(&mut c,w,s,e,v.pos,v.restante.max(0.),Persistence::Unknown)?;}
    }
    Some(c)
}
fn sample(w:&World,cp:ChunkPos,rng:&mut impl NaturalDraws)->Option<IVec3>{
    let chunk=w.chunk(cp)?;let lx=rng.bounded(16)? as i32;let lz=rng.bounded(16)? as i32;
    if lx>=16||lz>=16{return None;}
    #[cfg(feature="qa-slime-height-summary")] let top=chunk.world_surface_non_air(lx,lz);
    #[cfg(not(feature="qa-slime-height-summary"))] let top=(0..WORLD_HEIGHT).rev().find(|&y|!chunk.get(lx,y,lz).is_air()).unwrap_or(-1);
    let y=rng.bounded((top+2)as u32)? as i32;if y>top+1{return None;}
    let(x,z)=cp.origin();Some(IVec3::new(x+lx,y,z+lz))
}
fn walk(at:IVec3,rng:&mut impl NaturalDraws)->Option<IVec3>{
    let dx=rng.bounded(6)? as i32-rng.bounded(6)? as i32;let dz=rng.bounded(6)? as i32-rng.bounded(6)? as i32;
    if dx.abs()>5||dz.abs()>5{return None;}Some(at+IVec3::new(dx,0,dz))
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Receipt{pub sampled:u16,pub groups:u16,pub other:u16,pub admitted:u16,pub cap:u32,pub before:u32,pub unresolved:u32}
/// One due event. Caller must use CreatureCadence to prevent replay.
/// Selected Jungle only, no fallback from another weighted creature
/// and no bamboo-jungle classification invented for the existing engine.
pub(crate) fn due_sweep(w:&World,s:&ChunkStreamer,player:Vec3,spawn:IVec3,sky:u8,tick:u64,
    mobs:&mut Vec<Mob>,horses:&[HorseRecord],extra:&[Aabb],source:impl FnMut(&Mob)->Persistence)->Option<Receipt>{
    if w.dimension!=Dimension::Overworld||tick==0||tick%400!=0||sky>15||!vehicle::finite(player){return None;}
    let eligible=pop::engine_eligible(w,s,player)?;
    let census=actual_census(w,s,&eligible,mobs,horses,source)?;
    let mut population=Population::new(eligible.clone(),LIMIT,census.upper.global,census.upper.local)?;
    let mut receipt=Receipt{cap:population.cap(),before:census.upper.global,unresolved:census.unresolved,..Default::default()};
    for cp in eligible.chunks(){
        let (global,local)=population.counts();if global>=population.cap()||local>=u32::from(LIMIT){break;}
        let mut rng=SchedulerRandom::for_chunk(w.seed^0x7c463ab9,tick,cp);
        receipt.sampled=receipt.sampled.saturating_add(1);
        let Some(start)=sample(w,cp,&mut rng)else{continue;};
        if start.y<1||start.y>=WORLD_HEIGHT{continue;}
        let b=w.get_block(start);let def=w.registry.get(b);if def.solid&&def.opaque&&crate::block::is_full_cube(b){continue;}
        let Some(mut permit)=population.begin(cp,4)else{continue;};
        let origin=SharedOrigin{player,spawn,origin:cp};
        let mut successes=0usize;
        for group in 0..3u64{
            if successes>=4{break;}
            let Some(unit)=rng.unit()else{break;};let mut attempts=(unit*4.).ceil()as usize;
            let mut at=start;let mut chosen=None;let mut i=0usize;
            while i<attempts&&successes<4{
                let Some(next)=walk(at,&mut rng)else{break;};at=next;i+=1;
                let dst=ChunkPos::from_world(at.x,at.z);
                if !eligible.contains(dst)||!w.is_resident(at)||!origin.admits(at,|p|eligible.contains(p)){continue;}
                let jungle=biome::biome_at(w.seed,at.x,at.z)==Biome::Jungle;
                if chosen.is_none(){
                    if !jungle{break;}
                    let Some(pick)=rng.bounded(Habitat::Jungle.weights().0)else{break;};
                    receipt.groups=receipt.groups.saturating_add(1);
                    let Some(n)=Habitat::Jungle.group_for_pick(pick,|n|rng.bounded(n))else{receipt.other=receipt.other.saturating_add(1);break;};
                    chosen=Some(pick);attempts=n as usize;
                }
                if !jungle{continue;}
                let id=(w.seed^tick.rotate_left(13)^(at.x as u64).rotate_left(17)^(at.z as u64).rotate_left(39)^(group<<32)^i as u64)
                    .wrapping_mul(0xbf58476d1ce4e5b9)&!(1u64<<63)|1;
                if permit.try_parrot(w,mobs,at,sky,id,chosen.unwrap(),origin,extra,|n|rng.bounded(n)){
                    successes+=1;receipt.admitted=receipt.admitted.saturating_add(1);
                }
            }
        }
    }
    Some(receipt)
}
#[cfg(test)]
#[test]
fn parrot_natural_shared_real_census_and_generated_group(){
    use crate::native_world_clock::Clock;
    let seed=73;
    let cp=(-64..=64).find_map(|z|(-64..=64).find_map(|x|{let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();
        (biome::biome_at(seed,bx+8,bz+8)==Biome::Jungle).then_some(p)})).expect("generated Jungle");
    let(x,z)=cp.origin();let mut w=World::new(seed);
    let mut s=ChunkStreamer::new(crate::streaming::StreamConfig{radius:3,unload_margin:0,load_budget:2});
    s.prime(&mut w,cp,3);
    // The generated Jungle target itself must be outside the player's
    // 24-block exclusion radius. The first Jungle found may border an
    // entirely different biome; stand in its actual neighbouring chunk.
    let py=w.surface_height(x+40,z+8)+1;let player=Vec3::new(x as f32+40.5,py as f32,z as f32+8.5);
    let shared=IVec3::new(x+512,py,z+512);let eligible=pop::engine_eligible(&w,&s,player).unwrap();
    assert_eq!(eligible.count(),49);assert_eq!(pop::scaled_cap(LIMIT,49),Some(1));
    let mut mobs=vec![Mob::new(MobKind::Cow,player+Vec3::new(2.,0.,0.),455)];
    let c=actual_census(&w,&s,&eligible,&mobs,&[],|_|Persistence::Unknown).unwrap();
    assert_eq!(c.upper,Counts{global:1,local:1});assert_eq!(c.lower,Counts{global:0,local:0});assert_eq!(c.unresolved,1);
    let denied=due_sweep(&w,&s,player,shared,0,400,&mut mobs,&[],&[],|_|Persistence::Unknown).unwrap();
    assert_eq!((denied.sampled,denied.admitted),(0,0));assert_eq!(mobs.len(),1);
    // Actual separate horse carrier counts as another creature, not Mob ID.
    let horse=HorseRecord{id:1,pos:player,yaw:0.,temper:0,tamed:false,saddled:false,health:12.,armor:None};
    assert_eq!(actual_census(&w,&s,&eligible,&[],&[horse],|_|Persistence::Unknown).unwrap().upper.global,1);
    mobs.clear();let chunks=w.chunk_count();
    let empty=actual_census(&w,&s,&eligible,&mobs,&[],|_|Persistence::Unknown).unwrap();
    let mut sampled=0u64;let mut groups=0u64;let mut other=0u64;
    let mut sites=0u32;
    for xx in x..x+16{for zz in z..z+16{let at=IVec3::new(xx,w.surface_height(xx,zz)+1,zz);
        if crate::parrot_contract::spawn_site::natural_site(&w,at,0,|_|true).is_some(){sites+=1;}
    }}
    let mut found=None;
    for n in 1..=1200u64{
        let t=n*400;
        let r=due_sweep(&w,&s,player,shared,0,t,&mut mobs,&[],&[],|_|Persistence::Unknown).unwrap();
        sampled+=u64::from(r.sampled);groups+=u64::from(r.groups);other+=u64::from(r.other);
        if r.admitted>0{found=Some((t,r));break;}
    }
    println!("PARROT_NATURAL_FIXTURE cp={cp:?} sites={sites} upper={} eligible={} sampled={sampled} groups={groups} other={other}",empty.upper.global,eligible.count());
    let (t,r)=found.expect("actual generated Jungle due event");
    assert_eq!(mobs.len(),usize::from(r.admitted));assert!(mobs.iter().all(|m|m.kind==MobKind::Parrot));
    assert!(r.admitted<=4);assert_eq!(w.chunk_count(),chunks);
    assert!(due_sweep(&w,&s,player,shared,0,t+1,&mut mobs,&[],&[],|_|Persistence::Unknown).is_none());
    let mut clock=Clock::from_parts(6000,t-1,0,false).unwrap();let mut cadence=crate::armadillo_natural::CreatureCadence::cold(clock);
    clock.advance_completed_frame(0.1).unwrap();assert_eq!(cadence.complete(t-1,clock),Some(Some(t)));assert_eq!(cadence.complete(t-1,clock),None);
    let next=due_sweep(&w,&s,player,shared,0,t+400,&mut mobs,&[],&[],|_|Persistence::Unknown).unwrap();assert_eq!(next.sampled,0);
    println!("PARROT_NATURAL_SCHEDULER_OK actual_jungle=1 due={t} native_bodies={} shared_cap=1 cow_blocks=1 horse_blocks=1 no_load=1 next_due_refused=1 cold_clock_gate=1 conservative_census=1",r.admitted);
}
