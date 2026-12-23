//! Diagnostic walk of the proven NaturalSpawner position/pack subset.
//! Explicit draw tape, never a Java RNG implementation or scheduler.
//! World is borrowed immutably. No entity, chunk load, save, or game hook.
use super::*;
use crate::{biome::biome_at,block::is_water,chunk::{ChunkPos,CHUNK_SIZE,WORLD_HEIGHT}};

const PACKS:usize=3;
const CLUSTER_LIMIT:usize=5;
const STEP_RANGE:u8=6;
#[derive(Clone,Copy,Debug,Default)]
pub struct StartDraws{pub x:u8,pub z:u8,pub y:u16}
#[derive(Clone,Copy,Debug,Default)]
pub struct SelectionDraws{pub reduced_roll:Option<f32>,pub weight_roll:u32,pub group_roll:u8}
#[derive(Clone,Copy,Debug,Default)]
pub struct PositionDraws{
    pub plus_x:u8,pub minus_x:u8,pub plus_z:u8,pub minus_z:u8,
    pub selection:Option<SelectionDraws>,
}
#[derive(Clone,Copy,Debug,Default)]
pub struct PackDraws{
    pub initial_roll:f32,pub positions:[PositionDraws;CLUSTER_LIMIT],
}
#[derive(Clone,Copy,Debug)]
pub struct InitialEvidence<'a>{
    pub scheduled_chunk:Option<bool>,pub friendly_enabled:Option<bool>,
    pub spawnable_chunks:Option<u32>,pub counted_water_ambient:Option<u32>,
    pub near_player_counts:Option<&'a [u32]>,pub shared_spawn:Option<IVec3>,
}
#[derive(Clone,Copy,Debug,Default)]
pub struct CandidateEvidence{
    pub nearest_player:Option<[f64;3]>,pub natural_chunk_allowed:Option<bool>,
    pub inside_border:Option<bool>,pub collision_clear:Option<bool>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PlanRefusal{
    Gate(Refusal),UnknownStartChunk,InvalidDraw,StartOutsideWorld,StartSolidOrUnknown,
    MissingSelection,UnexpectedReductionDraw,ReducedWaterAmbient,NonRiver,DuplicatePosition,
}
impl From<Refusal> for PlanRefusal{fn from(r:Refusal)->Self{Self::Gate(r)}}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct PlannedPosition{
    pub position:IVec3,pub pack:u8,pub requested_group:u8,pub first_in_pack:IVec3,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct AttemptTrace{
    pub position:IVec3,pub pack:u8,pub attempt:u8,
    pub selected_group:Option<u8>,pub result:Result<(),PlanRefusal>,
}
#[derive(Debug)]
pub struct PlanReport{
    pub start:IVec3,pub traces:Vec<AttemptTrace>,pub positions:Vec<PlannedPosition>,
    pub packs_started:u8,pub cluster_limit_reached:bool,pub selections:u8,
}
fn valid_float(f:f32)->bool{f.is_finite()&&(0.0..1.0).contains(&f)}
/// Java getRandomPosWithin's position seed, with the TechCraft height
/// origin. Scan a resident column for WORLD_SURFACE's highest non-air,
/// including water/plants, then accept a supplied inclusive Y draw from
/// internal minY=0 through top+1. No terrain/chunk generation.
pub fn start_position(w:&World,chunk:ChunkPos,draw:StartDraws)->Result<IVec3,PlanRefusal>{
    if w.dimension!=Dimension::Overworld{return Err(Refusal::Dimension.into());}
    if draw.x>=CHUNK_SIZE as u8||draw.z>=CHUNK_SIZE as u8{return Err(PlanRefusal::InvalidDraw);}
    let c=w.chunk(chunk).ok_or(PlanRefusal::UnknownStartChunk)?;
    let x=i32::from(draw.x);let z=i32::from(draw.z);
    let highest=(0..WORLD_HEIGHT).rev().find(|&y|!c.get(x,y,z).is_air()).unwrap_or(-1);
    let ceiling=highest+1;let y=i32::from(draw.y);
    if y>ceiling{return Err(PlanRefusal::InvalidDraw);}
    // spawnCategoryForChunk rejects minY. A top+1 outside this world's
    // finite height has no resident representation and is also refused.
    if y<1||y>=WORLD_HEIGHT{return Err(PlanRefusal::StartOutsideWorld);}
    let ox=chunk.x.checked_mul(CHUNK_SIZE).and_then(|v|v.checked_add(x)).ok_or(PlanRefusal::InvalidDraw)?;
    let oz=chunk.z.checked_mul(CHUNK_SIZE).and_then(|v|v.checked_add(z)).ok_or(PlanRefusal::InvalidDraw)?;
    let block=c.get(x,y,z);
    // Proven non-conductors only. Do not treat the engine's approximate
    // generic solid predicate as Java's precise redstone conductivity.
    if !block.is_air()&&!is_water(block){return Err(PlanRefusal::StartSolidOrUnknown);}
    Ok(IVec3::new(ox,y,oz))
}
fn walk(p:IVec3,d:PositionDraws)->Result<IVec3,PlanRefusal>{
    if [d.plus_x,d.minus_x,d.plus_z,d.minus_z].into_iter().any(|n|n>=STEP_RANGE){return Err(PlanRefusal::InvalidDraw);}
    let x=p.x.checked_add(i32::from(d.plus_x)-i32::from(d.minus_x)).ok_or(PlanRefusal::InvalidDraw)?;
    let z=p.z.checked_add(i32::from(d.plus_z)-i32::from(d.minus_z)).ok_or(PlanRefusal::InvalidDraw)?;
    Ok(IVec3::new(x,p.y,z))
}
/// Actual TechCraft column label is sampled only after residency and
/// distance checks. No other biome, including oceans/lakes, is inferred.
/// Evidence callbacks supply the otherwise unavailable Java scheduler,
/// player and collision facts; they receive the earlier planned candidates
/// (not entities) so overlap proof need not be forged.
pub fn plan_river_salmon_diagnostic(
    w:&World,cat:&FishSpawnCatalog,chunk:ChunkPos,start:StartDraws,packs:[PackDraws;PACKS],
    facts:InitialEvidence<'_>,mut evidence:impl FnMut(IVec3,&[PlannedPosition])->CandidateEvidence,
)->Result<PlanReport,PlanRefusal>{
    plan_with_biomes(w,cat,chunk,start,packs,facts,&mut evidence,|p|biome_at(w.seed,p.x,p.z))
}
fn plan_with_biomes(
    w:&World,cat:&FishSpawnCatalog,chunk:ChunkPos,start:StartDraws,packs:[PackDraws;PACKS],
    facts:InitialEvidence<'_>,evidence:&mut impl FnMut(IVec3,&[PlannedPosition])->CandidateEvidence,
    mut biome:impl FnMut(IVec3)->Biome,
)->Result<PlanReport,PlanRefusal>{
    if !facts.scheduled_chunk.ok_or(Refusal::Unknown)?||!facts.friendly_enabled.ok_or(Refusal::Unknown)?{return Err(Refusal::Chunk.into());}
    cap_gate(facts.spawnable_chunks,facts.counted_water_ambient,facts.near_player_counts)?;
    if facts.shared_spawn.is_none(){return Err(Refusal::Unknown.into());}
    let rows=cat.river_profile(Biome::River).ok_or(PlanRefusal::NonRiver)?;
    if rows.len()!=1||rows[0].species!=FishSpecies::Salmon||rows[0].max>CLUSTER_LIMIT as u8{
        return Err(PlanRefusal::NonRiver);
    }
    let start=start_position(w,chunk,start)?;
    let mut report=PlanReport{start,traces:Vec::with_capacity(PACKS*CLUSTER_LIMIT),positions:Vec::with_capacity(CLUSTER_LIMIT),
        packs_started:0,cluster_limit_reached:false,selections:0};
    for (pack_i,pack) in packs.into_iter().enumerate(){
        if !valid_float(pack.initial_roll){return Err(PlanRefusal::InvalidDraw);}
        report.packs_started+=1;
        let mut limit=(pack.initial_roll*4.).ceil() as usize;
        let mut selected_group=None;
        let mut first=None;
        let mut p=start;
        let mut attempt=0usize;
        while attempt<limit{
            let d=pack.positions[attempt];p=walk(p,d)?;
            let mut trace=AttemptTrace{position:p,pack:pack_i as u8,attempt:attempt as u8,selected_group,result:Ok(())};
            attempt+=1; // Java advances the same loop index, even after group selection.
            if !w.is_resident(p){
                trace.result=Err(Refusal::Unknown.into());report.traces.push(trace);continue;
            }
            let obs=evidence(p,&report.positions);
            let distance=match pre_selection_distance_gate(p,obs.nearest_player,facts.shared_spawn){
                Ok(d)=>d,Err(e)=>{trace.result=Err(e.into());report.traces.push(trace);continue;}
            };
            let same=ChunkPos::from_world(p.x,p.z)==chunk;
            if !same&&obs.natural_chunk_allowed!=Some(true){
                trace.result=Err(if obs.natural_chunk_allowed.is_none(){Refusal::Unknown}else{Refusal::Chunk}.into());report.traces.push(trace);continue;
            }
            let observed=biome(p);
            if selected_group.is_none(){
                // In Java, the first spatially admissible candidate picks
                // a category row. Outside this exact river profile we cannot
                // perform that weighted draw, so end this diagnostic pack.
                if observed!=Biome::River{trace.result=Err(PlanRefusal::NonRiver);report.traces.push(trace);break;}
                let selection=match d.selection{Some(s)=>s,None=>{trace.result=Err(PlanRefusal::MissingSelection);report.traces.push(trace);break;}};
                if cat.reduced_water_ambient("river"){
                    let Some(r)=selection.reduced_roll else{trace.result=Err(PlanRefusal::MissingSelection);report.traces.push(trace);break;};
                    if !valid_float(r){return Err(PlanRefusal::InvalidDraw);}
                    if r<0.98f32{trace.result=Err(PlanRefusal::ReducedWaterAmbient);report.traces.push(trace);break;}
                }else if selection.reduced_roll.is_some(){
                    trace.result=Err(PlanRefusal::UnexpectedReductionDraw);report.traces.push(trace);break;
                }
                let (species,count)=cat.draw("river",selection.weight_roll,selection.group_roll).ok_or(PlanRefusal::InvalidDraw)?;
                if species!=FishSpecies::Salmon{return Err(PlanRefusal::NonRiver);}
                report.selections+=1;selected_group=Some(count);trace.selected_group=selected_group;
                // Do not restart at index zero. Even if count is now less
                // than the current index, Java still tests this candidate.
                limit=count as usize;
            }
            // Final distance runs after the weighted draw, not before.
            if distance>MAX_PLAYER_DISTANCE_SQ{
                trace.result=Err(Refusal::Distance.into());report.traces.push(trace);continue;
            }
            if observed!=Biome::River{
                trace.result=Err(PlanRefusal::NonRiver);report.traces.push(trace);continue;
            }
            if obs.inside_border!=Some(true){
                trace.result=Err(if obs.inside_border.is_none(){Refusal::Unknown}else{Refusal::Border}.into());report.traces.push(trace);continue;
            }
            if let Err(e)=cat.geometry(w,"river",FishSpecies::Salmon,p){
                trace.result=Err(e.into());report.traces.push(trace);continue;
            }
            if obs.collision_clear!=Some(true){
                trace.result=Err(if obs.collision_clear.is_none(){Refusal::Unknown}else{Refusal::Collision}.into());report.traces.push(trace);continue;
            }
            // Conservative diagnostic safeguard, not a claim that Java
            // prohibits every same-cell entity placement.
            if report.positions.iter().any(|r|r.position==p){
                trace.result=Err(PlanRefusal::DuplicatePosition);report.traces.push(trace);continue;
            }
            let count=selected_group.expect("selected above");
            let leader=*first.get_or_insert(p);
            report.positions.push(PlannedPosition{position:p,pack:pack_i as u8,requested_group:count,first_in_pack:leader});
            report.traces.push(trace);
            if report.positions.len()>=CLUSTER_LIMIT{
                report.cluster_limit_reached=true;return Ok(report);
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::block::{WATER,STONE};
    fn catalog()->FishSpawnCatalog{super::super::parse_catalog(super::super::tests::pieces()).unwrap()}
    fn sea()->i32{crate::generation::SEA_LEVEL}
    fn fixture()->(World,ChunkPos,StartDraws){
        let mut w=World::new(7);let chunk=ChunkPos::from_world(36,36);
        for x in 32..48{for z in 32..48{for y in sea()-3..=sea()+1{w.set_block_quiet(IVec3::new(x,y,z),WATER);}}}
        (w,chunk,StartDraws{x:4,z:4,y:(sea()-2)as u16})
    }
    fn facts()->InitialEvidence<'static>{InitialEvidence{scheduled_chunk:Some(true),friendly_enabled:Some(true),
        spawnable_chunks:Some(289),counted_water_ambient:Some(19),near_player_counts:Some(&[19]),shared_spawn:Some(IVec3::new(0,127,0))}}
    fn observation(p:IVec3,distance:f64)->CandidateEvidence{CandidateEvidence{
        nearest_player:Some([f64::from(p.x)+0.5+distance,f64::from(p.y),f64::from(p.z)+0.5]),natural_chunk_allowed:None,inside_border:Some(true),collision_clear:Some(true)
    }}
    fn selection(group_roll:u8)->Option<SelectionDraws>{Some(SelectionDraws{reduced_roll:Some(0.98),weight_roll:0,group_roll})}
    #[test]
    fn salmon_plan_pack_order_group_replacement_and_cluster(){
        let cat=catalog();let (w,chunk,start)=fixture();let before=crate::save::world_to_bytes(&w);let chunks=w.chunk_count();
        assert!(cat.reduced_water_ambient("river")&&cat.reduced_water_ambient("frozen_river"));
        let mut packs=[PackDraws::default();PACKS];
        packs[0].initial_roll=0.99;
        packs[0].positions[0]=PositionDraws{plus_x:1,..Default::default()};
        packs[0].positions[1]=PositionDraws{plus_x:1,selection:selection(2),..Default::default()};
        packs[0].positions[2]=PositionDraws{plus_x:1,..Default::default()};
        packs[1].initial_roll=0.25;
        packs[1].positions[0]=PositionDraws{plus_z:1,selection:selection(2),..Default::default()};
        packs[1].positions[1]=PositionDraws{plus_x:1,..Default::default()};
        packs[1].positions[2]=PositionDraws{plus_x:1,..Default::default()};
        packs[2].initial_roll=1.0; // invalid if reached; cluster must stop first.
        let report=plan_with_biomes(&w,&cat,chunk,start,packs,facts(),&mut |p,_|{
            observation(p,if p.x==37&&p.z==36{10.}else{30.})
        },|_|Biome::River).unwrap();
        assert_eq!(report.start,IVec3::new(36,sea()-2,36));assert_eq!(report.traces.len(),6);
        assert_eq!(report.positions.len(),5);assert!(report.cluster_limit_reached);assert_eq!(report.packs_started,2);assert_eq!(report.selections,2);
        assert_eq!(report.traces[0].result,Err(Refusal::Distance.into()));assert_eq!(report.traces[0].selected_group,None);
        assert_eq!(report.traces[1].selected_group,Some(3));
        assert_eq!(report.positions.iter().map(|p|(p.pack,p.position.x,p.position.z)).collect::<Vec<_>>(),
            [(0,38,36),(0,39,36),(1,36,37),(1,37,37),(1,38,37)]);
        assert_eq!(report.positions[1].first_in_pack,report.positions[0].position);assert_eq!(report.positions[4].first_in_pack,report.positions[2].position);
        assert_eq!(w.chunk_count(),chunks);assert_eq!(crate::save::world_to_bytes(&w),before);
        println!("SALMON_PLAN_PACK_OK packs=2 traces=6 selected=2 cluster=5 initial_cap19=not_clipped groups=2_3 same_y=1 save=exact chunks=unchanged");
    }
    #[test]
    fn salmon_plan_reduced_veto_after_selection_distance_and_late_group(){
        let cat=catalog();let (w,chunk,start)=fixture();
        let mut packs=[PackDraws::default();PACKS];packs[0].initial_roll=0.75;
        packs[0].positions[0]=PositionDraws{plus_x:1,selection:Some(SelectionDraws{reduced_roll:Some(0.9799),weight_roll:255,group_roll:255}),..Default::default()};
        let report=plan_with_biomes(&w,&cat,chunk,start,packs,facts(),&mut |p,_|observation(p,30.),|_|Biome::River).unwrap();
        assert_eq!(report.traces.len(),1);assert_eq!(report.traces[0].result,Err(PlanRefusal::ReducedWaterAmbient));assert!(report.positions.is_empty());assert_eq!(report.selections,0);
        packs[0].positions[0]=PositionDraws{plus_x:1,selection:selection(1),..Default::default()};
        packs[0].positions[1]=PositionDraws{plus_x:1,..Default::default()};
        let report=plan_with_biomes(&w,&cat,chunk,start,packs,facts(),&mut |p,_|observation(p,if p.x==37{65.}else{30.}),|_|Biome::River).unwrap();
        assert_eq!(report.traces.len(),2);assert_eq!(report.traces[0].selected_group,Some(2));assert_eq!(report.traces[0].result,Err(Refusal::Distance.into()));assert_eq!(report.positions.len(),1);
        packs[0].initial_roll=0.99;
        packs[0].positions[0]=PositionDraws{plus_x:1,..Default::default()};
        packs[0].positions[1]=PositionDraws{plus_x:1,..Default::default()};
        packs[0].positions[2]=PositionDraws{plus_x:1,selection:selection(0),..Default::default()};
        let report=plan_with_biomes(&w,&cat,chunk,start,packs,facts(),&mut |p,_|observation(p,if p.x<39{10.}else{30.}),|_|Biome::River).unwrap();
        assert_eq!(report.traces.len(),3);assert_eq!(report.positions.len(),1);assert_eq!(report.traces[2].selected_group,Some(1));
        assert_eq!(report.positions[0].position.x,39);
        // A changed reduction tag on only one river prevents equivalence.
        let mut pieces=super::super::tests::pieces();
        pieces.iter_mut().find(|(p,_)|p==super::super::REDUCED).unwrap().1=br#"{"values":["minecraft:river"]}"#.to_vec();
        let unequal=super::super::parse_catalog(pieces).unwrap();assert!(unequal.river_profile(Biome::River).is_none());
        println!("SALMON_PLAN_ORDER_OK veto=0.98 threshold_pass=1 far_after_select=1 late_group1_attempt3=1 tag_mismatch=refused");
    }
    #[test]
    fn salmon_plan_start_height_cold_chunk_and_unknown_gates(){
        let cat=catalog();let (mut w,chunk,_)=fixture();let (ox,oz)=chunk.origin();
        let x=ox+15;let z=oz+4;let top=WORLD_HEIGHT-3;
        w.set_block_quiet(IVec3::new(x,top,z),STONE);
        assert_eq!(start_position(&w,chunk,StartDraws{x:15,z:4,y:(top+1)as u16}).unwrap().y,top+1);
        assert_eq!(start_position(&w,chunk,StartDraws{x:15,z:4,y:(top+2)as u16}),Err(PlanRefusal::InvalidDraw));
        assert_eq!(start_position(&w,chunk,StartDraws{x:15,z:4,y:top as u16}),Err(PlanRefusal::StartSolidOrUnknown));
        assert_eq!(start_position(&w,chunk,StartDraws{x:15,z:4,y:0}),Err(PlanRefusal::StartOutsideWorld));
        let missing=ChunkPos::from_world(x+5,z);assert!(!w.contains_chunk(missing));
        let mut packs=[PackDraws::default();PACKS];packs[0].initial_roll=0.25;
        packs[0].positions[0]=PositionDraws{plus_x:5,..Default::default()};
        let start=StartDraws{x:15,z:4,y:(sea()-2)as u16};
        let before=crate::save::world_to_bytes(&w);let n=w.chunk_count();let mut observed=0;let mut callbacks=0;
        let report=plan_with_biomes(&w,&cat,chunk,start,packs,facts(),&mut |p,_|{callbacks+=1;observation(p,30.)},|_|{observed+=1;Biome::River}).unwrap();
        assert_eq!(report.traces.len(),1);assert_eq!(report.traces[0].result,Err(Refusal::Unknown.into()));assert!(report.positions.is_empty());
        assert_eq!((observed,callbacks),(0,0));assert_eq!(w.chunk_count(),n);assert_eq!(crate::save::world_to_bytes(&w),before);
        let mut bad=facts();bad.counted_water_ambient=Some(20);
        assert!(matches!(plan_with_biomes(&w,&cat,chunk,start,packs,bad,&mut |_,_|panic!(),|_|panic!()),Err(PlanRefusal::Gate(Refusal::Cap))));
        let mut bad=facts();bad.scheduled_chunk=None;
        assert!(matches!(plan_with_biomes(&w,&cat,chunk,start,packs,bad,&mut |_,_|panic!(),|_|panic!()),Err(PlanRefusal::Gate(Refusal::Unknown))));
        println!("SALMON_PLAN_RESIDENT_OK heightmap=top_plus1 start0=refused solid=refused cold_chunk=refused callback=0 biome_reads=0 cap=refused unknown=refused save=exact");
    }
    #[test]
    fn salmon_plan_real_observed_river_label(){
        let cat=catalog();let seed=0;
        // Known generated river corridor. F3's actual deterministic label,
        // never a climate guess. Only fixture water cells are edited.
        let (x,z)=(-304..=-240).flat_map(|z|(-468..=-404).map(move|x|(x,z)))
            .find(|&(x,z)|biome_at(seed,x,z)==Biome::River).expect("corredor de rio conhecido");
        let chunk=ChunkPos::from_world(x,z);let mut w=World::new(seed);
        for y in sea()-3..=sea()+1{w.set_block_quiet(IVec3::new(x,y,z),WATER);}
        let start=StartDraws{x:x.rem_euclid(16)as u8,z:z.rem_euclid(16)as u8,y:(sea()-2)as u16};
        let mut packs=[PackDraws::default();PACKS];packs[0].initial_roll=0.25;
        packs[0].positions[0]=PositionDraws{selection:selection(0),..Default::default()};
        let count=w.chunk_count();let report=plan_river_salmon_diagnostic(&w,&cat,chunk,start,packs,facts(),|p,_|observation(p,30.)).unwrap();
        assert_eq!(report.positions.len(),1);assert_eq!(report.positions[0].position,IVec3::new(x,sea()-2,z));assert_eq!(w.chunk_count(),count);
        println!("SALMON_PLAN_RIVER_OK observed=1 planned=1 spawn=0 seed={seed} x={x} z={z} chunks=unchanged");
    }
}
