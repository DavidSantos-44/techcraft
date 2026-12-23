use jogo_voxel::{
    alchemy::{EffectKind, PotionKind,PotionSpec,PotionVariant},
    eating::{EatingUse,EAT_TICKS},
    item::{ItemRegistry,ItemStack,ITEM_GOLDEN_APPLE,ITEM_MILK_BUCKET,ITEM_BUCKET},
    milk::{finish_drinking,BucketUse},
    survival::{SurvivalState,GameMode}, save::{game_to_bytes,game_from_bytes,save_version_of,
        PlayerSave,SAVE_VERSION_FOOD_EXHAUSTION,SAVE_VERSION_ABSORPTION,SAVE_VERSION_EFFECT_PHASE,SAVE_VERSION},
    math::Vec3,world::World,
};

fn apple(p:&mut SurvivalState, items:&ItemRegistry) {
    p.inventory.slots[0]=Some(ItemStack::new(items,ITEM_GOLDEN_APPLE,1));
    assert!(p.eat_selected(items));
    assert!(p.inventory.slots[0].is_none());
}

#[test]
fn maca_dourada_32_ticks_escudo_extra_e_regeneracao() {
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    p.health=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_GOLDEN_APPLE,1));
    let mut eat=EatingUse::default();
    assert!(eat.begin(&p,&items)); // com fome 20, ainda pode comer
    for _ in 1..EAT_TICKS {
        assert!(eat.advance(0.05,true,&mut p,&items).is_none());
        assert_eq!(p.absorption(),0.);
    }
    assert!(eat.advance(0.05,true,&mut p,&items).is_some());
    assert!(p.inventory.slots[0].is_none());
    assert_eq!(p.health,10.);
    assert_eq!(p.absorption(),4.);
    assert_eq!(p.effects.get(EffectKind::Absorption).unwrap().remaining,120.);
    assert_eq!(p.effects.amplifier(EffectKind::Absorption),Some(0));
    assert_eq!(p.effects.amplifier(EffectKind::Regeneration),Some(1));
    assert_eq!(p.effects.get(EffectKind::Regeneration).unwrap().remaining,5.);
    p.tick(0.05);
    assert_eq!(p.health,11.);
    assert!(!p.damage(2.));
    assert_eq!((p.health,p.absorption()),(11.,2.));
    assert!(!p.damage(3.));
    assert_eq!((p.health,p.absorption()),(10.,0.));
    assert!(p.effects.has(EffectKind::Absorption)); // só próximo tick
    p.tick(0.05);
    assert!(!p.effects.has(EffectKind::Absorption));
    assert_eq!(p.health,10.);
    assert_eq!(EffectKind::Absorption.id(),17);
    let spec=PotionSpec{kind:PotionKind::Effect(EffectKind::Absorption),variant:PotionVariant::Base,splash:false};
    assert!(!spec.is_valid());
    println!("GOLDEN_APPLE_ABSORPTION_OK eat_ticks=32 shield=4 health_damage=1 regen_first_tick=1");
}

#[test]
fn reaplica_sem_empilhar_escudo_e_remove_exatamente_no_tick_2400() {
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    apple(&mut p,&items);
    p.damage(1.5);
    assert_eq!(p.absorption(),2.5);
    p.tick(0.05);
    apple(&mut p,&items);
    assert_eq!(p.absorption(),4.);
    apple(&mut p,&items);
    assert_eq!(p.absorption(),4.);
    for _ in 0..2399 {
        for dt in [0.017,0.013,0.020] { p.tick(dt); }
    }
    assert_eq!(p.absorption(),4.);
    assert!((p.effects.get(EffectKind::Absorption).unwrap().remaining-0.05).abs()<1e-5);
    p.tick(0.05);
    assert_eq!(p.absorption(),0.);
    assert!(!p.effects.has(EffectKind::Absorption));
    assert_eq!(p.health,20.);
    println!("ABSORPTION_EXPIRES_OK ticks=2400 reapplied=2 max_points=4");
}

#[test]
fn absorcao_depois_das_reducoes_e_tambem_danos_periodicos() {
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    apple(&mut p,&items);
    p.effects.remove(EffectKind::Regeneration);
    p.effects.apply(EffectKind::Resistance,0,10.);
    let (applied,died)=p.damage_reduced(5.,&items);
    assert!(!died);
    assert!((applied-4.).abs()<1e-5);
    assert_eq!((p.health,p.absorption()),(20.,0.));
    p.tick(0.05);
    assert!(!p.effects.has(EffectKind::Absorption));
    p.clear_effects();
    apple(&mut p,&items);
    p.effects.remove(EffectKind::Regeneration);
    p.hunger=10.; p.health=10.;
    p.effects.restore(EffectKind::Poison,0,5.,1.2);
    p.effects.restore(EffectKind::Wither,0,5.,1.95);
    p.tick(0.05);
    assert_eq!((p.health,p.absorption()),(10.,2.));
    p.effects.remove(EffectKind::Poison);
    p.effects.remove(EffectKind::Wither);
    p.hunger=0.;
    p.tick(4.);
    assert_eq!((p.health,p.absorption()),(10.,1.));
    p.hunger=10.;
    p.health=1.;
    p.effects.restore(EffectKind::Poison,0,5.,1.2);
    p.tick(0.05);
    assert_eq!((p.health,p.absorption()),(1.,1.));
    p.effects.remove(EffectKind::Poison);
    p.mode=GameMode::Creative;
    p.damage(50.);
    assert_eq!((p.health,p.absorption()),(1.,1.));
    p.mode=GameMode::Survival;
    assert!(p.damage(2.));
    p.die_and_respawn();
    assert_eq!((p.health,p.absorption()),(20.,0.));
    assert!(!p.effects.has(EffectKind::Absorption));
    println!("ABSORPTION_DAMAGE_OK reduced=1 poison=1 wither=1 starvation=1 creative=1 respawn=1");
}

#[test]
fn save_preserva_absorcao_parcial_e_leite_tira_sem_dobrar() {
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    apple(&mut p,&items);
    p.damage(1.5);
    p.add_exhaustion(1.7);
    p.phantom_rest.advance(1.);
    p.effects.apply(EffectKind::Hunger,0,30.);
    let pos=Vec3::new(0.5,90.,0.5);
    let world=World::new(17);
    let encode=|p:SurvivalState|game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,p)),&Default::default());
    let old=encode(SurvivalState::new());
    assert_eq!(save_version_of(&old),Some(SAVE_VERSION));
    assert_eq!(game_from_bytes(&old).unwrap().player.unwrap().survival.absorption(),0.);
    let bytes=encode(p.clone());
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_EFFECT_PHASE));
    let n=bytes.len();
    assert_eq!(u32::from_le_bytes(bytes[n-12..n-8].try_into().unwrap()),SAVE_VERSION_ABSORPTION);
    assert_eq!(&bytes[n-8..n-4],b"EPH1");
    assert_eq!(u32::from_le_bytes(bytes[n-24..n-20].try_into().unwrap()),SAVE_VERSION_FOOD_EXHAUSTION);
    assert_eq!(&bytes[n-20..n-16],b"ABS1");
    let mut q=game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert_eq!(q.absorption(),2.5);
    assert_eq!(q.effects,p.effects);
    assert_eq!(q.exhaustion,p.exhaustion);
    assert_eq!(q.phantom_rest,p.phantom_rest);
    q.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_MILK_BUCKET,1));
    assert_eq!(finish_drinking(&mut q,&items),BucketUse::Applied);
    assert_eq!(q.absorption(),0.);
    assert!(q.effects.is_empty());
    let q=game_from_bytes(&encode(q)).unwrap().player.unwrap().survival;
    assert_eq!(q.absorption(),0.);
    assert_eq!(q.inventory.slots[0].unwrap().item,ITEM_BUCKET);
    assert_eq!(q.exhaustion,p.exhaustion);
    println!("ABSORPTION_SAVE_OK shield=2.5 rest=1 hunger=1 milk=1 reopens=2");
}

#[test]
fn enchanted_golden_apple_registry_duration_shield_and_save(){
    use jogo_voxel::item::ITEM_ENCHANTED_GOLDEN_APPLE as APPLE;
    let items=ItemRegistry::new();let def=items.get(APPLE).unwrap();
    assert_eq!(def.id.0,797);assert_eq!(def.max_stack,64);
    assert!(!jogo_voxel::crafting::recipes().iter().any(|r|r.output==APPLE));
    let food=def.food.unwrap();assert_eq!((food.hunger,food.saturation),(4,9.6));
    let mut p=SurvivalState::new();p.health=10.;p.hunger=16.;p.saturation=0.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,APPLE,2));
    let mut eat=EatingUse::default();assert!(eat.begin(&p,&items));
    for _ in 1..EAT_TICKS{assert!(eat.advance(0.05,true,&mut p,&items).is_none());assert_eq!(p.absorption(),0.);}
    assert!(eat.advance(0.05,true,&mut p,&items).is_some());
    assert_eq!(p.inventory.held().unwrap().count,1);assert_eq!((p.hunger,p.saturation),(20.,9.6));
    for (k,amp,secs) in [(EffectKind::Regeneration,1,20.),(EffectKind::Resistance,0,300.),
        (EffectKind::FireResistance,0,300.),(EffectKind::Absorption,3,120.)]{
        let e=p.effects.get(k).unwrap();assert_eq!((e.amplifier,e.remaining),(amp,secs));
    }
    assert_eq!(p.absorption(),16.);
    assert!((p.damage_reduced(5.,&items).0-4.).abs()<1e-6);assert_eq!(p.absorption(),12.);
    assert_eq!(p.health,10.);
    let pos=Vec3::new(0.5,90.,0.5);let w=World::new(797);
    let encode=|s|game_to_bytes(&w,Some(&PlayerSave::new(pos,0.,0.,pos,s)),&Default::default());
    let bytes=encode(p.clone());let mut q=game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert_eq!(q.effects,p.effects);assert_eq!(q.absorption(),12.);assert_eq!(q.inventory.held(),p.inventory.held());
    assert_eq!(encode(q.clone()),bytes);
    assert!(q.can_eat_selected(&items));assert!(q.eat_selected(&items));assert_eq!(q.absorption(),16.);
    assert!(q.inventory.held().is_none());
    q.damage(5.);apple(&mut q,&items);assert_eq!(q.effects.amplifier(EffectKind::Absorption),Some(3));assert_eq!(q.absorption(),11.);
    q.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_MILK_BUCKET,1));
    assert_eq!(finish_drinking(&mut q,&items),BucketUse::Applied);
    assert_eq!(q.absorption(),0.);assert!(q.effects.is_empty());
    let q=game_from_bytes(&encode(q)).unwrap().player.unwrap().survival;assert_eq!(q.inventory.held().unwrap().item,ITEM_BUCKET);
    assert_eq!(q.absorption(),0.);assert!(q.effects.is_empty());
    println!("ENCHANTED_GOLDEN_APPLE_CORE_OK stack=64 recipes=0 eat=32 nutrition=4 saturation=9.6 regen=400 resistance=6000 fire=6000 absorption=2400 shield=16 reopens=2");
}

#[test]
fn enchanted_golden_apple_expires_four_effects_and_protects_fire(){
    use jogo_voxel::item::ITEM_ENCHANTED_GOLDEN_APPLE;
    let items=ItemRegistry::new();let mut p=SurvivalState::new();p.health=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_ENCHANTED_GOLDEN_APPLE,1));
    assert!(p.eat_selected(&items));
    assert_eq!(p.tick_environment_rain(0.5,false,false,true,false,false,&items),0.);
    assert_eq!(p.absorption(),16.);
    for _ in 0..399{p.tick(0.05);}
    assert!(p.effects.has(EffectKind::Regeneration));
    p.tick(0.05);assert!(!p.effects.has(EffectKind::Regeneration));
    for _ in 400..2399{p.tick(0.05);}
    assert_eq!(p.absorption(),16.);p.tick(0.05);assert_eq!(p.absorption(),0.);
    for _ in 2400..5999{p.tick(0.05);}
    assert!(p.effects.has(EffectKind::FireResistance));assert!(p.effects.has(EffectKind::Resistance));
    p.tick(0.05);assert!(!p.effects.has(EffectKind::FireResistance));assert!(!p.effects.has(EffectKind::Resistance));
    assert!(p.tick_environment_rain(0.5,false,false,true,false,false,&items)>0.);
    println!("ENCHANTED_GOLDEN_APPLE_EXPIRY_OK regen=400 absorption=2400 fire=6000 resistance=6000 lava=immune_then_damage");
}

#[cfg(feature="experimental-hidden-effects")]
#[test]
fn enchanted_apple_hidden_regeneration_and_resistance_reopen(){
    use jogo_voxel::item::ITEM_ENCHANTED_GOLDEN_APPLE;
    let items=ItemRegistry::new();let mut p=SurvivalState::new();
    p.apply_player_effect(EffectKind::Regeneration,0,30.);
    p.apply_player_effect(EffectKind::Resistance,1,5.);
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_ENCHANTED_GOLDEN_APPLE,1));
    assert!(p.eat_selected(&items));
    assert_eq!(p.effects.amplifier(EffectKind::Regeneration),Some(1));
    assert_eq!(p.effects.amplifier(EffectKind::Resistance),Some(1));
    let pos=Vec3::new(0.5,90.,0.5);let w=World::new(797);
    let encode=|s|game_to_bytes(&w,Some(&PlayerSave::new(pos,0.,0.,pos,s)),&Default::default());
    let bytes=encode(p.clone());let mut q=game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert_eq!(encode(q.clone()),bytes);
    for _ in 0..100{q.tick(0.05);}
    assert_eq!(q.effects.amplifier(EffectKind::Resistance),Some(0));
    assert!((q.effects.get(EffectKind::Resistance).unwrap().remaining-295.).abs()<0.001);
    for _ in 100..400{q.tick(0.05);}
    assert_eq!(q.effects.amplifier(EffectKind::Regeneration),Some(0));
    assert!((q.effects.get(EffectKind::Regeneration).unwrap().remaining-10.).abs()<0.001);
    assert_eq!(q.absorption(),16.);
    let bytes=encode(q);let r=game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert_eq!(encode(r),bytes);
    println!("ENCHANTED_APPLE_HIDDEN_OVERLAP_OK regen=200 resistance=5900 reopens=2 shield=16");
}
