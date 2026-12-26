//! Selected physical native Ocelot goal adapter. Source Mob cadence gate
//! 52008258362: tickCount+transient entity id parity, after first tick.
//! The engine performs bounded direct resident ground movement. This does
//! not implement Java path selection, implicit swimming or other goals.
use crate::{math::{IVec3,Vec3},mobs::{Mob,MobKind},ocelot_goal::{self,Temptation,Target},ocelot_contract,world::World,vehicle,block};
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum Event{Idle,Tempted,Fleeing,Blocked,Refused,ClockGap}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Session{pub id:u64,pub last:u64,pub transient_id:i32,pub evaluations:u64,pub goal:Temptation}
impl Session{
    pub(crate) fn new(id:u64,world_tick:u64,transient_id:i32)->Self{Self{id,last:world_tick,transient_id,evaluations:0,goal:Temptation::new(id,0)}}
    pub(crate) fn due(self,age:u64)->bool{age<=1||((age&1)+(self.transient_id as u64&1))%2==0}
    pub(crate) fn tick_goal(&mut self,m:&mut Mob,tick:u64,target:Option<Target>)->Result<Option<ocelot_goal::Event>,Event>{
        if m.id!=self.id||m.kind!=MobKind::Ocelot||m.health<=0.||!m.health.is_finite()||!vehicle::finite(m.pos){return Err(Event::Refused);}
        if self.last.checked_add(1)!=Some(tick){return Err(Event::ClockGap);}
        self.last=tick;m.ocelot_age_ticks=m.ocelot_age_ticks.saturating_add(1);
        if self.due(m.ocelot_age_ticks){self.evaluations=self.evaluations.saturating_add(1);Ok(Some(self.goal.evaluate(m,self.evaluations,target)))}else{Ok(None)}
    }
    pub(crate) fn click_context(self,m:&Mob,p:Target,creative:bool)->Option<ocelot_contract::UseContext>{self.goal.click_context(m,p,creative)}
}
pub(crate) fn ground_check_body(w:&World,p:Vec3,half:f32,height:f32,mut active:impl FnMut(IVec3)->bool)->bool{
    if !vehicle::finite(p)||!half.is_finite()||!height.is_finite()||half<=0.||height<=0.{return false;}
    let bounds=vehicle::body(p,half,height);let min=bounds.min.block_pos();let max=(bounds.max-Vec3::new(0.0001,0.0001,0.0001)).block_pos();
    let below=IVec3::new(p.x.floor()as i32,(p.y-0.05).floor()as i32,p.z.floor()as i32);
    if !active(below)||!w.is_resident(below)||!w.is_solid(below)||block::fluid_info(w.get_block(below)).is_some(){return false;}
    for y in min.y..=max.y{for z in min.z..=max.z{for x in min.x..=max.x{
        let q=IVec3::new(x,y,z);if !active(q)||!w.is_resident(q)||block::fluid_info(w.get_block(q)).is_some(){return false;}
    }}}
    !vehicle::blocked(w,bounds,true)
}
#[test]
fn ocelot_ground_actual_native_approach_trust_and_avoid_wall_no_teleport(){
    use crate::{chunk::ChunkPos,block::{STONE,AIR},item::{ItemRegistry,Inventory,ItemStack,ITEM_COD},ocelot_contract::UseResult};
    let mut w=World::new(935);w.generate_area(ChunkPos::new(0,0),1);
    for z in 1..=23{for x in 1..=23{for y in 219..223{w.set_block_quiet(IVec3::new(x,y,z),if y==219{STONE}else{AIR});}}}
    let origin=Vec3::new(6.5,220.,7.5);
    let mut m=Mob::new_selected_ocelot(origin,931001).unwrap();
    let mut s=Session::new(m.id,0,12);let mut target=Target{pos:Vec3::new(12.5,220.,7.5),yaw_deg:0.,pitch_deg:0.,primary:Some(ITEM_COD),secondary:None,targetable:true};
    assert_eq!(m.tick_selected_ocelot_ground(&w,&mut s,2,Some(target),|_|true),Event::ClockGap);assert_eq!(m.pos,origin);assert_eq!(m.ocelot_age_ticks,0);
    for tick in 1..=100{
        let old=m.pos;let e=m.tick_selected_ocelot_ground(&w,&mut s,tick,Some(target),|_|true);
        assert!(matches!(e,Event::Tempted|Event::Idle));assert!((m.pos-old).length()<0.11);
        if (target.pos-m.pos).length()<2.9{break;}
    }
    assert!(s.goal.running());assert!((m.pos-origin).length()>3.0);assert!(m.ocelot_age_ticks>0);assert_eq!(s.evaluations,1+m.ocelot_age_ticks/2);
    let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,1));
    let ctx=s.click_context(&m,target,false).unwrap();assert_eq!(m.ocelot_held_interact(&mut inv,&reg,ctx,|_|Some(0)),UseResult::TrustAttempt{success:true,debited:true});
    assert!(m.ocelot_trusting);target.yaw_deg=90.;target.pos.x+=0.2;
    for _ in 0..4{let tick=s.last+1;let _=m.tick_selected_ocelot_ground(&w,&mut s,tick,Some(target),|_|true);}
    assert!(s.goal.running());assert!(m.ocelot_trusting);
    let mut other=Mob::new_selected_ocelot(origin,931003).unwrap();let mut away=Session::new(other.id,0,13);
    target.primary=None;target.pos=origin+Vec3::new(2.,0.,0.);
    for y in 220..223{for z in 6..=8{w.set_block_quiet(IVec3::new(5,y,z),STONE);}}
    let mut blocked=false;
    for tick in 1..40{
        let old=other.pos;let e=other.tick_selected_ocelot_ground(&w,&mut away,tick,Some(target),|_|true);
        assert!((other.pos-old).length()<0.21);if e==Event::Blocked{blocked=true;break;}assert_eq!(e,Event::Fleeing);
    }
    assert!(blocked);assert!(other.pos.x<origin.x&&other.pos.x>5.);assert!(!other.ocelot_trusting);
    let chunks=w.chunk_count();let p=other.pos;let tick=away.last+1;
    assert_eq!(other.tick_selected_ocelot_ground(&w,&mut away,tick,Some(target),|_|false),Event::Blocked);assert_eq!(other.pos,p);assert_eq!(w.chunk_count(),chunks);
    println!("OCELOT_GROUND_OK source_parity=1 actual_tick_count=1 actual_move_to_fish=1 click_after_running=1 trust=1 no_fake_cat=1 avoid_wall=1 no_teleport=1 no_load=1");
}
