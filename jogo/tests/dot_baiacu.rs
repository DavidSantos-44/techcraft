use jogo_voxel::{
    alchemy::{EffectKind,EffectSet,PotionKind,PotionSpec,PotionVariant,is_brewing_ingredient},
    eating::{EatingUse,EAT_TICKS},
    item::{ItemRegistry,ItemStack,ITEM_PUFFERFISH,ITEM_MILK_BUCKET,ITEM_BUCKET},
    math::Vec3,milk::{finish_drinking,BucketUse},
    save::{game_from_bytes,game_to_bytes,save_version_of,PlayerSave,SAVE_VERSION_EFFECT_PHASE,SAVE_VERSION_FOOD_EXHAUSTION},
    survival::SurvivalState,world::World,
};

#[test]
fn veneno_ii_java_1200_ticks_cem_pulsos_sem_drift() {
    for mixed in [false,true] {
        let mut effects=EffectSet::new();
        effects.apply_java_periodic(EffectKind::Poison,1,1200);
        let mut hits=Vec::new();
        for tick in 1..=1200 {
            let mut count=0;
            let dts:&[f32]=if mixed {&[0.017,0.013,0.020]} else {&[0.05]};
            for &dt in dts {count+=effects.tick(dt).iter().map(|(_,n)|n).sum::<u32>();}
            if count!=0 {assert_eq!(count,1);hits.push(tick);}
        }
        assert_eq!(hits,(1..1200).step_by(12).collect::<Vec<_>>());
        assert_eq!(hits.len(),100);
        assert!(effects.is_empty());
    }
    println!("PUFFER_POISON_TICKS_OK period=12 duration=1200 pulses=100 first=1 last=1189");
}

#[test]
fn baiacu_alimenta_e_aplica_todos_os_efeitos_depois_do_tick_32() {
    let r=ItemRegistry::new();
    let mut p=SurvivalState::new();
    p.hunger=10.;p.saturation=0.;
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_PUFFERFISH,2));
    assert!(is_brewing_ingredient(ITEM_PUFFERFISH));
    let mut use_food=EatingUse::default();
    assert!(use_food.begin(&p,&r));
    for _ in 1..EAT_TICKS {
        assert!(use_food.advance(0.05,true,&mut p,&r).is_none());
        assert!(p.effects.is_empty());
    }
    let complete=use_food.advance(0.05,true,&mut p,&r).unwrap();
    assert_eq!(complete.item,ITEM_PUFFERFISH);
    assert_eq!(p.inventory.slots[0].unwrap().count,1);
    assert_eq!(p.hunger,11.);
    assert!((p.saturation-0.2).abs()<1e-6);
    for (kind,level,duration) in [(EffectKind::Poison,1,60.),(EffectKind::Hunger,2,15.),(EffectKind::Nausea,0,15.)] {
        let e=p.effects.get(kind).unwrap();
        assert_eq!((e.amplifier,e.remaining),(level,duration));
    }
    assert_eq!(p.effects.len(),3);
    p.tick(0.05);
    assert_eq!(p.health,19.);
    assert!((p.exhaustion-0.015).abs()<1e-6);
    for _ in 1..300 {p.tick(0.05);}
    assert!(!p.effects.has(EffectKind::Hunger) && !p.effects.has(EffectKind::Nausea));
    assert_eq!(p.effects.get(EffectKind::Poison).unwrap().remaining,45.);
    assert_eq!(p.health,1.);
    assert_eq!(EffectKind::Nausea.id(),18);
    assert!(!PotionSpec{kind:PotionKind::Effect(EffectKind::Nausea),variant:PotionVariant::Base,splash:false}.is_valid());
    println!("PUFFER_FOOD_OK eat_ticks=32 hunger=1 saturation=0.2 poison_ii=1200 hunger_iii=300 nausea_i=300");
}

#[test]
fn baiacu_save_preserva_cadencia_e_leite_limpa_tres_efeitos() {
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    p.hunger=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUFFERFISH,1));
    assert!(p.eat_selected(&items));
    for _ in 0..9 {p.tick(0.05);}
    p.tick(0.021);
    let pos=Vec3::new(0.5,90.,0.5);
    let world=World::new(7);
    let bytes=game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,p.clone())),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_EFFECT_PHASE));
    let n=bytes.len();
    assert_eq!(u32::from_le_bytes(bytes[n-12..n-8].try_into().unwrap()),SAVE_VERSION_FOOD_EXHAUSTION);
    let mut loaded=game_from_bytes(&bytes).unwrap().player.unwrap().survival;
    assert_eq!(p.effects,loaded.effects);
    assert_eq!(p.exhaustion,loaded.exhaustion);
    for _ in 0..40 {
        loaded.tick(0.05);p.tick(0.05);
        assert_eq!(p.effects,loaded.effects);
        assert_eq!(p.health,loaded.health);
        assert_eq!(p.exhaustion,loaded.exhaustion);
    }
    loaded.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_MILK_BUCKET,1));
    assert_eq!(finish_drinking(&mut loaded,&items),BucketUse::Applied);
    assert!(loaded.effects.is_empty());
    assert_eq!(loaded.inventory.slots[0].unwrap().item,ITEM_BUCKET);
    let bytes2=game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,loaded)),&Default::default());
    assert_ne!(save_version_of(&bytes2),Some(SAVE_VERSION_EFFECT_PHASE));
    assert!(game_from_bytes(&bytes2).unwrap().player.unwrap().survival.effects.is_empty());
    println!("PUFFER_SAVE_OK reopens=2 subtick=1 trace_exact=1 milk=1");
}

#[test]
fn baiacu_nao_consumido_se_cancelar_ou_fome_cheia() {
    let r=ItemRegistry::new();let mut p=SurvivalState::new();
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_PUFFERFISH,2));
    let mut use_food=EatingUse::default();
    assert!(!use_food.begin(&p,&r));
    p.hunger=10.;
    assert!(use_food.begin(&p,&r));
    for _ in 0..12 {assert!(use_food.advance(0.05,true,&mut p,&r).is_none());}
    assert!(use_food.advance(0.05,false,&mut p,&r).is_none());
    assert_eq!(p.inventory.slots[0].unwrap().count,2);
    assert!(p.effects.is_empty());
}
