//! Isolated QA totem transaction. Official article verifies the effect
//! kinds and exclusions, but exact 1.21.1 durations/hand precedence
//! need the installed game. There is intentionally no default profile.
//! Tests inject a synthetic profile; it is not part of a save or release.
use crate::survival::MAX_HEALTH;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DamageCause{
    Ordinary,
    Void,
    CommandKill,
    /// Poison/starvation paths already specified as nonlethal.
    Nonlethal,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TotemHand{Main,Offhand}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum HandOrder{MainFirst,OffhandFirst}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct QaTotemProfile{
    health:f32,
    regeneration:u32,
    fire_resistance:u32,
    absorption:u32,
    order:HandOrder,
}
impl QaTotemProfile{
    /// Explicit inputs only. A fixture is never described as a measured
    /// Java profile. The application has no automatic numeric fallback.
    pub fn new(health:f32,regeneration:u32,fire_resistance:u32,absorption:u32,order:HandOrder)->Option<Self>{
        if !health.is_finite()||health<=0.||health>MAX_HEALTH||
            ![regeneration,fire_resistance,absorption].into_iter().all(|t|(1..=1_000_000).contains(&t)){return None;}
        Some(Self{health,regeneration,fire_resistance,absorption,order})
    }
    pub fn health(self)->f32{self.health}
    pub fn regeneration_ticks(self)->u32{self.regeneration}
    pub fn fire_ticks(self)->u32{self.fire_resistance}
    pub fn absorption_ticks(self)->u32{self.absorption}
    pub fn hands(self)->[TotemHand;2]{
        match self.order{HandOrder::MainFirst=>[TotemHand::Main,TotemHand::Offhand],HandOrder::OffhandFirst=>[TotemHand::Offhand,TotemHand::Main]}
    }
}

#[cfg(test)]
pub(crate) fn fixture_profile(order:HandOrder)->QaTotemProfile{
    // Deliberately non-vanilla values: prove plumbing, not 1.21.1 timing.
    QaTotemProfile::new(2.5,137,93,61,order).unwrap()
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{alchemy::EffectKind,item::{ItemRegistry,ItemStack,ITEM_TOTEM,ITEM_IRON_CHESTPLATE},survival::{GameMode,SurvivalState}};
    fn setup(order:HandOrder)->(SurvivalState,ItemRegistry){
        let r=ItemRegistry::new();let mut s=SurvivalState::new();
        s.set_qa_totem_profile(Some(fixture_profile(order)));
        (s,r)
    }
    #[test]
    fn totem_qa_profile_is_explicit_and_one_per_lethal_damage(){
        let(mut s,r)=setup(HandOrder::MainFirst);let stack=ItemStack::new(&r,ITEM_TOTEM,1);
        assert_eq!(r.max_stack(ITEM_TOTEM),1);
        s.inventory.slots[0]=Some(stack);s.set_offhand(Some(stack),&r).unwrap();
        s.effects.apply(EffectKind::Poison,0,10.);s.effects.apply(EffectKind::Speed,0,30.);
        s.health=4.;
        assert!(!s.damage(1.));assert_eq!(s.health,3.);assert_eq!(s.inventory.slots[0],Some(stack));
        assert!(!s.damage(100.));assert_eq!(s.take_totem_activation(),Some(TotemHand::Main));assert_eq!(s.take_totem_activation(),None);
        assert!(s.inventory.slots[0].is_none());assert_eq!(s.offhand(),Some(stack));
        assert_eq!(s.health,2.5);assert_eq!(s.absorption(),8.);
        assert!(!s.effects.has(EffectKind::Poison)&&!s.effects.has(EffectKind::Speed));
        for (kind,level,ticks) in [(EffectKind::Regeneration,1,137),(EffectKind::FireResistance,0,93),(EffectKind::Absorption,1,61)]{
            let e=s.effects.get(kind).unwrap();assert_eq!(e.amplifier,level);assert_eq!(e.remaining,ticks as f32/20.);
        }
        assert!(!s.damage(4.));assert_eq!(s.health,2.5);assert_eq!(s.absorption(),4.);assert_eq!(s.offhand(),Some(stack));
        // Another separate lethal hit may use the remaining held item.
        assert!(!s.damage(100.));assert_eq!(s.take_totem_activation(),Some(TotemHand::Offhand));
        assert!(s.offhand().is_none());assert!(s.damage(100.));assert!(s.is_dead());
        let(mut alt,r)=setup(HandOrder::OffhandFirst);
        alt.inventory.slots[0]=Some(stack);alt.set_offhand(Some(stack),&r).unwrap();alt.health=1.;
        assert!(!alt.damage(99.));assert_eq!(alt.take_totem_activation(),Some(TotemHand::Offhand));assert_eq!(alt.inventory.slots[0],Some(stack));
        println!("TOTEM_QA_TRANSACTION_OK fixture=1 lethal=3 nonlethal=2 hand_orders=2 effects=3 clear=2 final_death=1");
    }
    #[test]
    fn totem_qa_guards_void_kill_backpack_no_profile_and_nonlethal(){
        let r=ItemRegistry::new();let stack=ItemStack::new(&r,ITEM_TOTEM,1);
        for cause in [DamageCause::Void,DamageCause::CommandKill]{
            let(mut s,_)=setup(HandOrder::MainFirst);s.health=1.;s.set_offhand(Some(stack),&r).unwrap();
            assert!(s.damage_with_cause(100.,cause));assert_eq!(s.offhand(),Some(stack));assert_eq!(s.take_totem_activation(),None);
        }
        let(mut s,_)=setup(HandOrder::MainFirst);s.inventory.slots[12]=Some(stack);s.health=1.;
        assert!(s.damage(100.));assert_eq!(s.inventory.slots[12],Some(stack));
        let mut s=SurvivalState::new();s.set_offhand(Some(stack),&r).unwrap();s.health=1.;
        assert!(s.damage(100.));assert_eq!(s.offhand(),Some(stack)); // no numeric fallback
        let(mut s,_)=setup(HandOrder::MainFirst);s.inventory.slots[0]=Some(stack);
        s.health=1.25;assert!(!s.damage_with_cause(20.,DamageCause::Nonlethal));assert_eq!(s.health,1.);
        assert_eq!(s.inventory.slots[0],Some(stack));
        s.health=1.25;s.hunger=0.;s.saturation=0.;s.tick(4.);
        assert_eq!(s.health,1.);assert_eq!(s.inventory.slots[0],Some(stack));
        s.health=5.;s.effects.apply_java_periodic(EffectKind::Poison,3,400);s.tick(4.);
        assert!(s.health>=1.);assert_eq!(s.inventory.slots[0],Some(stack));
        s.mode=GameMode::Creative;assert!(!s.damage(100.));assert_eq!(s.inventory.slots[0],Some(stack));
        assert!(QaTotemProfile::new(f32::NAN,1,1,1,HandOrder::MainFirst).is_none());
        assert!(QaTotemProfile::new(1.,0,1,1,HandOrder::MainFirst).is_none());
        println!("TOTEM_QA_GUARDS_OK bypass=2 backpack=1 profile_missing=1 nonlethal=3 creative=1 invalid_profile=2");
    }
    #[test]
    fn totem_qa_reduced_damage_and_environment_no_extra_consumption(){
        let(mut s,r)=setup(HandOrder::MainFirst);
        let stack=ItemStack::new(&r,ITEM_TOTEM,1);s.inventory.slots[0]=Some(stack);
        s.armor[1]=Some(ItemStack::new(&r,ITEM_IRON_CHESTPLATE,1));s.health=4.;
        let (applied,died)=s.damage_reduced(4.,&r);assert!(applied<4.&&!died);assert_eq!(s.inventory.slots[0],Some(stack));
        s.armor[1]=None;s.health=1.;s.set_offhand(Some(stack),&r).unwrap();
        // Multi-step contact: Fire Resistance obtained by first activation
        // prevents the remaining lava steps in this simulation batch.
        assert_eq!(s.tick_environment(2.,false,false,true,&r),4.);
        assert_eq!(s.take_totem_activation(),Some(TotemHand::Main));assert_eq!(s.offhand(),Some(stack));
        assert!(s.effects.has(EffectKind::FireResistance));assert!(!s.is_dead());
        println!("TOTEM_QA_ENVIRONMENT_OK reduced=1 lava_activation=1 second_held=1");
    }
}
