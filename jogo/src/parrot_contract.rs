//! Native single-player parrot factual state and held-item transaction.
//! Java 1.21.1 factual source gates 51989522638, 51989698755 and
//! 51989850200: no music/audio, no source assets or biome tables.
//! This slice is intentionally not a MobKind, save codec, flight
//! scheduler, shoulder transfer, model or default-world activation.
use crate::item::{self,Inventory,ItemId,ItemRegistry,ItemStack,HOTBAR_SLOTS,
    ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,
    ITEM_TORCHFLOWER_SEEDS,ITEM_PITCHER_POD,ITEM_COOKIE};

pub const MAX_HEALTH:f32=6.;
pub const MOVEMENT_ATTRIBUTE:f64=0.20000000298023224;
pub const FLYING_ATTRIBUTE:f64=0.4000000059604645;
pub const ATTACK_ATTRIBUTE:f64=3.;
pub const COOKIE_POISON_TICKS:u16=900;
pub const SHOULDER_DELAY:u16=100;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Variant{RedBlue=0,Blue=1,Green=2,YellowBlue=3,Gray=4}
impl Variant{
    pub fn decode(n:u8)->Option<Self>{Some(match n{0=>Self::RedBlue,1=>Self::Blue,2=>Self::Green,3=>Self::YellowBlue,4=>Self::Gray,_=>return None})}
    pub fn initial(mut bounded:impl FnMut(u32)->Option<u32>)->Option<Self>{
        let n=bounded(5)?;if n>=5{return None;}Self::decode(n as u8)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Habitat{Jungle,BambooJungle}
impl Habitat{
    // Factual scalar projection for the parrot outcome only. The shared
    // scheduler must retain the full other-species group RNG and cost rules.
    pub fn weights(self)->(u32,std::ops::Range<u32>){
        (match self{Self::Jungle=>91,Self::BambooJungle=>170},50..90)
    }
    pub fn selected(self,pick:u32)->bool{let(n,r)=self.weights();pick<n&&r.contains(&pick)}
    pub fn group_for_pick(self,pick:u32,mut bounded:impl FnMut(u32)->Option<u32>)->Option<u8>{
        if !self.selected(pick){return None;}let n=bounded(2)?;if n>=2{return None;}Some(1+n as u8)
    }
}
pub fn tame_food(id:ItemId)->bool{matches!(id,ITEM_SEEDS|ITEM_MELON_SEEDS|ITEM_PUMPKIN_SEEDS|ITEM_BEETROOT_SEEDS|ITEM_TORCHFLOWER_SEEDS|ITEM_PITCHER_POD)}
pub const fn can_breed()->bool{false}
pub const fn shoulder_delay_elapsed(ticks:u16)->bool{ticks>SHOULDER_DELAY}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Parrot{
    pub id:u64,pub variant:Variant,pub health:f32,pub tamed:bool,pub ordered_sit:bool,
    pub poison_ticks:u16,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct UseContext{
    pub creative:bool,
    /// The App must verify single-player owner identity before forwarding.
    pub owned_by_actor:bool,
    pub grounded:bool,
    /// Actual engine invulnerability flag; the resulting damage request
    /// must still be handled by the real damage admission.
    pub invulnerable:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum UseResult{
    TameAttempt{success:bool,debited:bool},
    Cookie{poison_ticks:u16,request_lethal_damage:bool,debited:bool},
    Sit{ordered:bool},
    Pass,
    Refused,
}
impl Parrot{
    pub fn new(id:u64,variant:Variant)->Option<Self>{
        (id!=0).then_some(Self{id,variant,health:MAX_HEALTH,tamed:false,ordered_sit:false,poison_ticks:0})
    }
    fn valid(self)->bool{
        self.id!=0&&self.health.is_finite()&&(0.0..=MAX_HEALTH).contains(&self.health)&&self.poison_ticks<=COOKIE_POISON_TICKS
        &&(!self.ordered_sit||self.tamed)
    }
    /// Mutate the real selected-slot inventory and this selected record
    /// together. A malformed stack/draw never causes a debit. No duplicate
    /// item or artificial mob effect event. The future App must apply the
    /// returned lethal damage request through ordinary combat.
    pub fn interact(&mut self,inv:&mut Inventory,items:&ItemRegistry,ctx:UseContext,mut bounded:impl FnMut(u32)->Option<u32>)->UseResult{
        if !self.valid()||self.health==0.||inv.selected>=HOTBAR_SLOTS{return UseResult::Refused;}
        let selected=inv.selected;let held=inv.slots[selected];
        if held.is_some_and(|x|!item::persistable_stack(x,items)){return UseResult::Refused;}
        let debit=|inv:&mut Inventory,x:ItemStack|{
            if ctx.creative{return false;}
            inv.slots[selected]=if x.count==1{None}else{Some(ItemStack{count:x.count-1,..x})};true
        };
        if let Some(x)=held{
            if !self.tamed&&tame_food(x.item){
                let Some(draw)=bounded(10).filter(|n|*n<10)else{return UseResult::Refused;};
                let success=draw==0;
                let debited=debit(inv,x);
                if success{self.tamed=true;}
                return UseResult::TameAttempt{success,debited};
            }
            if x.item==ITEM_COOKIE{
                let debited=debit(inv,x);
                self.poison_ticks=COOKIE_POISON_TICKS;
                return UseResult::Cookie{poison_ticks:COOKIE_POISON_TICKS,request_lethal_damage:ctx.creative||!ctx.invulnerable,debited};
            }
        }
        if self.tamed&&ctx.owned_by_actor&&ctx.grounded{
            self.ordered_sit=!self.ordered_sit;
            return UseResult::Sit{ordered:self.ordered_sit};
        }
        UseResult::Pass
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn ctx()->UseContext{UseContext{creative:false,owned_by_actor:true,grounded:true,invulnerable:false}}
    #[test]
    fn parrot_exact_variant_weights_and_shoulder_facts(){
        let mut n=0;
        for i in 0..5{let v=Variant::initial(|b|{assert_eq!(b,5);Some(i)}).unwrap();assert_eq!(v as u32,i);}
        assert!(Variant::initial(|_|Some(5)).is_none());assert!(Variant::decode(255).is_none());
        for (habitat,total) in [(Habitat::Jungle,91),(Habitat::BambooJungle,170)]{
            assert_eq!(habitat.weights(),(total,50..90));
            for pick in 0..total{
                if (50..90).contains(&pick){
                    for d in 0..2{assert_eq!(habitat.group_for_pick(pick,|b|{assert_eq!(b,2);Some(d)}),Some(1+d as u8));n+=1;}
                }else{assert_eq!(habitat.group_for_pick(pick,|_|panic!("do not reroll another species")),None);}
            }
        }
        assert!(!can_breed());assert!(!shoulder_delay_elapsed(100));assert!(shoulder_delay_elapsed(101));
        assert_eq!(MAX_HEALTH,6.);assert_eq!(ATTACK_ATTRIBUTE,3.);
        println!("PARROT_WEIGHT_VARIANT_OK five=1 two_habitats=1 exact_group_cases={n} shoulder_gt100=1 no_breeding=1");
    }
    #[test]
    fn parrot_actual_held_tame_cookie_and_owner_sit_transactions(){
        let reg=ItemRegistry::new();let foods=[ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,ITEM_TORCHFLOWER_SEEDS,ITEM_PITCHER_POD];
        for id in foods{
            assert!(reg.get(id).is_some(),"food must be registered");
            for d in 0..10{
                let mut p=Parrot::new(5,Variant::Gray).unwrap();let mut inv=Inventory::new();
                inv.set_selected(3);inv.slots[3]=Some(ItemStack::new(&reg,id,2));
                inv.slots[4]=Some(ItemStack::new(&reg,ITEM_COOKIE,1));
                let out=p.interact(&mut inv,&reg,ctx(),|b|{assert_eq!(b,10);Some(d)});
                assert_eq!(out,UseResult::TameAttempt{success:d==0,debited:true});
                assert_eq!(inv.slots[3].unwrap().count,1);assert_eq!(inv.slots[4].unwrap().count,1);
                assert_eq!(p.tamed,d==0);
            }
        }
        let mut p=Parrot::new(9,Variant::RedBlue).unwrap();let mut inv=Inventory::new();
        inv.slots[0]=Some(ItemStack::new(&reg,ITEM_SEEDS,1));let before=inv.clone();let state=p;
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|Some(10)),UseResult::Refused);
        assert_eq!(inv,before);assert_eq!(p,state);
        assert_eq!(p.interact(&mut inv,&reg,UseContext{creative:true,..ctx()},|_|Some(0)),UseResult::TameAttempt{success:true,debited:false});
        assert_eq!(inv,before);assert!(p.tamed);
        // Seeds cannot breed a tamed parrot. Owner grounded only toggles sit.
        assert_eq!(p.interact(&mut inv,&reg,UseContext{owned_by_actor:false,..ctx()},|_|panic!("no tame draw")),UseResult::Pass);
        assert_eq!(p.interact(&mut inv,&reg,UseContext{grounded:false,..ctx()},|_|panic!("no tame draw")),UseResult::Pass);
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|panic!("no tame draw")),UseResult::Sit{ordered:true});
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|panic!("no tame draw")),UseResult::Sit{ordered:false});assert_eq!(inv,before);
        inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COOKIE,2));
        assert_eq!(p.interact(&mut inv,&reg,UseContext{invulnerable:true,..ctx()},|_|panic!("cookie has no tame draw")),UseResult::Cookie{poison_ticks:900,request_lethal_damage:false,debited:true});assert_eq!(inv.slots[0].unwrap().count,1);
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|panic!("cookie has no tame draw")),UseResult::Cookie{poison_ticks:900,request_lethal_damage:true,debited:true});assert_eq!(inv.slots[0],None);
        inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COOKIE,1));
        assert_eq!(p.interact(&mut inv,&reg,UseContext{creative:true,invulnerable:true,..ctx()},|_|panic!("cookie has no tame draw")),UseResult::Cookie{poison_ticks:900,request_lethal_damage:true,debited:false});assert_eq!(inv.slots[0].unwrap().count,1);
        assert_eq!(p.poison_ticks,900);
        println!("PARROT_HELD_CORE_OK six_foods=1 draws60=1 exact_debit=1 invalid_atomic=1 creative_unchanged=1 owner_sit=1 cookie900=1 lethal_request_only=1 no_runtime_activation=1");
    }
}

#[cfg(feature="qa-parrot-flight")]
pub(crate) mod flight{
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub enum Event{Idle,Moved,NearOwner,Blocked,Remote,ClockGap,Refused}
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub struct Flight{pub id:u64,pub last:u64,pub following:bool}
    impl Flight{pub fn new(id:u64,last:u64)->Self{Self{id,last,following:false}}}
}
