//! Selected source TemptGoal and AvoidEntityGoal factual thresholds.
//! Java 1.21.1 fact gates 52007085945 / 52007781080. Evaluation ticks
//! are goal-selector evaluations, NOT world ticks; App cadence and
//! navigation are separate. Never fake a running temptation on click.
use crate::{item::ItemId,math::Vec3,mobs::{Mob,MobKind},ocelot_contract,vehicle};
pub const TEMPT_RANGE_SQ:f64=100.;
pub const SCARE_RANGE_SQ:f64=36.;
pub const SCARE_MOVEMENT_SQ:f64=0.010000000000000002;
pub const SCARE_ANGLE_DEG:f32=5.;
pub const TEMPT_STOP_SQ:f64=6.25;
pub const TEMPT_SPEED:f64=0.6;
pub const AVOID_RANGE_SQ:f64=256.;
pub const AVOID_SPRINT_SQ:f64=49.;
pub const AVOID_WALK_SPEED:f64=0.8;
pub const AVOID_SPRINT_SPEED:f64=1.33;
// Source stop calls reducedTickDelay(100), positiveCeilDiv by two.
// Count these at canUse evaluations, not the game's 20 Hz.
const COOLDOWN_EVALUATIONS:u16=50;
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Target{pub pos:Vec3,pub yaw_deg:f32,pub pitch_deg:f32,pub primary:Option<ItemId>,pub secondary:Option<ItemId>,pub targetable:bool}
impl Target{
    fn valid(self)->bool{vehicle::finite(self.pos)&&self.yaw_deg.is_finite()&&self.pitch_deg.is_finite()}
    fn feeding(self)->bool{self.primary.is_some_and(ocelot_contract::food)||self.secondary.is_some_and(ocelot_contract::food)}
}
fn sq(a:Vec3,b:Vec3)->f64{
    let x=f64::from(a.x)-f64::from(b.x);let y=f64::from(a.y)-f64::from(b.y);let z=f64::from(a.z)-f64::from(b.z);
    x*x+y*y+z*z
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Event{Idle,Cooling(u16),Started,Running,Stopped,ClockGap,Refused}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Temptation{pub id:u64,pub last_eval:u64,running:bool,remaining:u16,previous:Option<Target>}
impl Temptation{
    pub fn new(id:u64,last_eval:u64)->Self{Self{id,last_eval,running:false,remaining:0,previous:None}}
    pub fn running(self)->bool{self.running}
    pub fn cooldown(self)->u16{self.remaining}
    fn stop(&mut self)->Event{self.running=false;self.remaining=COOLDOWN_EVALUATIONS;self.previous=None;Event::Stopped}
    pub fn evaluate(&mut self,m:&Mob,tick:u64,player:Option<Target>)->Event{
        if m.id!=self.id||m.kind!=MobKind::Ocelot||!m.health.is_finite()||m.health<=0.||!vehicle::finite(m.pos){return Event::Refused;}
        if self.last_eval.checked_add(1)!=Some(tick){return Event::ClockGap;}
        self.last_eval=tick;
        if self.remaining>0{self.remaining-=1;return Event::Cooling(self.remaining);}
        let good=player.filter(|p|p.valid()&&p.targetable&&p.feeding()&&sq(m.pos,p.pos)<=TEMPT_RANGE_SQ);
        if self.running{
            let Some(player)=good else{return self.stop();};
            let Some(mut last)=self.previous else{return self.stop();};
            if !m.ocelot_trusting{
                if sq(m.pos,player.pos)<SCARE_RANGE_SQ{
                    if sq(player.pos,last.pos)>SCARE_MOVEMENT_SQ||(player.yaw_deg-last.yaw_deg).abs()>SCARE_ANGLE_DEG||(player.pitch_deg-last.pitch_deg).abs()>SCARE_ANGLE_DEG{return self.stop();}
                }else{last.pos=player.pos;}
                last.yaw_deg=player.yaw_deg;last.pitch_deg=player.pitch_deg;
            }
            self.previous=Some(last);return Event::Running;
        }
        if let Some(player)=good{self.running=true;self.previous=Some(player);Event::Started}else{Event::Idle}
    }
    pub fn speed(self,m:&Mob,target:Target)->Option<f64>{
        (self.running&&m.id==self.id&&m.kind==MobKind::Ocelot&&target.valid()&&target.targetable&&target.feeding()
            &&sq(m.pos,target.pos)>=TEMPT_STOP_SQ).then_some(TEMPT_SPEED)
    }
    pub fn click_context(self,m:&Mob,target:Target,creative:bool)->Option<ocelot_contract::UseContext>{
        if m.kind!=MobKind::Ocelot||m.id!=self.id||!target.valid()||!target.targetable{return None;}
        Some(ocelot_contract::UseContext{creative,temptation_running:Some(self.running),squared_distance:sq(m.pos,target.pos)})
    }
}
pub fn avoid_speed(m:&Mob,p:Target)->Option<f64>{
    if m.kind!=MobKind::Ocelot||m.ocelot_trusting||!m.health.is_finite()||m.health<=0.||!p.valid()||!p.targetable{return None;}
    let d=sq(m.pos,p.pos);
    if !d.is_finite()||d>AVOID_RANGE_SQ{return None;}
    Some(if d<AVOID_SPRINT_SQ{AVOID_SPRINT_SPEED}else{AVOID_WALK_SPEED})
}
#[test]
fn ocelot_goal_actual_trust_temptation_scare_and_cooldown_evaluations(){
    use crate::item::{Inventory,ItemRegistry,ItemStack,ITEM_COD,ITEM_SALMON,ITEM_COOKED_COD};
    use ocelot_contract::UseResult;
    let mut m=Mob::new_selected_ocelot(Vec3::new(0.,140.,0.),931001).unwrap();let mut s=Temptation::new(m.id,0);
    let mut t=Target{pos:Vec3::new(2.,140.,0.),yaw_deg:0.,pitch_deg:0.,primary:Some(ITEM_COD),secondary:None,targetable:true};
    let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,2));
    let before=inv.clone();assert_eq!(m.ocelot_held_interact(&mut inv,&reg,s.click_context(&m,t,false).unwrap(),|_|panic!("goal not running")),UseResult::AnimalFood);assert_eq!(inv,before);
    assert_eq!(s.evaluate(&m,2,Some(t)),Event::ClockGap);
    assert_eq!(s.evaluate(&m,1,Some(Target{primary:Some(ITEM_COOKED_COD),..t})),Event::Idle);
    assert_eq!(s.evaluate(&m,2,Some(t)),Event::Started);assert!(s.running());assert_eq!(s.speed(&m,t),None);
    t.yaw_deg=5.;assert_eq!(s.evaluate(&m,3,Some(t)),Event::Running);
    t.yaw_deg=10.01;assert_eq!(s.evaluate(&m,4,Some(t)),Event::Stopped);assert!(!s.running());
    for eval in 5..=54{assert_eq!(s.evaluate(&m,eval,Some(t)),Event::Cooling((54-eval)as u16));}
    assert_eq!(s.evaluate(&m,55,Some(t)),Event::Started);
    t.pos.x=2.2;assert_eq!(s.evaluate(&m,56,Some(t)),Event::Stopped);
    for eval in 57..=106{assert!(matches!(s.evaluate(&m,eval,Some(t)),Event::Cooling(_)));}
    t.pos.x=2.;t.secondary=Some(ITEM_SALMON);t.primary=Some(ITEM_COD);
    assert_eq!(s.evaluate(&m,107,Some(t)),Event::Started);
    let ctx=s.click_context(&m,t,false).unwrap();
    assert_eq!(m.ocelot_held_interact(&mut inv,&reg,ctx,|n|{assert_eq!(n,3);Some(0)}),UseResult::TrustAttempt{success:true,debited:true});
    assert!(m.ocelot_trusting);assert_eq!(inv.slots[0].unwrap().count,1);
    t.pos.x=2.9;t.yaw_deg=100.;assert_eq!(s.evaluate(&m,108,Some(t)),Event::Running);assert_eq!(s.speed(&m,t),Some(0.6));
    assert_eq!(avoid_speed(&m,t),None);
    let wild=Mob::new_selected_ocelot(Vec3::new(0.,140.,0.),931003).unwrap();
    t.pos.x=6.99;assert_eq!(avoid_speed(&wild,t),Some(1.33));t.pos.x=7.;assert_eq!(avoid_speed(&wild,t),Some(0.8));t.pos.x=16.01;assert_eq!(avoid_speed(&wild,t),None);
    t.pos.x=3.;assert_eq!(m.ocelot_held_interact(&mut inv,&reg,s.click_context(&m,t,false).unwrap(),|_|panic!("already trusts")),UseResult::AnimalFood);
    println!("OCELOT_GOAL_CORE_OK actual_running_context=1 strict_scare_degrees=1 cooldown50_evaluations=1 trust_disables_scare_avoid=1 speed_stop625=1 avoid49=1 no_pathfinder_claim=1");
}
