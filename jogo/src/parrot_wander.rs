//! Selected tree branch of RandomStrollGoal/ParrotWanderGoal, source
//! facts 52009842991 and general Mob full-evaluation cadence 52008258362.
//! The remaining water/hover/random destinations are deliberately not
//! manufactured. Engine RNG is not claimed to be Java's RNG stream.
use crate::{math::IVec3,mobs::{Mob,MobKind},parrot_perch::{self,Perch},world::World};
pub const EVALUATION_INTERVAL:u32=60; // adjusted(120), reduced by two
pub const FLOAT_BOUND:u32=1<<24;
pub const TREE_PROBABILITY:f32=0.001;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Event{Idle,OtherDestination,Started,Moved,Arrived,Blocked,Refused,ClockGap}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Wander{pub id:u64,pub last:u64,pub age:u64,pub transient_id:i32,pub perch:Perch}
impl Wander{
    pub(crate) fn new(id:u64,last:u64,transient_id:i32)->Self{Self{id,last,age:0,transient_id,perch:Perch::new(id,last)}}
    pub(crate) fn full_evaluation(self)->bool{self.age<=1||((self.age&1)+(self.transient_id as u64&1))%2==0}
    pub(crate) fn tick(&mut self,m:&mut Mob,w:&World,tick:u64,no_action:Option<u32>,controlling_passenger:bool,mut active:impl FnMut(IVec3)->bool,mut draw:impl FnMut(u32)->Option<u32>)->Event{
        if m.kind!=MobKind::Parrot||m.id!=self.id||m.health<=0.||!m.health.is_finite(){return Event::Refused;}
        if self.last.checked_add(1)!=Some(tick){return Event::ClockGap;}
        self.last=tick;self.age=self.age.saturating_add(1);
        let mut selected=false;let mut delegated=false;
        if self.perch.target.is_none()&&!m.parrot_tamed&&!m.parrot_sitting&&!controlling_passenger&&self.full_evaluation()&&no_action.is_some_and(|n|n<100){
            if let Some(0)=draw(EVALUATION_INTERVAL){
                if let Some(n)=draw(FLOAT_BOUND).filter(|&n|n<FLOAT_BOUND){
                    let f=n as f32/FLOAT_BOUND as f32;
                    if f>=TREE_PROBABILITY{
                        selected=self.perch.begin(w,m,true,&mut active)==parrot_perch::Event::Started;
                        delegated=!selected;
                    }else{delegated=true;}
                }
            }
        }
        let e=m.tick_selected_parrot_perch(w,&mut self.perch,tick,&mut active);
        match e{
            parrot_perch::Event::Idle=>if delegated{Event::OtherDestination}else{Event::Idle},
            parrot_perch::Event::Moved=>if selected{Event::Started}else{Event::Moved},
            parrot_perch::Event::Arrived=>Event::Arrived,
            parrot_perch::Event::Blocked=>Event::Blocked,
            parrot_perch::Event::ClockGap=>Event::ClockGap,
            _=>Event::Refused,
        }
    }
}
#[test]
fn parrot_wander_source_bound_and_real_perch_no_rerolls(){
    use crate::{chunk::ChunkPos,math::Vec3,block::{AIR,JUNGLE_LOG}};
    let mut w=World::new(925);w.generate_area(ChunkPos::new(0,0),1);
    for z in 2..=16{for x in 2..=16{for y in 210..=235{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let origin=Vec3::new(8.5,220.,8.5);let p=IVec3::new(11,222,8);w.set_block_quiet(p+IVec3::new(0,-1,0),JUNGLE_LOG);
    let mut m=Mob::new_selected_parrot(origin,912001,|_|Some(2)).unwrap();let mut state=Wander::new(m.id,0,12);
    assert_eq!(state.tick(&mut m,&w,2,Some(0),false,|_|true,|_|panic!("clock gap")),Event::ClockGap);
    assert_eq!(state.tick(&mut m,&w,1,Some(100),false,|_|true,|_|panic!("no action threshold")),Event::Idle);
    assert_eq!(state.tick(&mut m,&w,2,None,false,|_|true,|_|panic!("unknown source gate")),Event::Idle);
    assert_eq!(state.tick(&mut m,&w,3,Some(0),false,|_|true,|_|panic!("not full eval")),Event::Idle);
    assert_eq!(state.tick(&mut m,&w,4,Some(0),true,|_|true,|_|panic!("controlling passenger")),Event::Idle);
    assert_eq!(state.tick(&mut m,&w,5,Some(0),false,|_|true,|_|panic!("not full eval")),Event::Idle);
    let mut bounds=Vec::new();
    assert_eq!(state.tick(&mut m,&w,6,Some(0),false,|_|true,|n|{bounds.push(n);Some(0)}),Event::OtherDestination);assert_eq!(bounds,[60,1<<24]);bounds.clear();
    assert_eq!(state.tick(&mut m,&w,7,Some(0),false,|_|true,|_|panic!("not full eval")),Event::Idle);
    assert_eq!(state.tick(&mut m,&w,8,Some(0),false,|_|true,|n|{bounds.push(n);Some(if n==EVALUATION_INTERVAL{0}else{n-1})}),Event::Started);
    assert_eq!(bounds,[60,1<<24]);assert_eq!(state.perch.target,Some(p));
    let mut arrived=false;
    for tick in 9..108{let e=state.tick(&mut m,&w,tick,Some(0),false,|_|true,|_|panic!("no reroll active goal"));if e==Event::Arrived{arrived=true;break;}assert_eq!(e,Event::Moved);}
    assert!(arrived);assert!((m.pos-parrot_perch::bottom_center(p)).length()<0.025);
    m.parrot_tamed=true;assert_eq!(state.tick(&mut m,&w,state.last+1,Some(0),false,|_|true,|_|panic!("owner movement")),Event::Idle);
    println!("PARROT_WANDER_CORE_OK adjusted60=1 float24=1 source_tree_ge001=1 passenger_and_no_action=1 real_perch=1 no_reroll=1 cold_transient=1 other_destination_delegated=1");
}
