//! Read-only evaluation of one oriented Java 1.21.1 iron-golem pattern.
//! Also reproduces search order over fully resident, representable positions.
//! Does NOT load chunks, consume, spawn,
//! alter AI, or serialize origin. Residency unknown is not air.
use crate::{block::{self,BlockId},math::IVec3,world::World};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Origin{Natural,PlayerCreated}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TargetType{Player,Creeper,Other}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TargetGate{Excluded,RequiresBaseRules}
/// Exact Java type exclusion only, not a complete goal/anger decision.
pub fn target_gate(origin:Origin,target:TargetType)->TargetGate{
    if target==TargetType::Creeper||(origin==Origin::PlayerCreated&&target==TargetType::Player){
        TargetGate::Excluded
    }else{TargetGate::RequiresBaseRules}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Candidate{
    /// All nine cells of the full pattern; no event ordering claim.
    pub cells:[IVec3;9],
    /// Five non-air materials (head + four iron).
    pub materials:[IVec3;5],
    pub bottom_center:IVec3,
    /// Exact observed Java coordinate, retained in f64.
    pub spawn:[f64;3],
    pub yaw:f32,
    pub pitch:f32,
    pub origin:Origin,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Evaluation{InvalidBasis,OutOfBounds,MissingResident,NoMatch,Match(Candidate)}
pub const CARDINALS:[IVec3;6]=[IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,1,0),IVec3::new(0,-1,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)];
fn orthogonal(a:IVec3,b:IVec3)->bool{
    CARDINALS.contains(&a)&&CARDINALS.contains(&b)&&a.x*b.x+a.y*b.y+a.z*b.z==0
}
fn cell(head:IVec3,up:IVec3,across:IVec3,row:i32,col:i32)->Option<IVec3>{
    Some(IVec3::new(head.x.checked_add(across.x*col-up.x*row)?,
        head.y.checked_add(across.y*col-up.y*row)?,head.z.checked_add(across.z*col-up.z*row)?))
}
fn is_head(id:BlockId)->bool{
    (block::CARVED_PUMPKIN_FIRST.0..=block::JACK_O_LANTERN_LAST.0).contains(&id.0)
}
/// The exact full depth-1 pattern (~ air, ^ carved/jack, # iron):
/// ~^~
/// ###
/// ~#~
/// Evaluates this candidate only, without assuming engine search order.
pub fn evaluate(world:&World,head:IVec3,up:IVec3,across:IVec3)->Evaluation{
    if !orthogonal(up,across){return Evaluation::InvalidBasis;}
    let mut cells=[head;9];let mut unknown=false;
    for row in 0..3{for col in -1..=1{
        let Some(at)=cell(head,up,across,row,col)else{return Evaluation::OutOfBounds;};
        if !(0..crate::chunk::WORLD_HEIGHT).contains(&at.y){return Evaluation::OutOfBounds;}
        let i=(row*3+col+1)as usize;cells[i]=at;
        if !world.is_resident(at){unknown=true;continue;}
        let id=world.get_block(at);
        let valid=match i{1=>is_head(id),3|4|5|7=>id==block::IRON_BLOCK,_=>id==block::AIR};
        if !valid{return Evaluation::NoMatch;}
    }}
    if unknown{return Evaluation::MissingResident;}
    let b=cells[7];
    Evaluation::Match(Candidate{cells,materials:[cells[1],cells[3],cells[4],cells[5],cells[7]],
        bottom_center:b,spawn:[f64::from(b.x)+0.5,f64::from(b.y)+0.05,f64::from(b.z)+0.5],yaw:0.,pitch:0.,origin:Origin::PlayerCreated})
}
/// Java Direction.values() order established against 1.21.1.
pub const JAVA_DIRECTIONS:[IVec3;6]=[
    IVec3::new(0,-1,0),IVec3::new(0,1,0),IVec3::new(0,0,-1),
    IVec3::new(0,0,1),IVec3::new(-1,0,0),IVec3::new(1,0,0)];
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct SnowCandidate{
    pub cells:[IVec3;3],
    pub bottom_center:IVec3,
    pub spawn:[f64;3],
    pub yaw:f32,
    pub pitch:f32,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Oriented<T>{
    pub anchor:IVec3,
    pub forward:IVec3,
    pub up:IVec3,
    pub candidate:T,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum PlacementSearch{
    NoTrigger,
    StalePlacement,
    MissingResident,
    UnsupportedBoundary,
    NoMatch,
    SnowFirst(Oriented<SnowCandidate>),
    Iron(Oriented<Candidate>),
}
fn head_type(id:BlockId)->Option<bool>{
    if !is_head(id){None}else{Some(id.0>=block::JACK_O_LANTERN_FIRST.0)}
}
fn cross(a:IVec3,b:IVec3)->IVec3{IVec3::new(a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x)}
fn shifted(at:IVec3,dx:i32,dy:i32,dz:i32)->Option<IVec3>{
    Some(IVec3::new(at.x.checked_add(dx)?,at.y.checked_add(dy)?,at.z.checked_add(dz)?))
}
fn snow_candidate(w:&World,anchor:IVec3,up:IVec3)->Result<Option<SnowCandidate>,PlacementSearch>{
    let mut cells=[anchor;3];let mut unknown=false;
    for row in 0..3{
        let Some(at)=shifted(anchor,-up.x*row,-up.y*row,-up.z*row)else{return Err(PlacementSearch::UnsupportedBoundary);};
        if !(0..crate::chunk::WORLD_HEIGHT).contains(&at.y){return Err(PlacementSearch::UnsupportedBoundary);}
        cells[row as usize]=at;
        if !w.is_resident(at){unknown=true;continue;}
        let id=w.get_block(at);
        if !(if row==0{is_head(id)}else{id==block::SNOW_BLOCK}){return Ok(None);}
    }
    if unknown{return Err(PlacementSearch::MissingResident);}
    let b=cells[2];
    Ok(Some(SnowCandidate{cells,bottom_center:b,spawn:[f64::from(b.x)+0.5,f64::from(b.y)+0.05,f64::from(b.z)+0.5],yaw:0.,pitch:0.}))
}
/// Read-only exact Java order in resident/engine-height scope:
/// block-type placement trigger; snow before iron; positive 3×3×3
/// anchor cube X fastest; Direction.values forward outer, up inner.
/// An earlier potential unknown candidate vetoes later selection, rather
/// than asserting absence or synchronously loading terrain. No spawn.
pub fn search_placement(w:&World,placed:IVec3,previous:BlockId,new:BlockId)->PlacementSearch{
    let Some(next_type)=head_type(new)else{return PlacementSearch::NoTrigger;};
    if head_type(previous)==Some(next_type){return PlacementSearch::NoTrigger;}
    if !w.is_resident(placed){return PlacementSearch::MissingResident;}
    if w.get_block(placed)!=new{return PlacementSearch::StalePlacement;}
    for snow in [true,false]{
        // BlockPos.betweenClosed indexes x%3, (index/3)%3, index/9.
        for z in 0..3{for y in 0..3{for x in 0..3{
            let Some(anchor)=shifted(placed,x,y,z)else{return PlacementSearch::UnsupportedBoundary;};
            for forward in JAVA_DIRECTIONS{for up in JAVA_DIRECTIONS{
                if !orthogonal(forward,up){continue;}
                if snow{
                    match snow_candidate(w,anchor,up){
                        Ok(Some(candidate))=>return PlacementSearch::SnowFirst(Oriented{anchor,forward,up,candidate}),
                        Ok(None)=>{},Err(e)=>return e,
                    }
                }else{
                    let across=cross(forward,up);
                    let Some(head)=shifted(anchor,across.x,across.y,across.z)else{return PlacementSearch::UnsupportedBoundary;};
                    match evaluate(w,head,up,across){
                        Evaluation::Match(candidate)=>return PlacementSearch::Iron(Oriented{anchor,forward,up,candidate}),
                        Evaluation::NoMatch=>{},
                        Evaluation::MissingResident=>return PlacementSearch::MissingResident,
                        Evaluation::OutOfBounds|Evaluation::InvalidBasis=>return PlacementSearch::UnsupportedBoundary,
                    }
                }
            }}
        }}}
    }
    PlacementSearch::NoMatch
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::chunk::{Chunk,ChunkPos};
    fn fixture(head:IVec3,up:IVec3,across:IVec3,head_id:BlockId)->World{
        let mut w=World::new(12101);
        for row in 0..3{for col in -1..=1{
            let p=cell(head,up,across,row,col).unwrap();let i=(row*3+col+1)as usize;
            let id=match i{1=>head_id,3|4|5|7=>block::IRON_BLOCK,_=>block::AIR};
            w.set_block_quiet(p,id);
        }}
        w
    }
    #[test]
    fn golem_exact_candidate_geometry_residency_and_origin_exclusion(){
        let head=IVec3::new(8,150,8);let mut cases=0;
        for up in CARDINALS{for across in CARDINALS{
            if !orthogonal(up,across){continue;}
            for id in block::CARVED_PUMPKIN_FIRST.0..=block::JACK_O_LANTERN_LAST.0{
                let mut w=fixture(head,up,across,BlockId(id));let frozen=w.chunk(ChunkPos::new(0,0)).unwrap().blocks().to_vec();
                let Evaluation::Match(p)=evaluate(&w,head,up,across)else{panic!("geometry {up:?} {across:?} head {id}")};
                let bottom=cell(head,up,across,2,0).unwrap();assert_eq!(p.bottom_center,bottom);
                assert_eq!(p.spawn,[f64::from(bottom.x)+0.5,f64::from(bottom.y)+0.05,f64::from(bottom.z)+0.5]);
                assert_eq!((p.yaw,p.pitch,p.origin),(0.,0.,Origin::PlayerCreated));
                assert_eq!(p.materials.iter().filter(|&&c|w.get_block(c)==block::IRON_BLOCK).count(),4);
                assert_eq!(p.cells.iter().filter(|&&c|w.get_block(c)==block::AIR).count(),4);
                assert_eq!(w.chunk(ChunkPos::new(0,0)).unwrap().blocks(),frozen.as_slice());
                for i in [0usize,2,6,8]{w.set_block_quiet(p.cells[i],block::STONE);assert_eq!(evaluate(&w,head,up,across),Evaluation::NoMatch);w.set_block_quiet(p.cells[i],block::AIR);}
                for i in [3usize,4,5,7]{w.set_block_quiet(p.cells[i],block::GOLD_BLOCK);assert_eq!(evaluate(&w,head,up,across),Evaluation::NoMatch);w.set_block_quiet(p.cells[i],block::IRON_BLOCK);}
                w.set_block_quiet(head,block::PUMPKIN);assert_eq!(evaluate(&w,head,up,across),Evaluation::NoMatch);
                cases+=1;
            }
        }}
        assert_eq!(cases,192); // oriented candidate tests, not server selector order
        let h=IVec3::new(15,150,8);let up=IVec3::new(0,1,0);let across=IVec3::new(1,0,0);
        let mut w=fixture(h,up,across,block::CARVED_PUMPKIN_FIRST);
        let _=w.remove_chunk(ChunkPos::new(1,0));let count=w.chunk_count();
        assert_eq!(evaluate(&w,h,up,across),Evaluation::MissingResident);assert_eq!(w.chunk_count(),count);
        w.insert_chunk(Chunk::new(ChunkPos::new(1,0)));assert_eq!(evaluate(&w,h,up,across),Evaluation::NoMatch);
        w.set_block_quiet(IVec3::new(16,149,8),block::IRON_BLOCK);assert!(matches!(evaluate(&w,h,up,across),Evaluation::Match(_)));
        assert_eq!(evaluate(&w,h,up,up),Evaluation::InvalidBasis);
        assert_eq!(evaluate(&w,IVec3::new(i32::MAX,150,8),up,across),Evaluation::OutOfBounds);
        assert_eq!(target_gate(Origin::Natural,TargetType::Creeper),TargetGate::Excluded);
        assert_eq!(target_gate(Origin::PlayerCreated,TargetType::Creeper),TargetGate::Excluded);
        assert_eq!(target_gate(Origin::PlayerCreated,TargetType::Player),TargetGate::Excluded);
        assert_eq!(target_gate(Origin::Natural,TargetType::Player),TargetGate::RequiresBaseRules);
        assert_eq!(target_gate(Origin::PlayerCreated,TargetType::Other),TargetGate::RequiresBaseRules);
        println!("GOLEM_CREATION_CANDIDATE_OK oriented_head_cases=192 strict_air=1 four_iron=1 plain_head_refused=1 cold_pending=1 no_load=1 pose_exact=1 origin_exclusion=1 mutation=0 server_order=unclaimed runtime_spawn=0");
    }
    fn add_iron(w:&mut World,head:IVec3,up:IVec3,across:IVec3,head_id:BlockId){
        for row in 0..3{for col in -1..=1{
            let p=cell(head,up,across,row,col).unwrap();let i=(row*3+col+1)as usize;
            w.set_block_quiet(p,match i{1=>head_id,3|4|5|7=>block::IRON_BLOCK,_=>block::AIR});
        }}
    }
    fn iron(result:PlacementSearch)->Oriented<Candidate>{
        let PlacementSearch::Iron(found)=result else{panic!("expected iron, got {result:?}")};found
    }
    #[test]
    fn golem_exact_placement_order_snow_priority_and_nearby_head(){
        let at=IVec3::new(8,150,8);
        let up=IVec3::new(0,1,0);let down=IVec3::new(0,-1,0);let across=IVec3::new(1,0,0);
        let carved=block::CARVED_PUMPKIN_FIRST;
        let mut w=fixture(at,up,across,carved);
        add_iron(&mut w,IVec3::new(8,150,9),up,across,carved);
        let frozen=w.chunk(ChunkPos::new(0,0)).unwrap().blocks().to_vec();
        let found=iron(search_placement(&w,at,block::AIR,carved));
        assert_eq!(found.candidate.cells[1],at);
        assert_eq!((found.anchor,found.forward,found.up),(IVec3::new(9,150,8),IVec3::new(0,0,1),up));
        assert_eq!(w.chunk(ChunkPos::new(0,0)).unwrap().blocks(),frozen.as_slice());
        assert_eq!(search_placement(&w,at,BlockId(carved.0+1),carved),PlacementSearch::NoTrigger);
        assert_eq!(search_placement(&w,at,block::AIR,block::PUMPKIN),PlacementSearch::NoTrigger);
        assert_eq!(search_placement(&w,at,block::AIR,block::JACK_O_LANTERN_FIRST),PlacementSearch::StalePlacement);
        // A nearby full snow match wins before either iron pattern, even
        // though its anchor lies later in the positive cube.
        let sh=IVec3::new(10,151,10);
        w.set_block_quiet(sh,block::JACK_O_LANTERN_FIRST);
        w.set_block_quiet(IVec3::new(10,150,10),block::SNOW_BLOCK);
        w.set_block_quiet(IVec3::new(10,149,10),block::SNOW_BLOCK);
        let PlacementSearch::SnowFirst(s)=search_placement(&w,at,block::AIR,carved)else{panic!("snow priority")};
        assert_eq!((s.anchor,s.forward,s.up),(sh,IVec3::new(0,0,-1),up));
        assert_eq!(s.candidate.spawn,[10.5,149.05,10.5]);
        // Only block snow qualifies; a snow layer is not a substitute.
        w.set_block_quiet(IVec3::new(10,149,10),block::SNOW_LAYER);
        assert_eq!(iron(search_placement(&w,at,block::AIR,carved)).candidate.cells[1],at);
        // Head of the selected match need not be the placed block.
        let mut nearby=World::new(12101);
        nearby.set_block_quiet(at,carved);
        let other=IVec3::new(8,151,9);add_iron(&mut nearby,other,up,across,block::JACK_O_LANTERN_FIRST);
        let n=iron(search_placement(&nearby,at,block::AIR,carved));
        assert_ne!(n.candidate.cells[1],at);assert_eq!(n.candidate.cells[1],other);
        // Upside-down pattern is accepted as an oriented match; spawn is
        // the translated bottom-middle cell, not world's lower Y.
        let inverted=fixture(at,down,across,carved);
        let i=iron(search_placement(&inverted,at,block::AIR,carved));
        assert_eq!(i.up,down);assert_eq!(i.candidate.spawn,[8.5,152.05,8.5]);
        let cold=IVec3::new(15,150,8);let mut partial=World::new(12101);
        partial.set_block_quiet(cold,carved);let n=partial.chunk_count();
        assert_eq!(search_placement(&partial,cold,block::AIR,carved),PlacementSearch::MissingResident);assert_eq!(partial.chunk_count(),n);
        println!("GOLEM_CREATION_SEARCH_OK x_fastest=1 first_direction=1 snow_first=1 snow_layer_refused=1 nearby_head=1 inverted=1 same_type_no_trigger=1 stale_refused=1 cold_pending=1 mutation=0 runtime_spawn=0");
    }

}
