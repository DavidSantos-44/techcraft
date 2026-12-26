//! Selected tree-perch subgoal of native parrots. Java 1.21.1 facts:
//! 52004752390, 52007167561: bounded 3 horizontal/6 vertical, support
//! LeavesBlock or LOGS, BlockPos iteration. This is a resident mapped
//! block subset and direct collision adapter, not Java pathfinder parity.
//! Caller selects the tree branch, and other wander/water goals remain
//! separate. No natural/ordinary activation or random reroll.
use crate::{block::{self,BlockId},math::{IVec3,Vec3},mobs::{Mob,MobKind},world::World,vehicle,chunk::WORLD_HEIGHT};
pub(crate) const SEARCH_HORIZONTAL:i32=3;
pub(crate) const SEARCH_VERTICAL:i32=6;
pub(crate) fn support(id:BlockId)->bool{
    use crate::block::*;
    matches!(id,LOG|OAK_LOG_X|OAK_LOG_Z|STRIPPED_OAK_X|STRIPPED_OAK_Y|STRIPPED_OAK_Z|SPRUCE_LOG|JUNGLE_LOG|ACACIA_LOG|DARK_OAK_LOG|CRIMSON_STEM|
        LEAVES|SPRUCE_LEAVES|JUNGLE_LEAVES|ACACIA_LEAVES|DARK_OAK_LEAVES)||id==crate::betula::LOG||id==crate::betula::LEAVES
}
pub(crate) fn bottom_center(p:IVec3)->Vec3{Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)}
pub(crate) fn valid_tree_pos(w:&World,p:IVec3,mut active:impl FnMut(IVec3)->bool)->bool{
    if p.y<=0||p.y>=WORLD_HEIGHT-1{return false;}
    let below=p+IVec3::new(0,-1,0);let above=p+IVec3::new(0,1,0);
    if ![below,p,above].into_iter().all(|at|active(at)&&w.is_resident(at)){return false;}
    support(w.get_block(below))&&w.get_block(p)==block::AIR&&w.get_block(above)==block::AIR
        &&!vehicle::blocked(w,vehicle::body(bottom_center(p),0.25,0.9),true)
}
pub(crate) fn tree_pos(w:&World,m:&Mob,mut active:impl FnMut(IVec3)->bool)->Option<IVec3>{
    if m.kind!=MobKind::Parrot||!m.health.is_finite()||m.health<=0.||!vehicle::finite(m.pos)||!active(m.pos.block_pos())||!w.is_resident(m.pos.block_pos()){return None;}
    let start=m.pos.block_pos();
    // X fastest, then Y, then Z, with saturated bounds to prevent
    // malformed entity coordinates from creating an unbounded search.
    for z in start.z.saturating_sub(SEARCH_HORIZONTAL)..=start.z.saturating_add(SEARCH_HORIZONTAL){
        for y in start.y.saturating_sub(SEARCH_VERTICAL).max(1)..=start.y.saturating_add(SEARCH_VERTICAL).min(WORLD_HEIGHT-2){
            for x in start.x.saturating_sub(SEARCH_HORIZONTAL)..=start.x.saturating_add(SEARCH_HORIZONTAL){
                let p=IVec3::new(x,y,z);if p!=start&&valid_tree_pos(w,p,&mut active){return Some(p);}
            }
        }
    }
    None
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Event{Idle,Started,Moved,Arrived,Blocked,ClockGap,Refused}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Perch{pub id:u64,pub last:u64,pub target:Option<IVec3>}
impl Perch{
    pub(crate) fn new(id:u64,last:u64)->Self{Self{id,last,target:None}}
    pub(crate) fn begin(&mut self,w:&World,m:&Mob,chosen_tree_branch:bool,active:impl FnMut(IVec3)->bool)->Event{
        if m.kind!=MobKind::Parrot||m.id!=self.id||m.health<=0.||m.parrot_tamed||m.parrot_sitting{return Event::Refused;}
        if self.target.is_some()||!chosen_tree_branch{return Event::Idle;}
        let Some(p)=tree_pos(w,m,active)else{return Event::Idle;};self.target=Some(p);Event::Started
    }
}
#[test]
fn parrot_perch_selected_real_tree_and_body_bounds_collision_no_load(){
    use crate::{chunk::ChunkPos,block::{AIR,STONE,JUNGLE_LOG,JUNGLE_LEAVES},mobs::MobState};
    let mut w=World::new(925);w.generate_area(ChunkPos::new(0,0),1);
    for z in 2..=16{for x in 2..=16{for y in 210..=235{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let mut m=Mob::new_selected_parrot(Vec3::new(8.5,220.,8.5),912001,|_|Some(2)).unwrap();
    let origin=m.pos;let p=IVec3::new(11,222,8);let below=p+IVec3::new(0,-1,0);
    w.set_block_quiet(below,JUNGLE_LOG);
    let outside=IVec3::new(12,214,5);w.set_block_quiet(outside+IVec3::new(0,-1,0),JUNGLE_LEAVES);
    assert_eq!(tree_pos(&w,&m,|_|true),Some(p));
    w.set_block_quiet(p+IVec3::new(0,1,0),STONE);assert!(tree_pos(&w,&m,|_|true).is_none());w.set_block_quiet(p+IVec3::new(0,1,0),AIR);
    w.set_block_quiet(below,JUNGLE_LEAVES);assert_eq!(tree_pos(&w,&m,|_|true),Some(p));
    w.set_block_quiet(below,JUNGLE_LOG);
    let chunks=w.chunk_count();assert!(tree_pos(&w,&m,|q|q.x<10).is_none());assert_eq!(w.chunk_count(),chunks);
    let mut state=Perch::new(m.id,0);assert_eq!(state.begin(&w,&m,false,|_|panic!("no tree branch")),Event::Idle);
    assert_eq!(state.begin(&w,&m,true,|_|true),Event::Started);assert_eq!(state.target,Some(p));
    assert_eq!(m.tick_selected_parrot_perch(&w,&mut state,2,|_|true),Event::ClockGap);assert_eq!(m.pos,origin);
    let mut arrived=false;
    for tick in 1..100{
        let old=m.pos;let e=m.tick_selected_parrot_perch(&w,&mut state,tick,|_|true);
        assert!((m.pos-old).length()<=0.45);
        if e==Event::Arrived{arrived=true;break;}
        assert_eq!(e,Event::Moved);
    }
    assert!(arrived);assert!((m.pos-bottom_center(p)).length()<0.025);assert_eq!(m.state,MobState::Idle);
    let mut m=Mob::new_selected_parrot(origin,912003,|_|Some(2)).unwrap();let mut state=Perch::new(m.id,0);
    assert_eq!(state.begin(&w,&m,true,|_|true),Event::Started);
    for y in 219..=225{for z in 7..=9{w.set_block_quiet(IVec3::new(9,y,z),STONE);}}
    let mut blocked=false;
    for tick in 1..40{
        let e=m.tick_selected_parrot_perch(&w,&mut state,tick,|_|true);
        if e==Event::Blocked{blocked=true;break;}
    }
    assert!(blocked);assert!(m.pos.x<9.);assert!(state.target.is_none());assert_eq!(w.chunk_count(),chunks);
    m.parrot_tamed=true;assert_eq!(state.begin(&w,&m,true,|_|panic!("owner owns movement")),Event::Refused);
    println!("PARROT_PERCH_CORE_OK real_tree=1 mapped_logs_leaves=1 bounded_3_6=1 open_two_blocks=1 native_motion=1 no_teleport=1 collision=1 no_load=1 no_reroll=1");
}
