//! Selected natural donkey site and group facts. Only native Plains and
//! Savanna are represented; meadow and biome variants are not guessed.
use crate::{biome::{self,Biome},block,chunk::{ChunkPos,WORLD_HEIGHT},dimension::Dimension,math::{IVec3,Vec3},horse_breeding::{self as n,Attributes,Life,Phenotype,Record},slime_spawn::NaturalDraws,vehicle,world::World};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Habitat{Plains,Savanna}
impl Habitat{
    pub(crate) fn mapped(b:Biome)->Option<Self>{match b{Biome::Plains=>Some(Self::Plains),Biome::Savanna=>Some(Self::Savanna),_=>None}}
    pub(crate) fn weights(self)->(u32,u32,u32,u8,u8){match self{Self::Plains=>(46,45,46,1,3),Self::Savanna=>(52,41,42,1,1)}}
    pub(crate) fn select(self,pick:u32,draw:&mut impl NaturalDraws)->Option<Group>{
        let(total,lo,hi,min,max)=self.weights();if pick>=total||pick<lo||pick>=hi{return None}
        let bound=u32::from(max-min+1);let n=draw.bounded(bound)?;if n>=bound{return None}
        Some(Group{habitat:self,remaining:min+n as u8,admitted:0})
    }
}
pub(crate) struct Group{pub habitat:Habitat,remaining:u8,admitted:u8}
impl Group{
    pub(crate) fn left(&self)->u8{self.remaining}
    pub(crate) fn next(&self,id:u32,draw:&mut impl NaturalDraws)->Option<Record>{
        if id==0||self.remaining==0{return None}
        let a=draw.bounded(8)?;let b=draw.bounded(9)?;if a>=8||b>=9{return None}
        let health=f64::from(15+a+b);
        let baby=if self.admitted==0{false}else{let x=draw.unit()?;if !x.is_finite()||!(0.0..1.0).contains(&x){return None}x<=0.2_f32};
        Some(Record{id,life:if baby{Life::baby()}else{Life::default()},phenotype:Phenotype{color:0,markings:0},
            attributes:Attributes{health,jump_strength:0.5,movement_speed:0.17499999701976776}})
    }
    pub(crate) fn committed(&mut self){self.remaining-=1;self.admitted+=1;}
}
pub(crate) fn site(w:&World,at:IVec3,sky_darken:u8,habitat:Habitat,mut active:impl FnMut(IVec3)->bool)->Option<Vec3>{
    if w.dimension!=Dimension::Overworld||sky_darken>15||at.y<=0||at.y>=WORLD_HEIGHT-1||Habitat::mapped(biome::biome_at(w.seed,at.x,at.z))!=Some(habitat){return None}
    let below=at+IVec3::new(0,-1,0);
    if !w.is_resident(at)||!w.is_resident(below)||!active(at)||!active(below)||w.get_block(below)!=block::GRASS||w.get_block(at)!=block::AIR{return None}
    let(sky,local)=w.get_light(at);if sky.saturating_sub(sky_darken).max(local)<=8{return None}
    let p=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    if vehicle::blocked(w,vehicle::body(p,1.396484375_f32*0.5,1.5),true){return None}
    Some(p)
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{armadillo_natural::SharedOrigin,horse::HorseFleet,mobs::{Mob,MobKind},slime_population::{self,Population,Persistence},streaming::ChunkStreamer};
    struct Draw{values:std::collections::VecDeque<u32>,floats:std::collections::VecDeque<f32>}
    impl NaturalDraws for Draw{fn bounded(&mut self,b:u32)->Option<u32>{let v=self.values.pop_front()?;assert!(v<b);Some(v)}fn unit(&mut self)->Option<f32>{self.floats.pop_front()}}
    #[test]
    fn donkey_source_weight_and_group_reference(){
        for h in [Habitat::Plains,Habitat::Savanna]{
            let(total,lo,hi,min,max)=h.weights();
            for pick in 0..total{let mut d=Draw{values:[u32::from(max-min)].into(),floats:[].into()};let g=h.select(pick,&mut d);assert_eq!(g.is_some(),pick>=lo&&pick<hi);if let Some(g)=g{assert_eq!(g.left(),max);}}
        }
        let mut d=Draw{values:[2,0,0,7,8,7,8].into(),floats:[0.2_f32,0.20000002_f32].into()};
        let mut g=Habitat::Plains.select(45,&mut d).unwrap();
        let a=g.next(1,&mut d).unwrap();g.committed();assert_eq!(a.attributes.health,15.);assert_eq!(a.life,Life::default());
        let b=g.next(2,&mut d).unwrap();g.committed();assert_eq!(b.attributes.health,30.);assert_eq!(b.life,Life::baby());
        let c=g.next(3,&mut d).unwrap();g.committed();assert_eq!(c.life,Life::default());assert_eq!(g.left(),0);assert!(d.values.is_empty()&&d.floats.is_empty());
        println!("DONKEY_GROUP_SOURCE_OK plains46=1 savanna52=1 group1_3=1 first_adult=1 baby_threshold_point2=1 native_attributes=1");
    }
    #[test]
    fn donkey_actual_generated_site_shared_creature_cap_and_native_body(){
        let seed=7;
        let cp=(-40..=40).find_map(|z|(-40..=40).find_map(|x|{let cp=ChunkPos::new(x,z);let(bx,bz)=cp.origin();(biome::biome_at(seed,bx+8,bz+8)==Biome::Plains).then_some(cp)})).unwrap();
        let (x,z)=cp.origin();let mut w=World::new(seed);let mut stream=ChunkStreamer::new(crate::streaming::StreamConfig{radius:3,unload_margin:0,load_budget:2});
        stream.prime(&mut w,cp,3);w.relight_area(cp);
        let at=(0..16).find_map(|dx|(0..16).find_map(|dz|{let y=w.surface_height(x+dx,z+dz)+1;let p=IVec3::new(x+dx,y,z+dz);site(&w,p,0,Habitat::Plains,|_|true).map(|_|p)})).expect("actual generated grass and light");
        let player=Vec3::new(x as f32+40.5,(w.surface_height(x+40,z+8)+1)as f32,z as f32+8.5);
        let spawn=IVec3::new(x+512,at.y,z+512);let origin=SharedOrigin{player,spawn,origin:cp};
        let e=slime_population::engine_eligible(&w,&stream,player).unwrap();assert_eq!(e.count(),49);assert!(origin.admits(at,|p|e.contains(p)));
        let mobs=[Mob::new(MobKind::Cow,player,729)];
        let c=crate::parrot_natural::actual_census(&w,&stream,&e,&mobs,&[],|_|Persistence::Unknown).unwrap();assert_eq!(c.upper.global,1);
        let mut denied=Population::new(e.clone(),10,c.upper.global,c.upper.local).unwrap();assert!(denied.begin(cp,1).is_none());
        let mut pop=Population::new(e.clone(),10,0,0).unwrap();let mut permit=pop.begin(cp,1).unwrap();let mut fleet=HorseFleet::new(seed);
        let mut d=Draw{values:[0,0,0].into(),floats:[].into()};let mut group=Habitat::Plains.select(45,&mut d).unwrap();
        assert!(!permit.try_donkey(&w,&[],&mut fleet,at,15,41,origin,&[],&mut group,&mut d));
        assert_eq!(group.left(),1);assert!(fleet.records().is_empty());
        assert!(permit.try_donkey(&w,&[],&mut fleet,at,0,41,origin,&[],&mut group,&mut d));
        assert_eq!(fleet.records().len(),1);assert_eq!(fleet.equine(41).unwrap().species(),crate::equine_cargo::Species::Donkey);
        assert_eq!(fleet.native_record(41).unwrap().life,Life::default());assert_eq!(group.left(),0);
        drop(permit);assert_eq!(pop.counts(),(1,1));assert!(pop.begin(cp,1).is_none());
        assert_eq!(crate::parrot_natural::actual_census(&w,&stream,&e,&[],fleet.records(),|_|Persistence::Unknown).unwrap().upper.global,1);
        println!("DONKEY_GENERATED_SITE_OK actual_grass=1 source_creature_cap=1 existing_horse_fleet=1 darkness_refused=1 no_duplicate=1");
    }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Receipt{pub sampled:u16,pub groups:u16,pub other:u16,pub selected_sites:u16,pub admitted:u16,pub cap:u32,pub before:u32,pub after:u32,pub unresolved:u32}
fn sample(w:&World,cp:ChunkPos,rng:&mut impl NaturalDraws)->Option<IVec3>{
    let chunk=w.chunk(cp)?;let lx=rng.bounded(16)? as i32;let lz=rng.bounded(16)? as i32;
    if lx>=16||lz>=16{return None}
    let top=chunk.world_surface_non_air(lx,lz);
    let y=rng.bounded((top+2)as u32)?as i32;if y>top+1{return None}
    let(x,z)=cp.origin();Some(IVec3::new(x+lx,y,z+lz))
}
fn walk(at:IVec3,rng:&mut impl NaturalDraws)->Option<IVec3>{
    let dx=rng.bounded(6)?as i32-rng.bounded(6)?as i32;let dz=rng.bounded(6)?as i32-rng.bounded(6)?as i32;
    if dx.abs()>5||dz.abs()>5{return None}Some(at+IVec3::new(dx,0,dz))
}
/// One source due tick and actual native HorseFleet carrier. Caller owns
/// completed CreatureCadence; no activation in the ordinary scheduler.
pub(crate) fn due_sweep(w:&World,s:&crate::streaming::ChunkStreamer,player:Vec3,spawn:IVec3,sky:u8,tick:u64,
    mobs:&[crate::mobs::Mob],fleet:&mut crate::horse::HorseFleet,extra:&[crate::math::Aabb],source:impl FnMut(&crate::mobs::Mob)->crate::slime_population::Persistence)->Option<Receipt>{
    use crate::{slime_population::{self as pop,Population},armadillo_natural::SharedOrigin,slime_spawn::SchedulerRandom};
    if w.dimension!=Dimension::Overworld||tick==0||tick%400!=0||sky>15||!vehicle::finite(player){return None}
    let eligible=pop::engine_eligible(w,s,player)?;
    let census=crate::parrot_natural::actual_census(w,s,&eligible,mobs,fleet.records(),source)?;
    let mut population=Population::new(eligible.clone(),10,census.upper.global,census.upper.local)?;
    let mut receipt=Receipt{cap:population.cap(),before:census.upper.global,after:census.upper.global,unresolved:census.unresolved,..Default::default()};
    for cp in eligible.chunks(){
        let(global,local)=population.counts();if global>=population.cap()||local>=10{break}
        let mut rng=SchedulerRandom::for_chunk(w.seed^0x6dd09a13,tick,cp);
        receipt.sampled=receipt.sampled.saturating_add(1);
        let Some(start)=sample(w,cp,&mut rng)else{continue};
        if start.y<1||start.y>=WORLD_HEIGHT{continue}
        let b=w.get_block(start);let def=w.registry.get(b);if def.solid&&def.opaque&&crate::block::is_full_cube(b){continue}
        let Some(mut permit)=population.begin(cp,4)else{continue};
        let origin=SharedOrigin{player,spawn,origin:cp};let mut successes=0usize;
        for pack in 0..3u64{
            if successes>=4{break}
            let Some(unit)=rng.unit()else{break};let mut attempts=(unit*4.).ceil()as usize;
            let mut at=start;let mut group=None;let mut i=0;
            while i<attempts&&successes<4{
                let Some(next)=walk(at,&mut rng)else{break};at=next;i+=1;
                let dest=ChunkPos::from_world(at.x,at.z);
                if !eligible.contains(dest)||!w.is_resident(at)||!origin.admits(at,|p|eligible.contains(p)){continue}
                let habitat=Habitat::mapped(biome::biome_at(w.seed,at.x,at.z));
                if group.is_none(){
                    let Some(h)=habitat else{break};let Some(pick)=rng.bounded(h.weights().0)else{break};
                    receipt.groups=receipt.groups.saturating_add(1);
                    let Some(selected)=h.select(pick,&mut rng)else{receipt.other=receipt.other.saturating_add(1);break};
                    attempts=usize::from(selected.left());group=Some(selected);
                }
                let Some(selected)=group.as_mut()else{break};
                if selected.left()==0{break}
                if habitat!=Some(selected.habitat){continue}
                if site(w,at,sky,selected.habitat,|p|eligible.contains(ChunkPos::from_world(p.x,p.z))).is_some(){receipt.selected_sites=receipt.selected_sites.saturating_add(1);}
                let id=((w.seed^tick.rotate_left(13)^(at.x as u64).rotate_left(17)^(at.z as u64).rotate_left(39)^(pack<<32)^i as u64)
                    .wrapping_mul(0x9e3779b97f4a7c15)as u32).max(1);
                if permit.try_donkey(w,mobs,fleet,at,sky,id,origin,extra,selected,&mut rng){
                    successes+=1;receipt.admitted=receipt.admitted.saturating_add(1)
                }
            }
        }
    }
    receipt.after=population.counts().0;Some(receipt)
}
#[cfg(test)]
#[test]
fn donkey_natural_due_actual_generated_shared_census_and_no_replay(){
    use crate::{horse::HorseFleet,streaming::ChunkStreamer,slime_population::Persistence,native_world_clock::Clock};
    let seed=7;
    // Choose a genuinely generated interior Plains rather than the first
    // border cell. This is fixture selection, not reroll in the scheduler.
    let cp=(-40..=40).flat_map(|z|(-40..=40).map(move|x|ChunkPos::new(x,z)))
        .filter(|p|{let(x,z)=p.origin();biome::biome_at(seed,x+8,z+8)==Biome::Plains})
        .max_by_key(|p|{let(x,z)=p.origin();[-32,0,32].into_iter().flat_map(|dz|[-32,0,32].into_iter().map(move|dx|(dx,dz)))
            .filter(|(dx,dz)|biome::biome_at(seed,x+8+dx,z+8+dz)==Biome::Plains).count()}).unwrap();
    let(x,z)=cp.origin();let mut w=World::new(seed);let mut s=ChunkStreamer::new(crate::streaming::StreamConfig{radius:3,unload_margin:0,load_budget:2});s.prime(&mut w,cp,3);
    w.relight_area(cp);
    let py=w.surface_height(x+40,z+8)+1;let player=Vec3::new(x as f32+40.5,py as f32,z as f32+8.5);let spawn=IVec3::new(x+512,py,z+512);
    let mut fleet=HorseFleet::new(seed);let chunks=w.chunk_count();
    let cow=[crate::mobs::Mob::new(crate::mobs::MobKind::Cow,player,729)];
    let denied=due_sweep(&w,&s,player,spawn,0,400,&cow,&mut fleet,&[],|_|Persistence::Unknown).unwrap();assert_eq!((denied.sampled,denied.admitted),(0,0));
    let mut found=None;let mut sampled=0u64;let mut others=0u64;let mut selected=0u64;let mut sites=0u64;
    for n in 1..=12000u64{
        let t=n*400;let r=due_sweep(&w,&s,player,spawn,0,t,&[],&mut fleet,&[],|_|Persistence::Unknown).unwrap();
        sampled+=u64::from(r.sampled);others+=u64::from(r.other);selected+=u64::from(r.groups-r.other);sites+=u64::from(r.selected_sites);
        if r.admitted>0{found=Some((t,r));break}
    }
    println!("DONKEY_NATURAL_FIXTURE cp={cp:?} sampled={sampled} other={others} selected={selected} valid_sites={sites}");
    let(t,r)=found.expect("actual generated Plains donor event");
    assert_eq!(fleet.records().len(),usize::from(r.admitted));assert_eq!(r.after,u32::from(r.admitted));assert!(r.admitted<=4);assert_eq!(w.chunk_count(),chunks);
    assert!(fleet.records().iter().all(|b|fleet.equine(b.id).is_some_and(|v|v.species()==crate::equine_cargo::Species::Donkey)));
    assert!(due_sweep(&w,&s,player,spawn,0,t+1,&[],&mut fleet,&[],|_|Persistence::Unknown).is_none());
    let next=due_sweep(&w,&s,player,spawn,0,t+400,&[],&mut fleet,&[],|_|Persistence::Unknown).unwrap();assert_eq!(next.sampled,0);
    let mut clock=Clock::from_parts(6000,t-1,0,false).unwrap();let mut cadence=crate::armadillo_natural::CreatureCadence::cold(clock);
    clock.advance_completed_frame(0.1).unwrap();assert_eq!(cadence.complete(t-1,clock),Some(Some(t)));assert_eq!(cadence.complete(t-1,clock),None);
    println!("DONKEY_NATURAL_DUE_OK actual_plains=1 due={t} native_bodies={} shared_cap=1 cow_refused=1 horse_refused_next=1 no_load=1 cadence_no_replay=1",r.admitted);
}
