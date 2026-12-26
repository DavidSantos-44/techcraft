//! Native game-tick carrier: no render-dt advancement, no persistent random
//! ID used as runtime ID. The caller supplies actual target observations
//! and movement ownership. Terminal is an explicit one-time game receipt;
//! this module does not implement terrain, damage or drops.
use crate::creeper_fuse_native::{Fuse,Selector,Observation,Event,GoalReceipt};
#[derive(Clone,Copy,Debug)]
pub(crate) struct EntityTicks{runtime_id:i32,entity_tick:i32,last_completed:Option<u64>,goal:Selector}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Receipt{pub entity_tick:i32,pub event:Event,pub goal:GoalReceipt}
impl EntityTicks{
    pub(crate) fn new(runtime_id:i32)->Self{Self{runtime_id,entity_tick:0,last_completed:None,goal:Selector::default()}}
    pub(crate) fn runtime_id(self)->i32{self.runtime_id}
    pub(crate) fn entity_tick(self)->i32{self.entity_tick}
    pub(crate) fn movement_owned(self)->bool{self.goal.running()}
    pub(crate) fn step(&mut self,fuse:&mut Fuse,powered:bool,completed_tick:u64,current:Option<Observation>,cached:Option<Observation>,
        move_enabled:bool,can_claim:bool)->Option<Receipt>{
        // A resident entity may be absent for many world ticks; never
        // backfill unloaded time. A duplicate/backward token does nothing.
        if self.last_completed.is_some_and(|old|completed_tick<=old){return None;}
        self.last_completed=Some(completed_tick);
        self.entity_tick=self.entity_tick.wrapping_add(1);
        let event=fuse.before_ai(powered);
        let goal=if matches!(event,Event::Terminal{..}|Event::AlreadyTerminal){GoalReceipt::default()}else{
            self.goal.after_pre_ai(fuse,self.entity_tick,self.runtime_id,move_enabled,can_claim,current,|id|cached.filter(|obs|obs.identity==id))
        };
        Some(Receipt{entity_tick:self.entity_tick,event,goal})
    }
}
#[test]
fn creeper_entity_native_duplicate_active_tick_no_backfill(){
    let mut e=EntityTicks::new(17);let mut f=Fuse::default();let obs=Observation{identity:1,distance_sq:4.,visible:true};
    let r=e.step(&mut f,false,50,Some(obs),Some(obs),true,true).unwrap();assert!(r.goal.started&&r.goal.halt_navigation);
    assert_eq!(r.entity_tick,1);assert_eq!(r.event,Event::Silent);
    assert!(e.step(&mut f,false,50,Some(obs),Some(obs),true,true).is_none());
    assert!(e.step(&mut f,false,49,Some(obs),Some(obs),true,true).is_none());assert_eq!(f.ticks(),0);
    let r=e.step(&mut f,false,1000,Some(obs),Some(obs),true,true).unwrap();
    assert_eq!(r.entity_tick,2);assert_eq!(r.event,Event::Primed);assert_eq!(f.ticks(),1);
    let hidden=Observation{visible:false,..obs};
    assert_eq!(e.step(&mut f,false,1001,Some(hidden),Some(hidden),true,true).unwrap().event,Event::Silent);
    assert_eq!(f.ticks(),2);
    e.step(&mut f,false,1002,Some(hidden),Some(hidden),true,true).unwrap();assert_eq!(f.ticks(),1);
    println!("CREEPER_ENTITY_TICK_CORE_OK runtime_id=1 duplicate_refused=1 backward_refused=1 unloaded_no_backfill=1 pre_ai=1 cached_goal=1");
}
