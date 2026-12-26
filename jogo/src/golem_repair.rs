//! Isolated repair transaction. Java 1.21.1 HEALTH_PER_INGOT = 25
//! (Yarn 1.21.1+build.3 constant-values). The caller owns target/scope checks.
use crate::{item::{ItemRegistry,ITEM_IRON_INGOT,persistable_stack},mobs::{Mob,MobKind},survival::SurvivalState};

pub const HEALTH_PER_INGOT:f32=25.;
pub const SEED:u64=910123;
pub const SLUG:&str="qa-reparo-golem";
pub const NAME:&str="QA reparo golem";
pub const ROOT_MARKER:&str="qa-golem-repair-root.txt";
pub const WORLD_MARKER:&str="qa-golem-repair-world.txt";
pub const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA GOLEM REPAIR ROOT 1\n";
pub const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA GOLEM REPAIR WORLD 1\n";


pub fn repair_held(mob:&mut Mob,player:&mut SurvivalState,registry:&ItemRegistry)->bool{
    if mob.kind!=MobKind::Golem || mob.eco_id.is_some() || player.is_dead() {return false;}
    let max=mob.def().max_health;
    if !mob.health.is_finite()||mob.health<=0.||mob.health>=max{return false;}
    let slot=player.inventory.selected;
    let Some(stack)=player.inventory.slots.get(slot).copied().flatten()else{return false;};
    if stack.item!=ITEM_IRON_INGOT||!persistable_stack(stack,registry){return false;}
    if !player.mode.is_creative()&&!player.inventory.consume_from(slot,1){return false;}
    mob.health=(mob.health+HEALTH_PER_INGOT).min(max);true
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::{ItemStack,ITEM_STICK},math::Vec3,survival::GameMode};
    #[test]
    fn golem_repair_transaction_clamps_debits_and_refuses(){
        let r=ItemRegistry::new();let mut p=SurvivalState::new();let mut g=Mob::new(MobKind::Golem,Vec3::new(1.,150.,2.),42);
        p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_IRON_INGOT,4));g.health=40.;
        for (hp,count) in [(65.,3),(90.,2),(100.,1)]{
            assert!(repair_held(&mut g,&mut p,&r));assert_eq!(g.health,hp);assert_eq!(p.inventory.held().unwrap().count,count);
        }
        assert!(!repair_held(&mut g,&mut p,&r));assert_eq!(p.inventory.held().unwrap().count,1);
        p.mode=GameMode::Creative;g.health=42.;assert!(repair_held(&mut g,&mut p,&r));assert_eq!(g.health,67.);assert_eq!(p.inventory.held().unwrap().count,1);
        for hp in [0.,-1.,f32::NAN,f32::INFINITY,100.,101.]{
            g.health=hp;assert!(!repair_held(&mut g,&mut p,&r));assert_eq!(g.health.to_bits(),hp.to_bits());
        }
        g.health=40.;g.eco_id=Some(42);assert!(!repair_held(&mut g,&mut p,&r));g.eco_id=None;
        let mut c=Mob::new(MobKind::Cow,g.pos,44);
        c.health=1.;assert!(!repair_held(&mut c,&mut p,&r));
        p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_STICK,1));assert!(!repair_held(&mut g,&mut p,&r));
        p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_IRON_INGOT,1));p.health=0.;assert!(!repair_held(&mut g,&mut p,&r));
        assert_eq!(g.health,40.);assert_eq!(p.inventory.held().unwrap().count,1);
        println!("GOLEM_REPAIR_TRANSACTION_OK survival_debits=3 creative_debit=0 full_dead_invalid_other_eco_refused=1");
    }
}

#[test]
fn golem_repair_reverses_cracks() {
    use crate::{item::ItemStack, math::Vec3, mob_model::golem_crack_stage};
    let registry = ItemRegistry::new();
    let mut player = SurvivalState::new();
    let mut golem = Mob::new(MobKind::Golem, Vec3::new(1., 150., 2.), 42);
    player.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_IRON_INGOT, 3));
    golem.health = 25.;
    assert_eq!(golem_crack_stage(golem.health), 3);
    for expected in [2, 1, 0] {
        assert!(repair_held(&mut golem, &mut player, &registry));
        assert_eq!(golem_crack_stage(golem.health), expected);
    }
    assert_eq!(golem.health, golem.def().max_health);
    assert!(player.inventory.held().is_none());
}
