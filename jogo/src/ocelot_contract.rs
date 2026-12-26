//! Native Ocelot facts, distinct from the current hut cat or tamed wolf.
//! Source Java 1.21.1 factual gates 52004682538. Actual native body,
//! temptation, breeding, spawn conditions and save carrier are separate.
use crate::item::{self,Inventory,ItemId,ItemRegistry,ItemStack,HOTBAR_SLOTS,ITEM_COD,ITEM_SALMON};

pub const MAX_HEALTH:f32=10.;
pub const MOVEMENT_ATTRIBUTE:f64=0.30000001192092896;
pub const ATTACK_ATTRIBUTE:f64=3.;
pub const TRUST_DISTANCE_SQUARED:f64=9.;
pub const FAR_DESPAWN_AGE:u64=2400;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Habitat{Jungle,BambooJungle}
impl Habitat{
    // Source spawner list is the MONSTER list, even though the actual
    // EntityType is CREATURE. A future scheduler must use both correctly.
    pub fn weight_interval(self)->(u32,std::ops::Range<u32>){(517,515..517)}
    pub fn group(self,pick:u32,mut bounded:impl FnMut(u32)->Option<u32>)->Option<u8>{
        let(total,range)=self.weight_interval();if pick>=total||!range.contains(&pick){return None;}
        let bound=if self==Self::Jungle{3}else{1};
        let n=bounded(bound)?;if n>=bound{return None;}Some(1+n as u8)
    }
}
pub fn food(id:ItemId)->bool{matches!(id,ITEM_COD|ITEM_SALMON)}
pub fn remove_when_far(trusting:bool,age_ticks:u64)->bool{!trusting&&age_ticks>FAR_DESPAWN_AGE}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Ocelot{pub id:u64,pub health:f32,pub trusting:bool,pub age_ticks:u64}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct UseContext{
    pub creative:bool,
    /// None only when no temptation goal exists in actual source state.
    pub temptation_running:Option<bool>,
    pub squared_distance:f64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum UseResult{TrustAttempt{success:bool,debited:bool},AnimalFood,Pass,Refused}
impl Ocelot{
    pub fn new(id:u64)->Option<Self>{
        (id!=0&&id&1==1&&id&(1u64<<63)==0).then_some(Self{id,health:MAX_HEALTH,trusting:false,age_ticks:0})
    }
    fn valid(self)->bool{
        self.id!=0&&self.id&1==1&&self.id&(1u64<<63)==0&&self.health.is_finite()&&(0.0..=MAX_HEALTH).contains(&self.health)
    }
    pub fn avoids_player(self)->bool{!self.trusting}
    /// This is trust, not owner binding, cat conversion or sitting.
    /// In source, ordinary Animal.mobInteract gets the other food cases;
    /// return its separate lane without consuming a second item.
    pub fn interact(&mut self,inv:&mut Inventory,items:&ItemRegistry,ctx:UseContext,mut bounded:impl FnMut(u32)->Option<u32>)->UseResult{
        if !self.valid()||self.health<=0.||inv.selected>=HOTBAR_SLOTS||!ctx.squared_distance.is_finite()||ctx.squared_distance<0.{return UseResult::Refused;}
        let selected=inv.selected;let Some(s)=inv.slots[selected]else{return UseResult::Pass;};
        if !item::persistable_stack(s,items){return UseResult::Refused;}
        if !food(s.item){return UseResult::Pass;}
        if self.trusting||ctx.temptation_running==Some(false)||ctx.squared_distance>=TRUST_DISTANCE_SQUARED{return UseResult::AnimalFood;}
        let Some(n)=bounded(3).filter(|&n|n<3)else{return UseResult::Refused;};let success=n==0;
        if !ctx.creative{inv.slots[selected]=if s.count==1{None}else{Some(ItemStack{count:s.count-1,..s})};}
        if success{self.trusting=true;}
        UseResult::TrustAttempt{success,debited:!ctx.creative}
    }
}
#[cfg(test)]
#[test]
fn ocelot_trust_selected_inventory_distinct_from_cat_and_spawn_weight(){
    let reg=ItemRegistry::new();let ctx=UseContext{creative:false,temptation_running:Some(true),squared_distance:8.999};
    let mut total=0;
    for fish in [ITEM_COD,ITEM_SALMON]{
        for draw in 0..3{
            let mut o=Ocelot::new(21).unwrap();let mut inv=Inventory::new();inv.set_selected(3);inv.slots[3]=Some(ItemStack::new(&reg,fish,2));
            assert!(o.avoids_player());assert_eq!(o.interact(&mut inv,&reg,ctx,|n|{assert_eq!(n,3);Some(draw)}),UseResult::TrustAttempt{success:draw==0,debited:true});
            assert_eq!(o.trusting,draw==0);assert_eq!(o.avoids_player(),draw!=0);assert_eq!(inv.slots[3].unwrap().count,1);
            if o.trusting{let old=inv.clone();assert_eq!(o.interact(&mut inv,&reg,ctx,|_|panic!("trust is permanent here, food delegated")),UseResult::AnimalFood);assert_eq!(inv,old);}
            total+=1;
        }
    }
    let mut o=Ocelot::new(23).unwrap();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,1));let before=inv.clone();
    for c in [UseContext{squared_distance:9.,..ctx},UseContext{temptation_running:Some(false),..ctx}]{
        assert_eq!(o.interact(&mut inv,&reg,c,|_|panic!("not eligible")),UseResult::AnimalFood);assert_eq!(inv,before);
    }
    assert_eq!(o.interact(&mut inv,&reg,UseContext{squared_distance:f64::NAN,..ctx},|_|panic!("invalid distance")),UseResult::Refused);
    assert_eq!(o.interact(&mut inv,&reg,ctx,|_|Some(3)),UseResult::Refused);assert_eq!(inv,before);
    assert_eq!(o.interact(&mut inv,&reg,UseContext{creative:true,temptation_running:None,..ctx},|_|Some(0)),UseResult::TrustAttempt{success:true,debited:false});assert_eq!(inv,before);
    assert!(!remove_when_far(false,2400));assert!(remove_when_far(false,2401));assert!(!remove_when_far(true,u64::MAX));
    for h in [Habitat::Jungle,Habitat::BambooJungle]{
        assert_eq!(h.weight_interval(),(517,515..517));
        for p in 0..517{if p<515{assert!(h.group(p,|_|panic!("never reroll other species")).is_none());}else{
            let n=if h==Habitat::Jungle{3}else{1};
            for draw in 0..n{assert_eq!(h.group(p,|bound|{assert_eq!(bound,n);Some(draw)}),Some(1+draw as u8));}
        }}
    }
    assert!(!food(crate::item::ITEM_COOKED_COD));assert!(!food(crate::item::ITEM_COOKED_SALMON));
    println!("OCELOT_TRUST_CORE_OK exactly_six_draws={total} strict_squared9=1 actual_inventory=1 no_cat_conversion=1 food_fallback=1 source_monster_weight=1 creature_body_category_separate=1");
}
