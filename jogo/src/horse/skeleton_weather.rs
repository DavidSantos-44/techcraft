//! Selected factual thunder admission, separate from the existing
//! wall-time ambience flash. Site resolution is conservative and no
//! ordinary world scheduler calls this yet. Java 1.21.1 source facts
//! 52021959033/52022557164/52025812359: per ticking chunk 1/100000,
//! local rain at target, doMobSpawning, effective regional difficulty
//! times .01, lightning rod below excludes trap. No asset dependencies.
use super::*;
use crate::{slime_spawn::{NaturalDraws,SchedulerRandom},slime_population::EngineOccupation,
    native_world_clock::Clock,streaming::ChunkStreamer,shell::Difficulty,weather::{WeatherKind,Precipitation}};
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Site{pub at:IVec3,pub rain:bool,pub rod_below:bool,pub difficulty:f32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Conditions{pub dimension:Dimension,pub active:bool,pub raining:bool,pub thundering:bool,pub mob_spawning:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Decision{None,Unknown,Ordinary(IVec3),Trap(IVec3)}
pub(crate) trait Draws{
    fn bounded(&mut self,n:u32)->Option<u32>;
    fn double(&mut self)->Option<f64>;
}
impl Draws for SchedulerRandom{
    fn bounded(&mut self,n:u32)->Option<u32>{NaturalDraws::bounded(self,n)}
    fn double(&mut self)->Option<f64>{Some(self.next_double())}
}
/// Subject to exact source gate order. Resolving the lightning target is
/// delayed until the 1/100000 gate has selected this actual chunk tick.
/// Unknown site/occupation never masquerades as a positive trap receipt.
pub(crate) fn choose(c:Conditions,rng:&mut impl Draws,resolve:impl FnOnce(&mut dyn Draws)->Option<Site>)->Decision{
    if c.dimension!=Dimension::Overworld||!c.active||!c.raining||!c.thundering{return Decision::None}
    let Some(draw)=rng.bounded(100_000)else{return Decision::Unknown};
    if draw>=100_000{return Decision::Unknown}if draw!=0{return Decision::None}
    let Some(s)=resolve(rng)else{return Decision::Unknown};
    if !s.rain{return Decision::None}
    if !s.difficulty.is_finite()||!(0.0..=6.75).contains(&s.difficulty){return Decision::Unknown}
    if !c.mob_spawning{return Decision::Ordinary(s.at)}
    let Some(x)=rng.double()else{return Decision::Unknown};if !(0.0..1.0).contains(&x){return Decision::Unknown}
    if x<f64::from(s.difficulty)*0.01&&!s.rod_below{Decision::Trap(s.at)}else{Decision::Ordinary(s.at)}
}
/// Positive, generated dry surface route only. A supplied column is the
/// resolved simple-surface candidate for this selected contract. Complex
/// heightmap, rod attraction, entity-target cases, snow and unknown local
/// history are refused rather than approximated.
pub(crate) fn dry_surface_site(w:&World,s:&ChunkStreamer,ledger:&EngineOccupation,clock:Clock,
    difficulty:Difficulty,weather:WeatherKind,cp:ChunkPos,at:IVec3,mobs:&[crate::mobs::Mob])->Option<Site>{
    if weather!=WeatherKind::Thunder||w.dimension!=Dimension::Overworld||!s.is_active(cp)||!w.is_resident(at)
        ||ChunkPos::from_world(at.x,at.z)!=cp||at.y<=0||!w.is_resident(at+IVec3::new(0,-1,0)){return None}
    if w.surface_height(at.x,at.z)+1!=at.y||w.get_block(at)!=crate::block::AIR||w.get_light(at).0!=15{return None}
    let below=w.get_block(at+IVec3::new(0,-1,0));
    if below!=crate::block::GRASS&&below!=crate::block::STONE{return None;}
    if crate::weather::precipitation_at(weather,crate::biome::biome_at(w.seed,at.x,at.z))!=Precipitation::Rain{return None}
    // The source rod POI search reaches 128 blocks. The native helper
    // has a different visual radius; refuse any registered candidate in
    // the source radius until full POI redirection is certified.
    if w.para_raios.iter().any(|p|{let x=i64::from(p.x)-i64::from(at.x);let y=i64::from(p.y)-i64::from(at.y);let z=i64::from(p.z)-i64::from(at.z);x*x+y*y+z*z<=128*128})||crate::cobre::atrair_raio(w,at).is_some(){return None}
    // The source may redirect to a sky-visible living entity in the
    // selected vertical column's inflated AABB. Refuse that complex case.
    if mobs.iter().any(|m|m.health>0.&&(m.pos.x-(at.x as f32+0.5)).abs()<=3.5
        &&(m.pos.z-(at.z as f32+0.5)).abs()<=3.5&&m.pos.y>=at.y as f32-3.){return None;}
    let body=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    if vehicle::blocked(w,vehicle::body(body,1.396484375_f32*0.5,1.6),true)
        ||!vehicle::blocked(w,vehicle::body(body-Vec3::new(0.,0.03,0.),1.396484375_f32*0.5,1.6),false){return None;}
    let inhabited=ledger.at(cp,w,s)?;
    let effective=crate::phantom_attempt::java_regional_difficulty_at(difficulty,clock.day_ticks(),Some(inhabited));
    Some(Site{at,rain:true,rod_below:false,difficulty:effective})
}
/// The engine world-position draw is independent of the lightning gate
/// stream. Seed parity with Java's shared LCG is not claimed here.
pub(crate) fn selected_column(seed:u64,tick:u64,cp:ChunkPos)->Option<(i32,i32)>{
    let mut position=SchedulerRandom::for_chunk(seed^0x2ebc_f4b7_1d39_858du64,tick,cp);
    let(x,z)=cp.origin();Some((x+NaturalDraws::bounded(&mut position,16)? as i32,z+NaturalDraws::bounded(&mut position,16)? as i32))
}
fn near_sky_candidate(p:Vec3,at:IVec3)->bool{
    (p.x-(at.x as f32+0.5)).abs()<=3.5&&(p.z-(at.z as f32+0.5)).abs()<=3.5&&p.y>=at.y as f32-3.
}
/// Source tick admission over actual resident active chunk, completed
/// clock and real occupation history. The selected simple dry path refuses
/// all entity targeting, including player and native horse bodies.
pub(crate) fn completed_chunk_candidate(w:&World,s:&ChunkStreamer,ledger:&EngineOccupation,clock:Clock,tick:u64,
    difficulty:Difficulty,weather:WeatherKind,cp:ChunkPos,player:PlayerObservation,mobs:&[crate::mobs::Mob],horses:&[HorseRecord],mob_spawning:bool)->Decision{
    if tick==0||tick>clock.simulated_ticks()||clock.simulated_ticks()-tick>1||ledger.sampled_ticks()!=clock.simulated_ticks(){return Decision::Unknown}
    let conditions=Conditions{dimension:w.dimension,active:s.is_active(cp)&&w.chunk(cp).is_some(),raining:weather==WeatherKind::Thunder,
        thundering:weather==WeatherKind::Thunder,mob_spawning};
    let mut draw=SchedulerRandom::for_chunk(w.seed,tick,cp);
    choose(conditions,&mut draw,|_|{
        let (x,z)=selected_column(w.seed,tick,cp)?;
        let at=IVec3::new(x,w.surface_height(x,z)+1,z);
        if player.alive&&!player.spectator&&near_sky_candidate(player.pos,at)||horses.iter().any(|h|h.health>0.&&near_sky_candidate(h.pos,at)){return None}
        let mut site=dry_surface_site(w,s,ledger,clock,difficulty,weather,cp,at,mobs)?;
        let missing=crate::phantom_attempt::java_chunk_occupation_delta(clock.simulated_ticks()-tick,cp,true,true,[[f64::from(player.pos.x),f64::from(player.pos.z)]]);
        let occupation=ledger.at(cp,w,s)?.checked_sub(missing)?;
        let day=if clock.daylight(){clock.day_ticks().checked_sub(clock.simulated_ticks()-tick)?}else{clock.day_ticks()};
        site.difficulty=crate::phantom_attempt::java_regional_difficulty_at(difficulty,day,Some(occupation));Some(site)
    })
}
/// A positive decision still has to create the actual native HorseFleet
/// body at a supported resident dry site. No separate mob/cap, no
/// weather side effect here, and no synthetic preplaced QA body.
pub(crate) fn admit_selected(w:&World,fleet:&mut HorseFleet,decision:Decision,tick:u64,id:HorseId,
    mut unit:impl FnMut()->f64,mut active:impl FnMut(IVec3)->bool)->Option<TrapClock>{
    let Decision::Trap(at)=decision else{return None};
    if !w.is_resident(at)||!active(at)||w.get_block(at)!=crate::block::AIR{return None;}
    let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    if vehicle::blocked(w,vehicle::body(pos,1.396484375_f32*0.5,1.6),true)
        ||!vehicle::blocked(w,vehicle::body(pos-Vec3::new(0.,0.03,0.),1.396484375_f32*0.5,1.6),false){return None;}
    let rec=crate::horse_breeding::Record{id,life:crate::horse_breeding::Life::default(),
        phenotype:crate::horse_breeding::Phenotype{color:0,markings:0},
        attributes:crate::horse_breeding::Attributes{health:15.,movement_speed:0.20000000298023224,
            jump_strength:crate::horse_breeding::generate_jump(&mut unit)?}};
    fleet.arm_selected_skeleton_trap(id,pos,rec,tick)
}
/// Deterministic witnesses selected by the unmodified real per-chunk RNG
/// within the first 24 ticks (not an injected zero draw). Stage construction must test the
/// generated terrain and reject unsupported weather/height/target cases.
pub(crate) const STAGE_WITNESSES:&[(u64,i32,i32)]=&[(1,-2023,1498),(1,-1002,-604),(1,1001,603),(1,2022,-1499),(1,-4069,-175),(1,-1934,3625),(1,1933,-3626),(1,4068,174),(4,-1009,-587),(4,1008,586),(10,-513,-579),(10,512,578),(11,-837,-560),(11,836,559),(19,-996,-685),(19,-341,129),(19,340,-130),(19,995,684),(21,-408,947),(21,407,-948),(22,-402,52),(22,401,-53),(24,-474,-181),(24,473,180)];
#[cfg(test)]
mod tests{
    use super::*;
    struct Script{draw:u32,double:f64,log:Vec<u32>}
    impl Draws for Script{
        fn bounded(&mut self,n:u32)->Option<u32>{self.log.push(n);Some(self.draw)}
        fn double(&mut self)->Option<f64>{self.log.push(0);Some(self.double)}
    }
    #[test]fn skeleton_trap_weather_unmodified_rng_generated_selected_candidate(){
        use crate::streaming::StreamConfig;
        let seed=956;
        let clock0=Clock::from_parts(18000,0,0,false).unwrap();
        let mut proven=None;
        for &(tick,cx,cz) in STAGE_WITNESSES{
            let cp=ChunkPos::new(cx,cz);
            let (x,z)=selected_column(seed,tick,cp).unwrap();
            let biome=crate::biome::biome_at(seed,x,z);
            if !matches!(crate::weather::precipitation_at(WeatherKind::Thunder,biome),Precipitation::Rain){println!("STORM_DRY_WITNESS skip_biome={biome:?} tick={tick} cp={cp:?}");continue}
            let mut w=World::new(seed);let mut streamer=ChunkStreamer::new(StreamConfig{radius:3,unload_margin:0,load_budget:2});
            streamer.prime(&mut w,cp,2);w.relight_area(cp);
            let at=IVec3::new(x,w.surface_height(x,z)+1,z);
            let p=Vec3::new(x as f32+14.5,(w.surface_height(x+14,z)+1)as f32,z as f32+0.5);
            let player=PlayerObservation{pos:p,alive:true,spectator:false};
            let mut clock=clock0;let mut ledger=EngineOccupation::new(clock).unwrap();
            let mut ok=true;for _ in 0..tick{clock.advance_completed_frame(0.05).unwrap();ok&=ledger.completed(&w,&streamer,p,clock);}
            if !ok{println!("STORM_DRY_WITNESS occupation_refused tick={tick} cp={cp:?}");continue}
            let mut rng=SchedulerRandom::for_chunk(seed,tick,cp);let gate=Draws::bounded(&mut rng,100000);let d=Draws::double(&mut rng);
            println!("STORM_DRY_WITNESS tick={tick} cp={cp:?} at={at:?} biome={biome:?} gate={gate:?} chance={d:?} block={:?} below={:?} light={:?} dry={:?}",w.get_block(at),w.get_block(at+IVec3::new(0,-1,0)),w.get_light(at),dry_surface_site(&w,&streamer,&ledger,clock,Difficulty::Normal,WeatherKind::Thunder,cp,at,&[]));
            let decision=completed_chunk_candidate(&w,&streamer,&ledger,clock,tick,Difficulty::Normal,WeatherKind::Thunder,cp,player,&[],&[],true);
            if decision!=Decision::Trap(at){continue}
            assert_eq!(completed_chunk_candidate(&w,&streamer,&ledger,clock,tick,Difficulty::Normal,WeatherKind::Clear,cp,player,&[],&[],true),Decision::None);
            assert_eq!(completed_chunk_candidate(&w,&streamer,&ledger,clock,tick,Difficulty::Normal,WeatherKind::Thunder,cp,player,&[],&[],false),Decision::Ordinary(at));
            let near=PlayerObservation{pos:Vec3::new(x as f32+0.5,at.y as f32,z as f32+0.5),..player};
            assert_eq!(completed_chunk_candidate(&w,&streamer,&ledger,clock,tick,Difficulty::Normal,WeatherKind::Thunder,cp,near,&[],&[],true),Decision::Unknown);
            let mut native=HorseFleet::new(seed);let trap=admit_selected(&w,&mut native,decision,tick,956101,||0.5,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z))).unwrap();
            assert!(trap.armed());assert_eq!(native.records().len(),1);proven=Some((tick,cx,cz,x,at.y,z));break
        }
        let proven=proven.expect("generated real completed stochastic dry witness");
        println!("SKELETON_TRAP_STORM_TICK_OK native_seed=956 actual_rng=1 no_preplaced=1 target={proven:?} player_target_refused=1 gamerule=1 clear=1");
    }
    #[test]fn skeleton_trap_weather_source_short_circuits(){
        let c=Conditions{dimension:Dimension::Overworld,active:true,raining:true,thundering:true,mob_spawning:true};
        let p=IVec3::new(0,80,0);let site=Site{at:p,rain:true,rod_below:false,difficulty:4.};
        let mut d=Script{draw:0,double:0.01,log:Vec::new()};
        assert_eq!(choose(Conditions{thundering:false,..c},&mut d,|_|panic!()),Decision::None);assert!(d.log.is_empty());
        d.draw=1;assert_eq!(choose(c,&mut d,|_|panic!()),Decision::None);assert_eq!(d.log,[100_000]);
        d.draw=0;d.log.clear();assert_eq!(choose(c,&mut d,|_|Some(Site{rain:false,..site})),Decision::None);assert_eq!(d.log,[100_000]);
        d.log.clear();assert_eq!(choose(Conditions{mob_spawning:false,..c},&mut d,|_|Some(site)),Decision::Ordinary(p));assert_eq!(d.log,[100_000]);
        d.log.clear();assert_eq!(choose(c,&mut d,|_|Some(Site{rod_below:true,..site})),Decision::Ordinary(p));assert_eq!(d.log,[100_000,0]);
        d.log.clear();assert_eq!(choose(c,&mut d,|_|Some(site)),Decision::Trap(p));assert_eq!(d.log,[100_000,0]);
        d.double=0.04;assert_eq!(choose(c,&mut d,|_|Some(site)),Decision::Ordinary(p));
        assert_eq!(choose(c,&mut d,|_|None),Decision::Unknown);
        println!("SKELETON_TRAP_WEATHER_ROUTE_OK gate100000=1 rain_local=1 gamerule_short_circuit=1 rod_exclusion=1 strict_difficulty=1 unknown_refused=1");
    }
    #[test]fn skeleton_trap_weather_actual_resident_occupation_and_body(){
        use crate::{chunk::ChunkPos,streaming::StreamConfig};
        let seed=7;let cp=(-40..=40).find_map(|z|(-40..=40).find_map(|x|{let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();(crate::biome::biome_at(seed,bx+8,bz+8)==Biome::Plains).then_some(p)})).unwrap();
        let(bx,bz)=cp.origin();let mut w=World::new(seed);let mut streamer=ChunkStreamer::new(StreamConfig{radius:3,unload_margin:0,load_budget:2});
        streamer.prime(&mut w,cp,2);w.relight_area(cp);
        let mut clock=Clock::from_parts(18000,0,0,false).unwrap();let mut ledger=EngineOccupation::new(clock).unwrap();
        let player=Vec3::new(bx as f32+8.5,(w.surface_height(bx+8,bz+8)+1)as f32,bz as f32+8.5);
        clock.advance_completed_frame(0.05).unwrap();assert!(ledger.completed(&w,&streamer,player,clock));
        let at=(0..16).find_map(|x|(0..16).find_map(|z|{let x=bx+x;let z=bz+z;let at=IVec3::new(x,w.surface_height(x,z)+1,z);
            dry_surface_site(&w,&streamer,&ledger,clock,Difficulty::Hard,WeatherKind::Thunder,cp,at,&[])})).expect("actual generated exposed rain site");
        let c=Conditions{dimension:Dimension::Overworld,active:true,raining:true,thundering:true,mob_spawning:true};
        let mut d=Script{draw:0,double:0.,log:Vec::new()};let decision=choose(c,&mut d,|_|Some(at));
        let mut fleet=HorseFleet::new(seed);let r=admit_selected(&w,&mut fleet,decision,clock.simulated_ticks(),73,||0.5,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z))).unwrap();
        assert!(r.armed());assert_eq!(fleet.records().len(),1);assert_eq!(fleet.equine(73).unwrap().species(),crate::equine_cargo::Species::Skeleton);assert!(!fleet.records()[0].tamed);
        assert!(admit_selected(&w,&mut fleet,decision,clock.simulated_ticks(),73,||0.5,|_|true).is_none());
        let cached=ChunkPos::new(cp.x+10,cp.z);assert!(dry_surface_site(&w,&streamer,&ledger,clock,Difficulty::Hard,WeatherKind::Thunder,cached,at.at,&[]).is_none());
        ledger.invalidate(clock);assert!(dry_surface_site(&w,&streamer,&ledger,clock,Difficulty::Hard,WeatherKind::Thunder,cp,at.at,&[]).is_none());
        println!("SKELETON_TRAP_WEATHER_NATIVE_OK resident_generated=1 occupation=1 native_body=1 unknown_refused=1 duplicate_refused=1");
    }
}
