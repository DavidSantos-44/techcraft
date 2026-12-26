//! Native Ocelot Animal.mobInteract fallback and AgeableMob state.
//! Source Java 1.21.1 facts 52011036976 and follow-up growth audit.
//! Distinct from cat ownership and TechCraft livestock namespace.
//! OCA1 deliberately refuses positive breeding state until a new
//! authenticated lifecycle profile is provided.
use crate::{item::{self,Inventory,ItemRegistry,ItemStack,HOTBAR_SLOTS},ocelot_contract::{self,UseResult}};
pub const BABY_TICKS:i32=24000;
pub const BREED_COOLDOWN:i32=6000;
pub const LOVE_TICKS:u16=600;
pub const FORCED_PARTICLE_TIMER:u8=40;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Lifecycle{
    pub age:i32,pub forced_age:i32,pub love:u16,pub cause:Option<u64>,pub force_timer:u8,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Feed{Love{debited:bool},Growth{grown_ticks:i32,debited:bool},Pass,Refused}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum FoodResult{Trust(UseResult),Animal(Feed)}
impl Lifecycle{
    pub(crate) fn baby()->Self{Self{age:-BABY_TICKS,..Default::default()}}
    pub(crate) fn valid(self)->bool{
        (-BABY_TICKS..=BABY_TICKS).contains(&self.age)&&(0..=BABY_TICKS).contains(&self.forced_age)&&self.love<=LOVE_TICKS
            &&(self.age==0||self.love==0)&&self.cause.is_none_or(|id|id!=0)&&self.force_timer<=FORCED_PARTICLE_TIMER
    }
    pub(crate) fn has_persistent_state(self)->bool{self.age!=0||self.forced_age!=0||self.love!=0||self.cause.is_some()}
    pub(crate) fn tick(&mut self)->bool{
        if !self.valid(){return false;}
        if self.age<0{self.age+=1;}else if self.age>0{self.age-=1;}
        if self.age!=0{self.love=0;}else{self.love=self.love.saturating_sub(1);}
        self.force_timer=self.force_timer.saturating_sub(1);true
    }
    pub(crate) fn in_love(self)->bool{self.age==0&&self.love>0}
    pub(crate) fn feed(&mut self,inv:&mut Inventory,items:&ItemRegistry,actor:u64,creative:bool)->Feed{
        if !self.valid()||actor==0||inv.selected>=HOTBAR_SLOTS{return Feed::Refused;}
        let index=inv.selected;let Some(stack)=inv.slots[index]else{return Feed::Pass;};
        if !item::persistable_stack(stack,items){return Feed::Refused;}
        if !ocelot_contract::food(stack.item){return Feed::Pass;}
        let result=if self.age==0&&self.love==0{
            self.love=LOVE_TICKS;self.cause=Some(actor);Feed::Love{debited:!creative}
        }else if self.age<0{
            // Source AgeableMob speedup is 10% of WHOLE remaining seconds.
            let seconds=(-self.age)/20;let grown=((seconds as f32)*0.1_f32)as i32*20;
            let prior=self.age;self.age=(self.age+grown).min(0);
            let actual=self.age-prior;self.forced_age+=actual;
            if self.force_timer==0{self.force_timer=FORCED_PARTICLE_TIMER;}
            if self.age==0{self.age=self.forced_age;}
            Feed::Growth{grown_ticks:actual,debited:!creative}
        }else{return Feed::Pass;};
        if !creative{inv.slots[index]=if stack.count==1{None}else{Some(ItemStack{count:stack.count-1,..stack})};}
        result
    }
    pub(crate) fn after_birth(&mut self){self.age=BREED_COOLDOWN;self.love=0;} // source resets love, preserves cause
}
#[test]
fn ocelot_breed_actual_trust_priority_then_love_and_baby_growth(){
    use crate::{mobs::{Mob,MobKind},math::Vec3,ocelot_contract::UseContext,item::{ITEM_COD,ITEM_SALMON,ITEM_COOKED_COD},dimension::Dimension};
    let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,4));
    let p=Vec3::new(3.,220.,4.);let mut m=Mob::new_selected_ocelot(p,931001).unwrap();
    let ctx=UseContext{creative:false,temptation_running:Some(true),squared_distance:4.};
    assert_eq!(m.ocelot_full_food_interact(&mut inv,&reg,ctx,1,|_|Some(0)),FoodResult::Trust(UseResult::TrustAttempt{success:true,debited:true}));
    assert!(m.ocelot_trusting);assert_eq!(m.ocelot_reproduction,Lifecycle::default());assert_eq!(inv.slots[0].unwrap().count,3);
    assert_eq!(m.ocelot_full_food_interact(&mut inv,&reg,ctx,1,|_|panic!("trust already determined")),FoodResult::Animal(Feed::Love{debited:true}));
    assert_eq!(m.ocelot_reproduction.love,600);assert_eq!(m.ocelot_reproduction.cause,Some(1));assert_eq!(inv.slots[0].unwrap().count,2);
    let before=inv.clone();assert_eq!(m.ocelot_full_food_interact(&mut inv,&reg,ctx,1,|_|panic!("already trusts")),FoodResult::Animal(Feed::Pass));assert_eq!(inv,before);
    // A positive age/love record must not disappear inside the old
    // OCA1 body-only archive while this experimental feature is on.
    assert!(!crate::ocelot_record::can_snapshot(Dimension::Overworld,&[m]));
    for _ in 0..599{assert!(m.ocelot_reproduction.tick());}assert!(m.ocelot_reproduction.in_love());
    m.ocelot_reproduction.tick();assert!(!m.ocelot_reproduction.in_love());assert_eq!(m.ocelot_reproduction.cause,Some(1));
    let mut wild=Mob::new_selected_ocelot(p,931003).unwrap();
    assert_eq!(wild.ocelot_full_food_interact(&mut inv,&reg,UseContext{temptation_running:Some(false),..ctx},1,|_|panic!("not a trust attempt")),FoodResult::Animal(Feed::Love{debited:true}));assert!(!wild.ocelot_trusting);
    wild.ocelot_reproduction.after_birth();assert_eq!(wild.ocelot_reproduction.age,6000);assert_eq!(wild.ocelot_reproduction.love,0);
    let before=inv.clone();assert_eq!(wild.ocelot_full_food_interact(&mut inv,&reg,UseContext{temptation_running:Some(false),..ctx},1,|_|panic!("cooldown")),FoodResult::Animal(Feed::Pass));assert_eq!(inv,before);
    let mut baby=Mob::new_selected_ocelot(p,931005).unwrap();baby.ocelot_reproduction=Lifecycle::baby();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_SALMON,2));
    let c=UseContext{temptation_running:Some(false),..ctx};
    assert_eq!(baby.ocelot_full_food_interact(&mut inv,&reg,c,1,|_|panic!("no trust branch")),FoodResult::Animal(Feed::Growth{grown_ticks:2400,debited:true}));
    assert_eq!(baby.ocelot_reproduction.age,-21600);assert_eq!(baby.ocelot_reproduction.forced_age,2400);assert_eq!(baby.ocelot_reproduction.force_timer,40);
    assert_eq!(baby.ocelot_full_food_interact(&mut inv,&reg,UseContext{creative:true,..c},1,|_|panic!("no trust branch")),FoodResult::Animal(Feed::Growth{grown_ticks:2160,debited:false}));
    assert_eq!(baby.ocelot_reproduction.age,-19440);assert_eq!(inv.slots[0].unwrap().count,1);
    baby.ocelot_reproduction.age=-19;assert_eq!(baby.ocelot_full_food_interact(&mut inv,&reg,c,1,|_|panic!("no trust branch")),FoodResult::Animal(Feed::Growth{grown_ticks:0,debited:true}));assert_eq!(baby.ocelot_reproduction.age,-19);assert_eq!(inv.slots[0],None);
    inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COOKED_COD,1));assert_eq!(baby.ocelot_full_food_interact(&mut inv,&reg,c,1,|_|panic!("not fish")),FoodResult::Trust(UseResult::Pass));
    let mut cat=Mob::new(MobKind::Cat,p,931007);assert_eq!(cat.ocelot_full_food_interact(&mut inv,&reg,ctx,1,|_|panic!("different entity")),FoodResult::Trust(UseResult::Refused));
    println!("OCELOT_BREED_FEED_OK trust_priority=1 actual_debits_once=1 adult_love600=1 cooldown6000=1 baby_age24000=1 whole_second_growth=1 creative=1 old_archive_refused=1 no_cat_owner=1");
}
