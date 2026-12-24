use jogo_voxel::{
    alchemy::{EffectKind, is_brewing_ingredient},
    eating::{EatingUse, EAT_TICKS},
    item::{ItemRegistry, ItemStack, ITEM_SPIDER_EYE, ITEM_FERMENTED_SPIDER_EYE, ITEM_MILK_BUCKET, ITEM_BUCKET},
    milk::{finish_drinking, BucketUse},
    math::Vec3,
    save::{game_to_bytes, game_from_bytes, PlayerSave},
    survival::SurvivalState,
    world::World,
};

fn hungry(items: &ItemRegistry) -> SurvivalState {
    let mut p=SurvivalState::new();
    p.hunger=10.;
    p.saturation=0.;
    p.inventory.slots[0]=Some(ItemStack::new(items,ITEM_SPIDER_EYE,2));
    p
}

#[test]
fn olho_de_aranha_consume_no_tick_32_e_aplica_veneno_i() {
    let items=ItemRegistry::new();
    let mut p=hungry(&items);
    let mut eat=EatingUse::default();
    assert!(is_brewing_ingredient(ITEM_SPIDER_EYE));
    assert!(items.get(ITEM_FERMENTED_SPIDER_EYE).unwrap().food.is_none());
    assert!(eat.begin(&p,&items));
    for _ in 1..EAT_TICKS {
        assert!(eat.advance(0.05,true,&mut p,&items).is_none());
        assert_eq!(p.inventory.slots[0].unwrap().count,2);
        assert!(p.effects.is_empty());
    }
    let completion=eat.advance(0.05,true,&mut p,&items).unwrap();
    assert!(completion.consumed);
    assert_eq!(completion.item,ITEM_SPIDER_EYE);
    assert_eq!(p.hunger,12.);
    assert!((p.saturation-3.2).abs()<1e-6);
    assert_eq!(p.inventory.slots[0].unwrap().count,1);
    assert_eq!(p.effects.get(EffectKind::Poison).unwrap().remaining,5.);
    assert_eq!(p.effects.amplifier(EffectKind::Poison),Some(0));
    let mut hits=Vec::new();
    for tick in 1..=100 {
        let before=p.health;
        p.tick(0.05);
        if p.health<before { hits.push(tick); }
    }
    assert_eq!(hits,[1,26,51,76]);
    assert_eq!(p.health,16.);
    assert!(!p.effects.has(EffectKind::Poison));
    println!("SPIDER_EYE_FOOD_OK ticks=32 hunger=2 saturation=3.2 poison_ticks=100 hits=4");
}

#[test]
fn olho_interrompido_fome_cheia_e_veneno_mais_forte() {
    let items=ItemRegistry::new();
    let mut p=hungry(&items);
    let mut eat=EatingUse::default();
    assert!(eat.begin(&p,&items));
    for _ in 0..12 { assert!(eat.advance(0.05,true,&mut p,&items).is_none()); }
    assert!(eat.advance(0.05,false,&mut p,&items).is_none());
    assert!(p.effects.is_empty());
    assert_eq!(p.inventory.slots[0].unwrap().count,2);
    p.hunger=20.;
    assert!(!eat.begin(&p,&items));
    assert!(!p.eat_selected(&items));
    p.hunger=10.;
    p.effects.restore(EffectKind::Poison,1,10.,0.30);
    let before=p.effects;
    assert!(p.eat_selected(&items));
    assert_eq!(p.effects,before);
}

#[test]
fn olho_veneno_preserva_fase_ao_reabrir_e_leite_limpa() {
    let items=ItemRegistry::new();
    let mut original=hungry(&items);
    assert!(original.eat_selected(&items));
    for _ in 0..32 { original.tick(0.05); }
    let pos=Vec3::new(0.5,91.,0.5);
    let world=World::new(7);
    let player=PlayerSave::new(pos,0.,0.,pos,original.clone());
    let mut loaded=game_from_bytes(&game_to_bytes(&world,Some(&player),&Default::default()))
        .unwrap().player.unwrap().survival;
    assert_eq!(loaded.effects,original.effects);
    for _ in 32..100 { loaded.tick(0.05); original.tick(0.05); assert_eq!(loaded.health,original.health); }
    assert_eq!(loaded.health,16.);
    assert!(loaded.effects.is_empty());
    loaded.hunger=10.;
    assert!(loaded.eat_selected(&items));
    loaded.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_MILK_BUCKET,1));
    assert_eq!(finish_drinking(&mut loaded,&items),BucketUse::Applied);
    assert!(!loaded.effects.has(EffectKind::Poison));
    assert_eq!(loaded.inventory.slots[0].unwrap().item,ITEM_BUCKET);
    loaded.health=0.5;
    loaded.effects.restore(EffectKind::Poison,0,5.,1.2);
    loaded.tick(0.05);
    assert_eq!(loaded.health,0.5,"veneno nao cura vida fracionaria");
    println!("SPIDER_EYE_SAVE_OK reopened=1 milk=1 health_preserved=1");
}
