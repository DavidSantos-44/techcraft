//! Source-default single-type spawner clock, selected factual contract
//! from Java 1.21.1 source audit 52041596009. No generic legacy spawner
//! promotion: it must be bound to a known configured block and native actor
//! admission (placement/obstruction and exact class count) by the caller.
use crate::{math::{IVec3,Vec3},world::World,item::{Inventory,ItemId},survival::GameMode,spawn_egg,spawn_egg_farm,slime_spawn::{NaturalDraws,SchedulerRandom}};
pub(crate) const INITIAL:i16=20;
pub(crate) const MIN:i16=200;
pub(crate) const MAX:i16=800;
pub(crate) const COUNT:u8=4;
pub(crate) const NEARBY:usize=6;
pub(crate) const PLAYER_RANGE:f64=16.;
pub(crate) const SPAWN_RANGE:f64=4.;
pub(crate) trait Draws:NaturalDraws{fn double(&mut self)->Option<f64>;}
impl Draws for SchedulerRandom{fn double(&mut self)->Option<f64>{Some(self.next_double())}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Step{Inactive,Duplicate,Countdown,NoCandidate,Spawned(u8),Reset(u8),InvalidDraw}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Attempt{Skipped,Spawned,Reset}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Clock{pub anchor:IVec3,pub entity:ItemId,pub remaining:i16,pub last_tick:u64}
fn supported_station(id:ItemId)->bool{
    #[cfg(feature="qa-ocelot-egg-native")] if id==spawn_egg::OCELOT{return false}
    #[cfg(feature="qa-creeper-egg-direct")] if id==spawn_egg::CREEPER{return false} // direct only
    #[cfg(all(feature="qa-spawn-egg-mooshroom",not(feature="qa-mycelium-mooshroom-station")))] if id==spawn_egg::MOOSHROOM{return false}
    #[cfg(all(feature="qa-spawn-egg-polar-bear",not(feature="qa-spawn-egg-extended-stations")))] if id==spawn_egg::POLAR_BEAR{return false}
    #[cfg(all(feature="qa-spawn-egg-goat-native",not(feature="qa-spawn-egg-extended-stations")))] if id==spawn_egg::GOAT{return false}
    #[cfg(feature="qa-parrot-egg-native")] if id==spawn_egg::PARROT{return false}
    spawn_egg::by_item(id).is_some()
}
fn bounded(d:&mut impl Draws,n:u32)->Option<u32>{d.bounded(n).filter(|v|*v<n)}
fn unit(d:&mut impl Draws)->Option<f64>{d.double().filter(|v|(0.0..1.0).contains(v))}
impl Clock{
    pub(crate) fn new(w:&World,anchor:IVec3,entity:ItemId,at:u64)->Option<Self>{
        (w.is_resident(anchor)&&spawn_egg_farm::station(w,w.get_block(anchor))&&supported_station(entity)).then_some(Self{anchor,entity,remaining:INITIAL,last_tick:at})
    }
    pub(crate) fn valid(self,w:&World)->bool{
        (-1..MAX).contains(&self.remaining)&&supported_station(self.entity)&&w.is_resident(self.anchor)&&spawn_egg_farm::station(w,w.get_block(self.anchor))
    }
    /// Source setEntityId changes next SpawnData id; no reset of Delay.
    /// Actual held inventory unit is consumed only if operation commits.
    pub(crate) fn configure(&mut self,w:&World,inv:&mut Inventory,mode:GameMode)->bool{
        if !self.valid(w){return false}
        let Some(s)=inv.held()else{return false};
        if !spawn_egg_farm::plain(s)||!supported_station(s.item){return false}
        #[cfg(feature="qa-item-components-live")] if !s.components.is_empty(){return false}
        if !mode.is_creative()&&!inv.consume_from(inv.selected,1){return false}
        self.entity=s.item;true
    }
    fn delay(&mut self,draw:&mut impl Draws)->bool{if let Some(n)=bounded(draw,(MAX-MIN)as u32){self.remaining=MIN+n as i16;true}else{false}}
    /// Completed, resident simulation tick only. Source emits four
    /// candidate attempts; admission callback has exact class/AABB/rules
    /// and receives the same stream for conditional yaw/finalization draws.
    pub(crate) fn complete<D:Draws>(&mut self,w:&World,tick:u64,player:Option<Vec3>,spectator:bool,draw:&mut D,
        mut attempt:impl FnMut(spawn_egg::Egg,[f64;3],&mut D)->Attempt)->Step{
        if tick<=self.last_tick{return Step::Duplicate}self.last_tick=tick;
        if !self.valid(w)||spectator{return Step::Inactive}
        let Some(player)=player else{return Step::Inactive};
        let c=[self.anchor.x as f64+0.5,self.anchor.y as f64+0.5,self.anchor.z as f64+0.5];
        let dist=[player.x as f64-c[0],player.y as f64-c[1],player.z as f64-c[2]].map(|v|v*v).into_iter().sum::<f64>();
        if !dist.is_finite()||dist>=PLAYER_RANGE*PLAYER_RANGE{return Step::Inactive}
        if self.remaining == -1&&!self.delay(draw){return Step::InvalidDraw}
        if self.remaining>0{self.remaining-=1;return Step::Countdown}
        let entity=spawn_egg::by_item(self.entity).unwrap();let mut accepted=0;
        for _ in 0..COUNT{
            let pos=(||Some([c[0]+(unit(draw)?-unit(draw)?)*SPAWN_RANGE,
                self.anchor.y as f64+bounded(draw,3)? as f64-1.,
                c[2]+(unit(draw)?-unit(draw)?)*SPAWN_RANGE]))();
            let Some(pos)=pos else{if accepted>0{self.remaining=MIN;}return Step::InvalidDraw};
            match attempt(entity,pos,draw){Attempt::Skipped=>{},Attempt::Spawned=>accepted+=1,Attempt::Reset=>{
                if !self.delay(draw){self.remaining=MIN;return Step::InvalidDraw}return Step::Reset(accepted)
            }}
        }
        if accepted==0{return Step::NoCandidate}
        if !self.delay(draw){self.remaining=MIN;return Step::InvalidDraw}
        Step::Spawned(accepted)
    }
    /// Canonical selected archive row independent of display entity. Old
    /// reader cannot silently reinterpret a new configured type.
    pub(crate) fn bytes(self,w:&World)->Option<[u8;28]>{
        if !self.valid(w){return None}
        let mut b=[0;28];b[..4].copy_from_slice(b"SPS1");for(i,x)in [self.anchor.x,self.anchor.y,self.anchor.z].into_iter().enumerate(){b[4+i*4..8+i*4].copy_from_slice(&x.to_le_bytes());}
        b[16..18].copy_from_slice(&self.entity.0.to_le_bytes());b[18..20].copy_from_slice(&self.remaining.to_le_bytes());b[20..28].copy_from_slice(&self.last_tick.to_le_bytes());Some(b)
    }
    pub(crate) fn from_bytes(w:&World,b:&[u8])->Option<Self>{
        if b.len()!=28||&b[..4]!=b"SPS1"{return None}
        let n=|i:usize|i32::from_le_bytes(b[i..i+4].try_into().unwrap());
        let s=Self{anchor:IVec3::new(n(4),n(8),n(12)),entity:ItemId(u16::from_le_bytes(b[16..18].try_into().unwrap())),
            remaining:i16::from_le_bytes(b[18..20].try_into().unwrap()),last_tick:u64::from_le_bytes(b[20..28].try_into().unwrap())};s.valid(w).then_some(s)
    }
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{block,chunk::{Chunk,ChunkPos},item::{ItemRegistry,ItemStack}};
    enum V{D(f64),I(u32,u32)}
    struct Script(std::collections::VecDeque<V>);
    impl NaturalDraws for Script{fn unit(&mut self)->Option<f32>{panic!("no float in clock positions")}fn bounded(&mut self,n:u32)->Option<u32>{if let V::I(expected,v)=self.0.pop_front()?{assert_eq!(expected,n);Some(v)}else{panic!("integer draw order")}}}
    impl Draws for Script{fn double(&mut self)->Option<f64>{if let V::D(d)=self.0.pop_front()?{Some(d)}else{panic!("double draw order")}}}
    fn draws(n:usize,reset:Option<u32>)->Script{let mut q=std::collections::VecDeque::new();for _ in 0..n{q.extend([V::D(0.75),V::D(0.25),V::I(3,2),V::D(0.25),V::D(0.75)]);}if let Some(v)=reset{q.push_back(V::I(600,v));}Script(q)}
    #[test]fn spawn_egg_spawner_clock_actual_anchor_config_delay_and_candidate_sequence(){
        let mut w=World::new(5);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));let p=IVec3::new(8,220,8);w.set_block_quiet(p,block::BLAZE_SPAWNER);
        let mut c=Clock::new(&w,p,spawn_egg::PIG,0).unwrap();let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::COW,3));
        let near=Vec3::new(8.5,220.5,9.5);let mut none=draws(0,None);
        for tick in 1..=5{assert_eq!(c.complete(&w,tick,Some(near),false,&mut none,|_,_,_|panic!()),Step::Countdown);}
        assert_eq!(c.remaining,15);assert!(c.configure(&w,&mut inv,GameMode::Survival));assert_eq!(c.entity,spawn_egg::COW);assert_eq!(c.remaining,15);assert_eq!(inv.held().unwrap().count,2);
        assert!(c.configure(&w,&mut inv,GameMode::Creative));assert_eq!(inv.held().unwrap().count,2);
        assert_eq!(c.complete(&w,6,Some(Vec3::new(24.5,220.5,8.5)),false,&mut none,|_,_,_|panic!()),Step::Inactive);
        assert_eq!(c.complete(&w,6,Some(near),false,&mut none,|_,_,_|panic!()),Step::Duplicate);assert_eq!(c.remaining,15);
        for tick in 7..=21{assert_eq!(c.complete(&w,tick,Some(near),false,&mut none,|_,_,_|panic!()),Step::Countdown);}
        assert_eq!(c.remaining,0);let mut d=draws(4,None);let mut count=0;
        assert_eq!(c.complete(&w,22,Some(near),false,&mut d,|egg,pos,_|{assert_eq!(egg.item,spawn_egg::COW);assert_eq!(pos,[10.5,221.,6.5]);count+=1;Attempt::Skipped}),Step::NoCandidate);
        assert_eq!(count,4);assert_eq!(c.remaining,0);assert!(d.0.is_empty());
        let mut d=draws(4,Some(599));let mut n=0;assert_eq!(c.complete(&w,23,Some(near),false,&mut d,|_,_,_|{n+=1;if n<=2{Attempt::Spawned}else{Attempt::Skipped}}),Step::Spawned(2));assert_eq!(c.remaining,799);assert!(d.0.is_empty());
        let bytes=c.bytes(&w).unwrap();let mut cold=Clock::from_bytes(&w,&bytes).unwrap();assert_eq!(cold,c);assert_eq!(cold.complete(&w,23,Some(near),false,&mut none,|_,_,_|panic!()),Step::Duplicate);
        cold.remaining=0;let mut d=draws(1,Some(0));assert_eq!(cold.complete(&w,24,Some(near),false,&mut d,|_,_,_|Attempt::Reset),Step::Reset(0));assert_eq!(cold.remaining,200);
        w.set_block_quiet(p,block::GENERATOR);assert!(Clock::from_bytes(&w,&bytes).is_none());assert!(!cold.configure(&w,&mut inv,GameMode::Survival));assert_eq!(inv.held().unwrap().count,2);
        println!("SPAWN_EGG_SPAWNER_CLOCK_OK actual_anchor=1 configure_preserves_delay=1 default20=1 source_range16=1 exact4_draws=1 max799=1 cap_reset200=1 cold_no_replay=1");
    }
}

#[cfg(feature="qa-spawn-egg-spawner-native")]
pub(crate) fn tick_native(c:&mut Clock,w:&World,tick:u64,player:Option<Vec3>,spectator:bool,mobs:&mut Vec<crate::mobs::Mob>,sequence:&mut u64,cap:usize,draw:&mut impl Draws)->Step{
    let p=c.anchor;c.complete(w,tick,player,spectator,draw,|egg,pos,d|spawn_egg_farm::configured_spawner_attempt(w,p,mobs,egg,pos,sequence,cap,d))
}
#[cfg(feature="qa-mycelium-mooshroom-station")]
pub(crate) fn tick_native_with_sky(c:&mut Clock,w:&World,tick:u64,player:Option<Vec3>,spectator:bool,mobs:&mut Vec<crate::mobs::Mob>,sequence:&mut u64,cap:usize,sky_darken:u8,draw:&mut impl Draws)->Step{
    let p=c.anchor;c.complete(w,tick,player,spectator,draw,|egg,pos,d|spawn_egg_farm::configured_spawner_attempt_sky(w,p,mobs,egg,pos,sequence,cap,sky_darken,d))
}
#[cfg(all(test,feature="qa-spawn-egg-spawner-native"))]
#[test]fn spawn_egg_spawner_native_actual_admissions_and_exact_class_cap(){
    use crate::{block,chunk::{Chunk,ChunkPos},mobs::{Mob,MobKind}};
    enum V{D(f64),F(f32),I(u32,u32)}
    struct Script(std::collections::VecDeque<V>);
    impl NaturalDraws for Script{fn unit(&mut self)->Option<f32>{if let V::F(v)=self.0.pop_front()?{Some(v)}else{panic!("float draw")}}fn bounded(&mut self,n:u32)->Option<u32>{if let V::I(expected,v)=self.0.pop_front()?{assert_eq!(expected,n);Some(v)}else{panic!("integer draw")}}}
    impl Draws for Script{fn double(&mut self)->Option<f64>{if let V::D(d)=self.0.pop_front()?{Some(d)}else{panic!("double draw")}}}
    fn attempt(q:&mut std::collections::VecDeque<V>,x:bool,z:bool,yaw:bool){let(a,b)=if x{(0.75,0.25)}else{(0.25,0.75)};let(c,d)=if z{(0.75,0.25)}else{(0.25,0.75)};q.extend([V::D(a),V::D(b),V::I(3,1),V::D(c),V::D(d)]);if yaw{q.push_back(V::F(0.25));}}
    let mut w=World::new(4);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));let p=IVec3::new(8,220,8);
    for x in 2..15{for z in 2..15{w.set_block_quiet(IVec3::new(x,219,z),block::GRASS);}}w.set_block_quiet(p,block::BLAZE_SPAWNER);w.relight_area(ChunkPos::new(0,0));
    let mut c=Clock::new(&w,p,spawn_egg::COW,0).unwrap();c.remaining=0;let mut mobs=Vec::new();let mut sequence=0;
    let mut q=std::collections::VecDeque::new();for(x,z)in[(true,false),(false,false),(true,true),(false,true)]{attempt(&mut q,x,z,true)}q.push_back(V::I(600,17));
    let near=Vec3::new(8.5,220.5,9.5);assert_eq!(tick_native(&mut c,&w,1,Some(near),false,&mut mobs,&mut sequence,256,&mut Script(q)),Step::Spawned(4));assert_eq!(sequence,4);assert_eq!(c.remaining,217);
    assert_eq!(mobs.len(),4);assert!(mobs.iter().all(|m|m.kind==MobKind::Cow&&m.egg_spawned()&&m.farm_kept));
    #[cfg(feature="qa-masmorra")] assert!(mobs.iter().all(|m|m.de_gerador));
    // Six unrelated pigs in exact range must not consume the cow cap.
    for i in 0..6{mobs.push(Mob::new(MobKind::Pig,Vec3::new(5.5+i as f32,220.,4.5),99+i*2));}
    let mut extra=Mob::new(MobKind::Cow,Vec3::new(7.5,220.,5.5),201);extra.mark_egg_spawned();mobs.push(extra);
    let mut extra=Mob::new(MobKind::Cow,Vec3::new(9.5,220.,5.5),203);extra.mark_egg_spawned();mobs.push(extra);
    c.remaining=0;let mut q=std::collections::VecDeque::new();attempt(&mut q,true,false,false);q.push_back(V::I(600,0));let n=mobs.len();
    assert_eq!(tick_native(&mut c,&w,2,Some(near),false,&mut mobs,&mut sequence,256,&mut Script(q)),Step::Reset(0));assert_eq!(mobs.len(),n);assert_eq!(sequence,4);assert_eq!(c.remaining,200);
    println!("SPAWN_EGG_SPAWNER_NATIVE_OK actual_passive_bodies=4 source_placement=1 exact_class_cap6=1 unrelated_ignored=1 delay_reset=1");
}

#[cfg(all(test,feature="qa-spawn-egg-extended-stations"))]
#[test]
fn spawn_egg_extended_station_native_goat_and_bear_substrates(){
    use crate::{block,chunk::{Chunk,ChunkPos},mobs::MobKind};
    let seed=(0..100u64).find(|&s|!matches!(crate::biome::biome_at(s,10,8),crate::biome::Biome::Ocean|crate::biome::Biome::DeepOcean)).unwrap();
    let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(Chunk::new(cp));let p=IVec3::new(8,220,8);
    w.set_block_quiet(p,block::EGG_CONFIGURED_SPAWNER);let mut sequence=0;
    for (n,ground) in [block::GRASS,block::STONE,block::SNOW_LAYER,block::SNOW_BLOCK,crate::estruturas_restantes::PACKED_ICE,block::GRAVEL].into_iter().enumerate(){
        w.set_block_quiet(IVec3::new(10,219,8),ground);w.relight_area(cp);
        let mut mobs=Vec::new();let mut draw=SchedulerRandom::for_chunk(seed,n as u64,cp);
        let e=spawn_egg::by_item(spawn_egg::GOAT).unwrap();
        assert_eq!(spawn_egg_farm::configured_spawner_attempt(&w,p,&mut mobs,e,[10.5,220.,8.5],&mut sequence,256,&mut draw),Attempt::Spawned,"ground {:?}",ground);
        assert_eq!(mobs[0].kind,MobKind::Goat);assert!(mobs[0].egg_spawned());assert!(matches!(mobs[0].goat_source_horn_mask(),Some(1|2|3)));
        let t=mobs[0].goat_source_traits_for_age(false).unwrap();assert!((600..=1200).contains(&t.long_jump));assert!((600..=6000).contains(&t.ram));
    }
    assert_eq!(sequence,6);
    w.set_block_quiet(IVec3::new(10,219,8),block::SAND);w.relight_area(cp);
    let mut mobs=Vec::new();let mut d=SchedulerRandom::for_chunk(seed,20,cp);
    assert_eq!(spawn_egg_farm::configured_spawner_attempt(&w,p,&mut mobs,spawn_egg::by_item(spawn_egg::GOAT).unwrap(),[10.5,220.,8.5],&mut sequence,256,&mut d),Attempt::Skipped);
    let e=spawn_egg::by_item(spawn_egg::POLAR_BEAR).unwrap();
    w.set_block_quiet(IVec3::new(10,219,8),block::STONE);w.relight_area(cp);
    assert_eq!(spawn_egg_farm::configured_spawner_attempt(&w,p,&mut mobs,e,[10.5,220.,8.5],&mut sequence,256,&mut d),Attempt::Skipped);
    w.set_block_quiet(IVec3::new(10,219,8),block::GRASS);w.relight_area(cp);
    assert_eq!(spawn_egg_farm::configured_spawner_attempt(&w,p,&mut mobs,e,[10.5,220.,8.5],&mut sequence,256,&mut d),Attempt::Spawned);
    assert_eq!(mobs[0].kind,MobKind::PolarBear);assert!(!mobs[0].is_juvenile());assert_eq!(mobs[0].def().height,1.4);assert_eq!(sequence,7);
    let reg=crate::item::ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(crate::item::ItemStack::new(&reg,spawn_egg::GOAT,2));
    let mut clock=Clock::new(&w,p,spawn_egg::POLAR_BEAR,4).unwrap();clock.remaining=7;
    assert!(clock.configure(&w,&mut inv,GameMode::Survival));assert_eq!(clock.entity,spawn_egg::GOAT);assert_eq!(clock.remaining,7);assert_eq!(inv.held().unwrap().count,1);
    assert_eq!(Clock::from_bytes(&w,&clock.bytes(&w).unwrap()),Some(clock));
    println!("SPAWN_EGG_EXTENDED_STATIONS_OK goat_exact6_substrates=6 goat_finalization=6 bear_known_land_grass=1 wrong_ground_refused=2 native_config_preserves_delay=1");
}
