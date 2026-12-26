//! Native game-tick carrier: no render-dt advancement, no persistent random
//! ID used as runtime ID. The caller supplies actual target observations
//! and movement ownership. Terminal is an explicit one-time game receipt;
//! this module does not implement terrain, damage or drops.
use crate::creeper_fuse_native::{Fuse,Selector,Observation,Event,GoalReceipt};
#[derive(Clone,Copy,Debug)]
pub(crate) struct EntityTicks{runtime_id:i32,entity_tick:i32,last_completed:Option<u64>,goal:Selector,
    #[cfg(feature="qa-creeper-ai-app")] nearest:crate::creeper_target_native::NearestPlayer,
    #[cfg(feature="qa-creeper-ai-app")] float:crate::creeper_float_native::FloatGoal,
    #[cfg(feature="qa-creeper-native-pursuit")] native_ai_selected:Option<Option<u64>>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Receipt{pub entity_tick:i32,pub event:Event,pub goal:GoalReceipt}
impl EntityTicks{
    pub(crate) fn new(runtime_id:i32)->Self{Self{runtime_id,entity_tick:0,last_completed:None,goal:Selector::default(),
        #[cfg(feature="qa-creeper-ai-app")] nearest:crate::creeper_target_native::NearestPlayer::new(16.).expect("constructor follow range"),
        #[cfg(feature="qa-creeper-ai-app")] float:crate::creeper_float_native::FloatGoal::default(),
        #[cfg(feature="qa-creeper-native-pursuit")] native_ai_selected:None,
    }}
    pub(crate) fn runtime_id(self)->i32{self.runtime_id}
    pub(crate) fn entity_tick(self)->i32{self.entity_tick}
    pub(crate) fn movement_owned(self)->bool{self.goal.running()}
    #[cfg(feature="qa-creeper-native-pursuit")]
    pub(crate) fn native_ai_selected(self)->Option<Option<u64>>{self.native_ai_selected}
    #[cfg(feature="qa-general58-stage")]
    pub(crate) fn begin_room_target_gate(&mut self){self.native_ai_selected=Some(None);}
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
#[cfg(feature="qa-creeper-ai-app")]
#[derive(Clone,Copy,Debug)]
pub(crate) struct AiInput{
    pub candidate:crate::creeper_target_native::Candidate,
    pub contact:Option<crate::creeper_float_native::Contact>,
    pub current_follow:f64,
    pub eye_height:f64,
    pub target_control:bool,pub move_control:bool,pub jump_control:bool,
}
#[cfg(feature="qa-creeper-ai-app")]
#[derive(Clone,Copy,Debug)]
pub(crate) struct AiReceipt{
    pub base:Receipt,
    pub target:crate::creeper_target_native::Receipt,
    pub float:crate::creeper_float_native::Receipt,
    pub liquid_jump:bool,
}
#[cfg(feature="qa-creeper-ai-app")]
impl EntityTicks{
    pub(crate) fn step_native_ai(&mut self,fuse:&mut Fuse,powered:bool,completed_tick:u64,
        input:AiInput,draws:&mut impl crate::slime_spawn::NaturalDraws)->Option<AiReceipt>{
        use crate::creeper_target_native::{Candidate,Receipt as TargetReceipt};
        use crate::creeper_float_native::Receipt as FloatReceipt;
        if self.last_completed.is_some_and(|old|completed_tick<=old){return None;}
        // Staged selector state for signed proof; unknown evidence does
        // not publish a partial AI tick. No ordinary fallback claimed.
        let mut next=*self;let mut staged=*fuse;
        next.last_completed=Some(completed_tick);next.entity_tick=next.entity_tick.wrapping_add(1);
        let event=staged.before_ai(powered);
        let (target,float,goal,liquid_jump)=if matches!(event,Event::Terminal{..}|Event::AlreadyTerminal){
            (TargetReceipt::default(),FloatReceipt::default(),GoalReceipt::default(),false)
        }else{
            let target=next.nearest.step(next.entity_tick,next.runtime_id,input.current_follow,input.target_control,
                |n|draws.bounded(n),||input.candidate)?;
            let float=next.float.step(next.entity_tick,next.runtime_id,input.jump_control,true,input.eye_height,
                ||input.contact,||draws.unit())?;
            // Current selected and retained Swell target remain distinct.
            let observed=match input.candidate{
                Candidate::Known(o) if o.can_attack=>Some(Observation{identity:o.identity,distance_sq:o.distance_sq,visible:o.visible}),
                Candidate::Known(_)|Candidate::Absent=>None,
                Candidate::Unknown=>{
                    if target.target.is_some()||next.goal.running(){return None;}
                    None
                }
            };
            let current=observed.filter(|o|Some(o.identity)==target.target);
            let goal=next.goal.after_pre_ai(&mut staged,next.entity_tick,next.runtime_id,input.move_control,true,
                current,|id|observed.filter(|o|o.identity==id));
            // Apply only the verified deep-liquid branch. Ground jump,
            // shallow-lava and travel physics remain outside this proof.
            let liquid_jump=if float.jump{
                let c=input.contact?;
                let threshold=if input.eye_height<0.4{0.}else{0.4};c.water>threshold||c.lava>threshold
            }else{false};
            (target,float,goal,liquid_jump)
        };
        #[cfg(feature="qa-creeper-native-pursuit")]
        {next.native_ai_selected=Some(target.target);}
        *self=next;*fuse=staged;
        Some(AiReceipt{base:Receipt{entity_tick:next.entity_tick,event,goal},target,float,liquid_jump})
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
