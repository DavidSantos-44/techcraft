//! Source-selected native Ocelot courtship evaluation; source facts
//! 52011036976 / 52011581464. BreedGoal uses adjusted(60)=30 full
//! evaluations and squared distance <9; canContinue has loveTime<60.
//! Caller supplies real active contact and doMobLoot. No fake navigation,
//! global population scheduler or high-ID livestock record.
use crate::{math::{IVec3,Vec3},mobs::{Mob,MobKind},world::World,vehicle,ocelot_breed::Lifecycle};
const PARTNER_RANGE_SQ:f64=64.;
const BIRTH_RANGE_SQ:f64=9.;
const ADJUSTED_COURT:u8=30;
const MAX_EVALS:u8=60;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Receipt{pub child:u64,pub cause:Option<u64>,pub xp:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Event{Waiting,Birth(Receipt),Ended,ClockGap,Refused}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Court{pub a:u64,pub b:u64,last:u64,age:u8,done:bool}
fn sq(a:Vec3,b:Vec3)->f64{let x=f64::from(a.x)-f64::from(b.x);let y=f64::from(a.y)-f64::from(b.y);let z=f64::from(a.z)-f64::from(b.z);x*x+y*y+z*z}
fn legal(m:&Mob)->bool{m.kind==MobKind::Ocelot&&m.health.is_finite()&&m.health>0.&&vehicle::finite(m.pos)&&m.ocelot_reproduction.valid()&&m.ocelot_reproduction.in_love()&&m.eco_id.is_none()&&!m.farm_kept}
impl Court{
    pub(crate) fn begin(a:&Mob,b:&Mob,eval:u64)->Option<Self>{
        (a.id!=b.id&&legal(a)&&legal(b)&&sq(a.pos,b.pos)<=PARTNER_RANGE_SQ).then_some(Self{a:a.id,b:b.id,last:eval,age:0,done:false})
    }
    pub(crate) fn evaluate(&mut self,mobs:&mut Vec<Mob>,w:&World,eval:u64,child_id:u64,do_mob_loot:bool,
        mut active:impl FnMut(IVec3)->bool,actual_contact:bool,mut bounded:impl FnMut(u32)->Option<u32>)->Event{
        if self.done{return Event::Ended;}
        if self.last.checked_add(1)!=Some(eval){return Event::ClockGap;}
        self.last=eval;
        let Some(i)=mobs.iter().position(|m|m.id==self.a)else{self.done=true;return Event::Ended;};
        let Some(j)=mobs.iter().position(|m|m.id==self.b)else{self.done=true;return Event::Ended;};
        if i==j||!legal(&mobs[i])||!legal(&mobs[j])||mobs.iter().filter(|m|m.id==self.a||m.id==self.b).count()!=2{
            self.done=true;return Event::Ended;
        }
        self.age=self.age.saturating_add(1);
        if self.age>=ADJUSTED_COURT&&actual_contact&&sq(mobs[i].pos,mobs[j].pos)<BIRTH_RANGE_SQ{
            let pos=mobs[i].pos;
            if ![mobs[i].pos.block_pos(),mobs[j].pos.block_pos()].into_iter().all(|p|active(p)&&w.is_resident(p)){
                if self.age>=MAX_EVALS{self.done=true;return Event::Ended;}return Event::Waiting;
            }
            if child_id==0||mobs.iter().any(|m|m.id==child_id){return Event::Refused;}
            let Some(mut child)=Mob::new_selected_ocelot(pos,child_id)else{return Event::Refused;};
            // The Ocelot offspring source constructs EntityType.OCELOT;
            // trust defaults false, no owner inheritance. Child age is
            // set by Animal's source finalize path.
            child.ocelot_reproduction=Lifecycle::baby();
            let xp=if do_mob_loot{let Some(n)=bounded(7).filter(|&n|n<7)else{return Event::Refused;};1+n as u8}else{0};
            let cause=mobs[i].ocelot_reproduction.cause.or(mobs[j].ocelot_reproduction.cause);
            mobs[i].ocelot_reproduction.after_birth();mobs[j].ocelot_reproduction.after_birth();
            mobs.push(child);self.done=true;return Event::Birth(Receipt{child:child_id,cause,xp});
        }
        if self.age>=MAX_EVALS{self.done=true;Event::Ended}else{Event::Waiting}
    }
}
#[test]
fn ocelot_court_actual_native_pair_strict_distance_no_duplicate_child(){
    use crate::{math::Vec3,chunk::ChunkPos,item::{ItemRegistry,Inventory,ItemStack,ITEM_COD},ocelot_contract::{UseContext,UseResult},ocelot_breed::{FoodResult,Feed}};
    let mut w=World::new(935);w.generate_area(ChunkPos::new(0,0),1);
    let pa=Vec3::new(6.5,220.,6.5);let pb=Vec3::new(9.5,220.,6.5);
    let mut a=Mob::new_selected_ocelot(pa,931001).unwrap();let mut b=Mob::new_selected_ocelot(pb,931003).unwrap();a.ocelot_trusting=true;b.ocelot_trusting=true;
    let cat=Mob::new(MobKind::Cat,pa,931007);assert!(Court::begin(&a,&cat,0).is_none());
    let ctx=UseContext{creative:false,temptation_running:Some(true),squared_distance:4.};let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,2));
    for (m,actor) in [(&mut a,1),(&mut b,2)]{assert_eq!(m.ocelot_full_food_interact(&mut inv,&reg,ctx,actor,|_|panic!("already trusts")),FoodResult::Animal(Feed::Love{debited:true}));}
    assert_eq!(inv.slots[0],None);
    let mut state=Court::begin(&a,&b,0).unwrap();let mut mobs=vec![a,b,cat];
    assert_eq!(state.evaluate(&mut mobs,&w,2,931005,true,|_|true,true,|_|panic!("clock gap")),Event::ClockGap);
    for eval in 1..=30{assert_eq!(state.evaluate(&mut mobs,&w,eval,931005,true,|_|true,true,|_|panic!("strict distance or early")),Event::Waiting);}
    mobs[1].pos.x=9.4;
    assert_eq!(state.evaluate(&mut mobs,&w,31,931005,true,|_|true,false,|_|panic!("contact not supplied")),Event::Waiting);
    assert_eq!(state.evaluate(&mut mobs,&w,32,931007,true,|_|true,true,|_|panic!("duplicate id")),Event::Refused);assert_eq!(mobs.len(),3);
    assert_eq!(state.evaluate(&mut mobs,&w,33,931005,true,|_|true,true,|n|{assert_eq!(n,7);Some(6)}),Event::Birth(Receipt{child:931005,cause:Some(1),xp:7}));
    assert_eq!(mobs.len(),4);assert_eq!(mobs[3].kind,MobKind::Ocelot);assert!(!mobs[3].ocelot_trusting);assert_eq!(mobs[3].ocelot_reproduction.age,-24000);
    assert_eq!(mobs[0].ocelot_reproduction.age,6000);assert_eq!(mobs[1].ocelot_reproduction.age,6000);assert_eq!(mobs[0].ocelot_reproduction.love,0);
    assert_eq!(state.evaluate(&mut mobs,&w,34,931009,true,|_|true,true,|_|panic!("replay")),Event::Ended);
    // No loot rule means no XP draw and still one valid child.
    for m in &mut mobs[..2]{m.ocelot_reproduction.age=0;m.ocelot_reproduction.love=600;}
    let mut s=Court::begin(&mobs[0],&mobs[1],34).unwrap();for i in 35..64{assert_eq!(s.evaluate(&mut mobs,&w,i,931009,false,|_|true,true,|_|panic!("no loot")),Event::Waiting);}
    assert_eq!(s.evaluate(&mut mobs,&w,64,931009,false,|_|true,true,|_|panic!("no loot")),Event::Birth(Receipt{child:931009,cause:Some(1),xp:0}));
    assert_eq!(mobs.len(),5);
    let _ = UseResult::AnimalFood; // distinct source fallback
    println!("OCELOT_COURT_OK actual_food_both=1 adjusted30_evaluations=1 strict_distance9=1 child_trust_false=1 cooldown6000=1 xp_bound7_rule=1 no_duplicate=1 no_cat_alias=1");
}
