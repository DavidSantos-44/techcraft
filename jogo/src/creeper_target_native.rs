//! Isolated nearest-player TARGET goal. Java 1.21.1 registers it at
//! priority 1, mustSee=true, mustReach=false; HurtByTarget priority 2
//! remains a separate caller. Not the Swell MOVE goal or generic pursuit.
use crate::creeper_fuse_native::full_goal_selection;
const ACQUIRE_INTERVAL:u32=5; // reducedTickDelay(10)
const UNSEEN_PASSES:u8=30; // reducedTickDelay(60)
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Observation{
    pub identity:u64,
    pub can_attack:bool, // living, valid team/type, mode and difficulty
    pub distance_sq:f64,
    pub visible:bool,
    pub visibility:f64,
}
impl Observation{
    fn valid(self)->bool{self.distance_sq.is_finite()&&self.distance_sq>=0.&&self.visibility.is_finite()&&(0.0..=1.).contains(&self.visibility)}
    fn acquire(self,initial_range:f64)->bool{
        let range=(initial_range*self.visibility).max(2.);
        self.can_attack&&self.visible&&self.distance_sq<=range*range
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum Candidate{Known(Observation),Absent,Unknown}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Receipt{pub target:Option<u64>,pub started:bool,pub stopped:bool,pub drew:bool,pub unseen_passes:u8}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct NearestPlayer{initial_range:f64,selected:Option<u64>,unseen:u8}
impl NearestPlayer{
    /// TargetingConditions captures the range during goal construction;
    /// TargetGoal continuation uses the current follow attribute instead.
    pub(crate) fn new(initial_range:f64)->Option<Self>{
        (initial_range.is_finite()&&(0.0..=2048.).contains(&initial_range)&&initial_range>0.)
            .then_some(Self{initial_range,selected:None,unseen:0})
    }
    pub(crate) fn selected(self)->Option<u64>{self.selected}
    pub(crate) fn step(&mut self,entity_tick:i32,runtime_id:i32,current_range:f64,target_control:bool,
        mut draw:impl FnMut(u32)->Option<u32>,mut observe:impl FnMut()->Candidate)->Option<Receipt>{
        if !current_range.is_finite()||!(0.0..=2048.).contains(&current_range)||current_range<=0.{return None;}
        let mut next=*self;
        let mut receipt=Receipt::default();
        if full_goal_selection(entity_tick,runtime_id){
            if let Some(id)=next.selected{
                let keep=if !target_control{false}else{match observe(){
                    Candidate::Unknown=>return None,
                    Candidate::Absent=>false,
                    Candidate::Known(o)=>{
                        if !o.valid(){return None;}
                        if o.identity!=id||!o.can_attack||o.distance_sq>current_range*current_range{false}
                        else if o.visible{next.unseen=0;true}
                        else{next.unseen=next.unseen.saturating_add(1);next.unseen<=UNSEEN_PASSES}
                    }
                }};
                if !keep{next.selected=None;next.unseen=0;receipt.stopped=true;}
            }
            if next.selected.is_none()&&target_control{
                // canUse consumes the bounded draw before invoking the
                // nearest-player query. No draw/query from alternate pass.
                let sample=draw(ACQUIRE_INTERVAL)?;
                if sample>=ACQUIRE_INTERVAL{return None;}
                receipt.drew=true;
                if sample==0{
                    match observe(){
                        Candidate::Unknown=>return None,
                        Candidate::Absent=>{},
                        Candidate::Known(o)=>{
                            if !o.valid(){return None;}
                            if o.acquire(next.initial_range){next.selected=Some(o.identity);next.unseen=0;receipt.started=true;}
                        }
                    }
                }
            }
        }
        receipt.target=next.selected;receipt.unseen_passes=next.unseen;
        *self=next;Some(receipt)
    }
}
/// Java visibility percent of a player as seen by a Creeper. Explicit
/// source inputs; normal TechCraft lacks some item/effect carriers, so
/// the caller must never infer unsupported effects from unrelated items.
pub(crate) fn visibility(sneaking:bool,invisible:bool,occupied_armor:u8,matching_head:bool)->Option<f64>{
    if occupied_armor>4{return None;}
    let mut factor=1.;
    if sneaking{factor*=0.8;}
    if invisible{factor*=0.7*f64::from((f32::from(occupied_armor)/4.).max(0.1));}
    if matching_head{factor*=0.5;}
    Some(factor)
}
#[test]
fn creeper_target_native_cadence_range_and_visibility(){
    let mut s=NearestPlayer::new(16.).unwrap();
    let visible=Observation{identity:9,can_attack:true,distance_sq:256.,visible:true,visibility:1.};
    let mut draws=0;let mut queries=0;
    let r=s.step(1,17,18.,true,|n|{assert_eq!(n,5);draws+=1;Some(1)},||{queries+=1;Candidate::Known(visible)}).unwrap();
    assert!(r.drew);assert_eq!((draws,queries),(1,0));assert_eq!(s.selected(),None);
    let r=s.step(2,17,18.,true,|_|panic!("alternate draw"),||panic!("alternate query")).unwrap();
    assert!(!r.drew);assert_eq!(s.selected(),None);
    let r=s.step(3,17,18.,true,|_|Some(0),||Candidate::Known(Observation{distance_sq:256.0001,..visible})).unwrap();
    assert!(!r.started);assert_eq!(s.selected(),None); // constructor range 16, not current 18
    let r=s.step(5,17,18.,true,|_|Some(0),||Candidate::Known(visible)).unwrap();
    assert!(r.started&&r.drew);assert_eq!(s.selected(),Some(9));
    let r=s.step(7,17,18.,true,|_|panic!("retained should not draw"),||Candidate::Known(Observation{distance_sq:324.,visibility:0.,..visible})).unwrap();
    assert_eq!(r.target,Some(9)); // continuation ignores visibility multiplier
    let r=s.step(9,17,18.,true,|_|Some(1),||Candidate::Known(Observation{distance_sq:324.0001,..visible})).unwrap();
    assert!(r.stopped&&r.drew);assert_eq!(r.target,None);
    assert_eq!(visibility(false,false,0,false),Some(1.));
    assert!((visibility(true,true,2,true).unwrap()-0.14).abs()<1e-12);
    let invisible=visibility(false,true,0,false).unwrap();
    let r=s.step(11,17,18.,true,|_|Some(0),||Candidate::Known(Observation{distance_sq:4.,visibility:invisible,..visible})).unwrap();
    assert!(r.started); // min acquisition range 2 despite tiny visibility
    println!("CREEPER_TARGET_NATIVE_OK interval5=1 skip_query=1 alternate_skip=1 initial_range16=1 current_range18=1 visibility_min2=1 sneaking_invisible_head=1");
}
#[test]
fn creeper_target_native_unseen_full_passes_and_unknown_no_mutation(){
    let mut s=NearestPlayer::new(16.).unwrap();let o=Observation{identity:1,can_attack:true,distance_sq:4.,visible:true,visibility:1.};
    assert!(s.step(1,17,16.,true,|_|Some(0),||Candidate::Known(o)).unwrap().started);
    let before=s;
    assert!(s.step(3,17,16.,true,|_|panic!(),||Candidate::Unknown).is_none());assert_eq!(s,before);
    let hidden=Observation{visible:false,..o};
    for n in 1..=30{
        let tick=1+2*n;
        let r=s.step(tick,17,16.,true,|_|panic!("held"),||Candidate::Known(hidden)).unwrap();
        assert_eq!(r.unseen_passes,n as u8);assert_eq!(r.target,Some(1));
        let r=s.step(tick+1,17,16.,true,|_|panic!(),||panic!()).unwrap();
        assert_eq!(r.unseen_passes,n as u8);
    }
    let r=s.step(63,17,16.,true,|_|Some(0),||Candidate::Known(hidden)).unwrap();
    assert!(r.stopped&&!r.started);assert_eq!(r.target,None);
    assert!(s.step(65,17,16.,true,|_|Some(0),||Candidate::Known(o)).unwrap().started);
    let r=s.step(67,17,16.,false,|_|panic!(),||panic!()).unwrap();assert!(r.stopped);assert_eq!(r.target,None);
    let r=s.step(69,17,16.,true,|_|Some(0),||Candidate::Known(Observation{can_attack:false,..o})).unwrap();
    assert!(!r.started);assert_eq!(r.target,None);
    println!("CREEPER_TARGET_MEMORY_OK hidden30_retains=1 hidden31_releases=1 alternate_not_counted=1 unknown_no_mutation=1 disabled_control=1 ineligible=1");
}
