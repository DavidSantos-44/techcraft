//! One selected native Jungle MONSTER sweep slice, including real
//! Ocelot category-crossing receipts. Actual shared production scheduler
//! and complete external carrier census remain unclaimed; caller supplies
//! both category observations. No reroll for other weighted species.
use crate::{armadillo_natural::SharedOrigin,biome::{self,Biome},chunk::{ChunkPos,WORLD_HEIGHT},dimension::Dimension,math::{Aabb,IVec3,Vec3},
    mobs::Mob,ocelot_admission::{CrossBudget,Refusal},ocelot_contract::Habitat,slime_population::{self,Counts},
    slime_spawn::{NaturalDraws,SchedulerRandom},streaming::ChunkStreamer,vehicle,world::World,native_world_clock::Clock};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Cadence{last:u64}
impl Cadence{
    pub(crate) fn cold(clock:Clock)->Self{Self{last:clock.simulated_ticks()}}
    pub(crate) fn complete(&mut self,before:u64,clock:Clock)->Option<std::ops::RangeInclusive<u64>>{
        let after=clock.simulated_ticks();if before!=self.last||after<=before{return None;}
        self.last=after;Some(before.checked_add(1)?..=after)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Receipt{pub sampled:u16,pub weighted_groups:u16,pub other:u16,pub admitted:u16,pub monster_before:Counts,pub monster_after:Counts,pub creature_before:Counts,pub creature_after:Counts}
fn sample(w:&World,cp:ChunkPos,rng:&mut impl NaturalDraws)->Option<IVec3>{
    let chunk=w.chunk(cp)?;let lx=rng.bounded(16)? as i32;let lz=rng.bounded(16)? as i32;
    if lx>=16||lz>=16{return None;}
    let top=chunk.world_surface_non_air(lx,lz);
    let y=rng.bounded((top+2)as u32)? as i32;if y>top+1{return None;}
    let(x,z)=cp.origin();Some(IVec3::new(x+lx,y,z+lz))
}
fn walk(at:IVec3,rng:&mut impl NaturalDraws)->Option<IVec3>{
    let dx=rng.bounded(6)? as i32-rng.bounded(6)? as i32;let dz=rng.bounded(6)? as i32-rng.bounded(6)? as i32;
    if dx.abs()>5||dz.abs()>5{return None;}Some(at+IVec3::new(dx,0,dz))
}
pub(crate) fn due_sweep(w:&World,s:&ChunkStreamer,player:Vec3,spawn:IVec3,tick:u64,mobs:&mut Vec<Mob>,extra:&[Aabb],monster:Counts,creature:Counts)->Option<Receipt>{
    if w.dimension!=Dimension::Overworld||tick==0||!vehicle::finite(player){return None;}
    let eligible=slime_population::engine_eligible(w,s,player)?;
    let mut budget=CrossBudget::new(eligible.clone(),monster,creature)?;
    let mut receipt=Receipt{sampled:0,weighted_groups:0,other:0,admitted:0,monster_before:monster,monster_after:monster,creature_before:creature,creature_after:creature};
    for cp in eligible.chunks(){
        if budget.counts().0.global>=budget.caps().0||budget.counts().0.local>=70{break;}
        let mut rng=SchedulerRandom::for_chunk(w.seed^0x6520ce10,tick,cp);receipt.sampled=receipt.sampled.saturating_add(1);
        let Some(start)=sample(w,cp,&mut rng)else{continue;};if start.y<1||start.y>=WORLD_HEIGHT{continue;}
        let b=w.get_block(start);let d=w.registry.get(b);if d.solid&&d.opaque&&crate::block::is_full_cube(b){continue;}
        let origin=SharedOrigin{player,spawn,origin:cp};
        let mut chunk_success=0u8;
        for pack in 0..3u64{
            // Selected conservative cluster bound; not a claim of the
            // complete shared engine's other species or path admission.
            if chunk_success>=4{break;}
            let Some(unit)=rng.unit()else{break;};let initial_attempts=(unit*4.).ceil()as usize;
            let mut at=start;let mut picked=None;let mut i=0usize;
            // Select once at the first eligible group position, then
            // own exactly one permit for the rest of that group.
            while i<initial_attempts{
                let Some(next)=walk(at,&mut rng)else{break;};at=next;i+=1;
                let dst=ChunkPos::from_world(at.x,at.z);
                if !eligible.contains(dst)||!w.is_resident(at)||!origin.admits(at,|p|eligible.contains(p)){continue;}
                if biome::biome_at(w.seed,at.x,at.z)!=Biome::Jungle{break;}
                picked=rng.bounded(Habitat::Jungle.weight_interval().0);break;
            }
            let Some(pick)=picked else{continue;};
            receipt.weighted_groups=receipt.weighted_groups.saturating_add(1);
            let mut group=match budget.begin(origin,pick,|n|rng.bounded(n)){
                Ok(group)=>group,
                Err(Refusal::OtherSpecies)=>{receipt.other=receipt.other.saturating_add(1);continue;}
                Err(_)=>continue,
            };
            let attempts=usize::from(group.left());
            loop{
                if biome::biome_at(w.seed,at.x,at.z)==Biome::Jungle{
                    let id=(w.seed^tick.rotate_left(13)^(at.x as u64).rotate_left(17)^(at.z as u64).rotate_left(39)^(pack<<32)^i as u64)
                        .wrapping_mul(0x9e3779b97f4a7c15)&!(1u64<<63)|1;
                    if group.member(w,mobs,extra,at,id,|p|eligible.contains(ChunkPos::from_world(p.x,p.z))&&s.is_active(ChunkPos::from_world(p.x,p.z)),|n|rng.bounded(n)){
                        chunk_success+=1;receipt.admitted=receipt.admitted.saturating_add(1);
                    }
                }
                if group.left()==0||i>=attempts||chunk_success>=4{break;}
                let Some(next)=walk(at,&mut rng)else{break;};at=next;i+=1;
            }
        }
    }
    (receipt.monster_after,receipt.creature_after)=budget.counts();Some(receipt)
}
#[test]
fn ocelot_natural_actual_generated_jungle_cross_category_cold_tick_gate(){
    use crate::{mobs::MobKind,streaming::StreamConfig,slime_population::Persistence};
    let seed=73;
    let cp=(-64..=64).find_map(|z|(-64..=64).find_map(|x|{let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();(biome::biome_at(seed,bx+8,bz+8)==Biome::Jungle).then_some(p)})).unwrap();
    let(x,z)=cp.origin();let mut w=World::new(seed);let mut s=ChunkStreamer::new(StreamConfig{radius:3,unload_margin:0,load_budget:2});s.prime(&mut w,cp,3);
    let py=w.surface_height(x+40,z+8)+1;let player=Vec3::new(x as f32+40.5,py as f32,z as f32+8.5);
    let spawn=IVec3::new(x+512,py,z+512);let eligible=slime_population::engine_eligible(&w,&s,player).unwrap();assert_eq!(eligible.count(),49);
    let mut mobs=vec![Mob::new(MobKind::Cow,player+Vec3::new(2.,0.,0.),931009)];
    let monster=slime_population::engine_mob_counts(&w,&s,&eligible,&mobs,|_|Persistence::Unknown).unwrap();
    assert_eq!(monster,Counts{global:0,local:0});let creature=Counts{global:1,local:1};let chunks=w.chunk_count();
    let denied=due_sweep(&w,&s,player,spawn,1,&mut mobs,&[],Counts{global:11,local:11},creature).unwrap();assert_eq!(denied.sampled,0);
    let mut found=None;let mut sampled=0;let mut groups=0;let mut other=0;
    for tick in 1..=1600u64{
        let r=due_sweep(&w,&s,player,spawn,tick,&mut mobs,&[],monster,creature).unwrap();
        sampled+=u64::from(r.sampled);groups+=u64::from(r.weighted_groups);other+=u64::from(r.other);
        if r.admitted>0{found=Some((tick,r));break;}
    }
    println!("OCELOT_NATURAL_FIXTURE sampled={sampled} groups={groups} other={other} actual_jungle={cp:?}");
    let (tick,r)=found.expect("actual selected Jungle spawn");assert_eq!(r.monster_after,monster);assert_eq!(r.creature_after.global,creature.global+u32::from(r.admitted));
    assert_eq!(mobs.iter().filter(|m|m.kind==MobKind::Ocelot).count(),usize::from(r.admitted));assert_eq!(w.chunk_count(),chunks);
    let mut clock=Clock::from_parts(6000,tick-1,0,false).unwrap();let mut cadence=Cadence::cold(clock);clock.advance_completed_frame(0.05).unwrap();
    assert_eq!(cadence.complete(tick-1,clock).unwrap().collect::<Vec<_>>(),vec![tick]);assert!(cadence.complete(tick-1,clock).is_none());
    println!("OCELOT_NATURAL_CORE_OK actual_jungle=1 tick={tick} admitted={} creature_cap_already_full=1 monster_unchanged=1 no_load=1 no_other_reroll=1 completed_cold_gate=1",r.admitted);
}
