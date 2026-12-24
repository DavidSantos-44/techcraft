//! Player-thrown snowball, verified Java 1.21.1 server behavior, in an
//! isolated QA core. Reuse the already-proven throwable launch/clear
//! physics: no separate approximate projectile solver, no normal registry.
//! This module has no App admission or on-disk global archive yet.
use crate::{item::{ItemRegistry,ItemStack,ITEM_SNOWBALL,persistable_stack},
    mobs::MobKind,pearl_kinematics::{Flight,Vec3d},survival::SurvivalState};

/// Java ThrowableProjectile constructor subtracts a float 0.1 from eye Y.
pub const EYE_OFFSET:f64=0.1_f32 as f64;
pub const IMPACT_EVENT:u8=3;
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct PlayerSnowball {
    pub flight:Flight,
    pub item:ItemStack, // Java copies the actual hand item with count one.
    pub creative_owner:bool,
    pub left_owner:bool,
    pub has_been_shot:bool,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct HitEntity {
    pub raw_damage:f32, // zero still calls the thrown damage source in Java.
    pub event:u8,
    pub discard:bool,
}
impl PlayerSnowball {
    /// Builds a candidate before consumption; a rejected launch never
    /// spends the stack. Java has no snowball cooldown. Supplied samples
    /// validate the distribution, not Java's RNG sequence. The full player
    /// origin/singleplayer owner identity is needed in the App adapter.
    pub fn use_held(player:&mut SurvivalState,items:&ItemRegistry,eye:Vec3d,look:Vec3d,
        samples:[f64;6],owner_motion:Vec3d,grounded:bool)->Option<Self>{
        if player.is_dead(){return None;}
        let slot=player.inventory.selected;
        let held=player.inventory.slots.get(slot).copied().flatten()?;
        if held.item!=ITEM_SNOWBALL||!persistable_stack(held,items){return None;}
        let position=[eye[0],eye[1]-EYE_OFFSET,eye[2]];
        let flight=Flight::launch(position,look,samples,owner_motion,grounded)?;
        let creative=player.mode.is_creative();
        if !creative&&!player.inventory.consume_from(slot,1){return None;}
        Some(Self{flight,item:ItemStack{count:1,..held},creative_owner:creative,left_owner:false,has_been_shot:false})
    }
    /// Caller has proven no hit and the Java checkLeftOwner inflated swept
    /// AABB is clear of same-vehicle entities. Once left, the flag stays set.
    /// Clear tick uses the same pre-drag segment and post-drag gravity as pearl.
    pub fn advance_clear(self,in_water:bool,owner_sweep_clear:bool)->Option<Self>{
        Some(Self{flight:self.flight.advance_clear(in_water)?,left_owner:self.left_owner||owner_sweep_clear,has_been_shot:true,..self})
    }
    /// Not a damage or teleport operation yet. The eventual App must use
    /// the actual thrown damage source and exact zero-damage hurt side effects.
    pub fn hit_entity(self,kind:MobKind)->HitEntity{
        HitEntity{raw_damage:if kind==MobKind::Blaze{3.}else{0.},event:IMPACT_EVENT,discard:true}
    }
    pub fn hit_block(self)->u8{IMPACT_EVENT}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{item::{ItemName,ITEM_EGG},survival::GameMode};
    fn near(a:f64,b:f64){assert!((a-b).abs()<1e-12,"{a} != {b}");}
    #[test]
    fn snowball_qa_player_launch_origin_stack_creative_no_cooldown(){
        let r=ItemRegistry::new();let mut state=SurvivalState::new();
        let mut stack=ItemStack::new(&r,ITEM_SNOWBALL,3);stack.name=ItemName::new("Neve QA");state.inventory.slots[0]=Some(stack);
        let eye=[10.5,100.62,4.5];let look=[0.,0.,1.];let mid=[0.5;6];let own=[0.1,0.3,-0.2];
        let first=PlayerSnowball::use_held(&mut state,&r,eye,look,mid,own,true).unwrap();
        assert_eq!(first.item,ItemStack{count:1,..stack});near(first.flight.position[1],eye[1]-0.1_f32 as f64);
        near(first.flight.motion[0],0.1);near(first.flight.motion[1],0.);near(first.flight.motion[2],1.3);
        assert!(!first.left_owner&&!first.has_been_shot&&!first.creative_owner);
        let second=PlayerSnowball::use_held(&mut state,&r,eye,look,mid,own,false).unwrap();
        near(second.flight.motion[1],0.3);assert_eq!(state.inventory.held().unwrap().count,1);
        let before=state.inventory.clone();assert!(PlayerSnowball::use_held(&mut state,&r,eye,look,[1.;6],own,true).is_none());assert_eq!(state.inventory,before);
        state.mode=GameMode::Creative;let third=PlayerSnowball::use_held(&mut state,&r,eye,look,mid,own,true).unwrap();
        assert!(third.creative_owner);assert_eq!(state.inventory,before);
        state.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_EGG,1));assert!(PlayerSnowball::use_held(&mut state,&r,eye,look,mid,own,true).is_none());
        println!("PLAYER_SNOWBALL_LAUNCH_CORE_OK survival2=1 creative1=1 no_cooldown=1 named_copy=1 exact_anchor=1 air_inherit=1 invalid_refused=1 wrong_item=1");
    }
    #[test]
    fn snowball_qa_clear_air_water_and_hit_contract(){
        let r=ItemRegistry::new();let mut s=SurvivalState::new();s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_SNOWBALL,1));
        let p=PlayerSnowball::use_held(&mut s,&r,[2.,100.,3.],[0.,0.,1.],[0.5;6],[0.;3],true).unwrap();
        let a=p.advance_clear(false,false).unwrap();near(a.flight.position[2],p.flight.position[2]+1.5);near(a.flight.motion[1],-0.03);near(a.flight.motion[2],1.5*0.99_f32 as f64);
        assert!(a.has_been_shot&&!a.left_owner);
        let b=a.advance_clear(true,true).unwrap();near(b.flight.position[2],a.flight.position[2]+a.flight.motion[2]);near(b.flight.motion[2],a.flight.motion[2]*0.8_f32 as f64);near(b.flight.motion[1],-0.03*0.8_f32 as f64-0.03);
        assert!(b.left_owner&&b.advance_clear(false,false).unwrap().left_owner);
        assert_eq!(b.hit_entity(MobKind::Blaze),HitEntity{raw_damage:3.,event:3,discard:true});
        for kind in [MobKind::Cow,MobKind::Skeleton,MobKind::Golem,MobKind::Piglin] {assert_eq!(b.hit_entity(kind),HitEntity{raw_damage:0.,event:3,discard:true});}
        assert_eq!(b.hit_block(),3);
        println!("PLAYER_SNOWBALL_FLIGHT_CORE_OK air=1 water=1 left_owner_once=1 blaze3=1 zero4=1 event3=1 discard=1");
    }
}
