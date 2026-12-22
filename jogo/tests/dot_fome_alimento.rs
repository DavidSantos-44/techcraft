use jogo_voxel::{
    alchemy::{EffectKind,EffectSet,PotionSpec,PotionKind,PotionVariant},
    item::{ItemRegistry,ItemStack,ITEM_RAW_CHICKEN,ITEM_ROTTEN_FLESH,ITEM_COOKED_CHICKEN,ITEM_MILK_BUCKET,ITEM_BUCKET},
    milk::{finish_drinking,BucketUse},
    survival::{SurvivalState,GameMode},
    eating::EatingUse,
    save::{game_from_bytes,game_to_bytes,PlayerSave},
    world::World,math::Vec3,
};

#[test]
fn fome_exaustao_exata_a_20_hz_e_em_frames_picados() {
    for (level,duration,ticks) in [(0,30.,600),(2,15.,300)] {
        let mut effects=EffectSet::new();
        effects.apply(EffectKind::Hunger,level,duration);
        let mut count=0;
        for tick in 1..=ticks {
            count+=effects.tick(0.05).iter().map(|(_,n)|n).sum::<u32>();
            assert_eq!(count,tick);
        }
        assert!(effects.is_empty());
        assert!(effects.tick(1.).is_empty());
        effects.apply(EffectKind::Hunger,level,duration);
        let mut mixed=0;
        for _ in 0..ticks { for dt in [0.017,0.013,0.020] {
            mixed+=effects.tick(dt).iter().map(|(_,n)|n).sum::<u32>();
        }}
        assert_eq!(mixed,ticks);
        assert!(effects.is_empty());
        let mut player=SurvivalState::new();
        player.hunger=10.;
        player.saturation=0.;
        player.effects.apply(EffectKind::Hunger,level,duration);
        player.tick(duration+4.);
        let exhaustion=0.005*(f32::from(level)+1.)*ticks as f32;
        assert_eq!(player.hunger,10.-(exhaustion/4.).floor());
        assert!((player.exhaustion-exhaustion%4.).abs()<1e-5);
        assert_eq!(player.health,20.);
        assert!(player.effects.is_empty());
    }
    assert_eq!(EffectKind::Hunger.id(),16);
    let spec=PotionSpec{kind:PotionKind::Effect(EffectKind::Hunger),variant:PotionVariant::Base,splash:false};
    assert!(!spec.is_valid());
    assert!(spec.effect().is_none());
    println!("HUNGER_TICKS_OK hunger_i=600 exhaustion_i=3 hunger_iii=300 exhaustion_iii=4.5");
}

#[test]
fn carnes_de_risco_sorteiam_so_apos_consumir_e_nao_empilham_niveis() {
    let items=ItemRegistry::new();
    for (item,chance) in [(ITEM_RAW_CHICKEN,30),(ITEM_ROTTEN_FLESH,80),(ITEM_COOKED_CHICKEN,0)] {
        let mut p=SurvivalState::new();
        let mut hits=0;
        for _ in 0..10000 {
            p.hunger=10.;
            p.effects.clear();
            p.inventory.slots[0]=Some(ItemStack::new(&items,item,1));
            assert!(p.eat_selected(&items));
            if let Some(effect)=p.effects.get(EffectKind::Hunger) {
                hits+=1;
                assert_eq!(effect.amplifier,0);
                assert_eq!(effect.remaining,30.);
            }
        }
        assert!((hits - chance*100i32).abs()<=200,"amostra {item:?}: {hits}");
        println!("HUNGER_FOOD_ROLL item={} samples=10000 hits={hits}",item.0);
        if chance==0 { assert_eq!(hits,0); assert_eq!(p.use_counter,0); }
        else { assert_eq!(p.use_counter,10000); }
    }
    let mut p=SurvivalState::new();
    p.hunger=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_ROTTEN_FLESH,2));
    let mut eat=EatingUse::default();
    assert!(eat.begin(&p,&items));
    for _ in 0..10 { assert!(eat.advance(0.05,true,&mut p,&items).is_none()); }
    assert!(eat.advance(0.05,false,&mut p,&items).is_none());
    assert_eq!(p.use_counter,0);
    assert_eq!(p.inventory.slots[0].unwrap().count,2);
    assert!(p.effects.is_empty());
    p.effects.apply(EffectKind::Hunger,2,15.);
    assert!(p.eat_selected(&items));
    assert_eq!(p.effects.amplifier(EffectKind::Hunger),Some(2));
    assert_eq!(p.effects.len(),1);
}

#[test]
fn fome_reabre_em_meio_tick_leite_limpa_e_criativo_nao_drena() {
    let items=ItemRegistry::new();
    let mut p=SurvivalState::new();
    p.hunger=10.;
    p.saturation=0.;
    p.effects.apply(EffectKind::Hunger,0,30.);
    p.tick(0.073);
    let pos=Vec3::new(0.5,90.,0.5);
    let player=PlayerSave::new(pos,0.,0.,pos,p.clone());
    let world=World::new(7);
    let mut loaded=game_from_bytes(&game_to_bytes(&world,Some(&player),&Default::default()))
        .unwrap().player.unwrap().survival;
    assert_eq!(loaded.effects,p.effects);
    assert_eq!(loaded.exhaustion,p.exhaustion);
    for _ in 0..600 { p.tick(0.05); loaded.tick(0.05); assert_eq!(p.effects,loaded.effects); assert_eq!(p.exhaustion,loaded.exhaustion); }
    assert!(!loaded.effects.has(EffectKind::Hunger));
    assert!((loaded.exhaustion-3.).abs()<0.001);
    assert_eq!(loaded.hunger,10.);
    loaded.effects.apply(EffectKind::Hunger,2,15.);
    loaded.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_MILK_BUCKET,1));
    assert_eq!(finish_drinking(&mut loaded,&items),BucketUse::Applied);
    assert!(!loaded.effects.has(EffectKind::Hunger));
    assert_eq!(loaded.inventory.slots[0].unwrap().item,ITEM_BUCKET);
    let before=loaded.exhaustion;
    loaded.effects.apply(EffectKind::Hunger,0,30.);
    loaded.mode=GameMode::Creative;
    loaded.tick(31.);
    assert_eq!(loaded.exhaustion,before);
    assert!(!loaded.effects.has(EffectKind::Hunger));
    println!("HUNGER_SAVE_OK resumed=1 milk=1 creative=1");
}

#[test]
fn exaustao_sem_fome_persiste_com_backup_e_relogio() {
    use jogo_voxel::save::{save_game,load_game,save_version_of,version_backup_path,SAVE_VERSION_FOOD_EXHAUSTION,SAVE_VERSION};
    let world=World::new(19);
    let pos=Vec3::new(0.5,90.,0.5);
    let mut player=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    let root=std::env::temp_dir().join(format!("techcraft-food-save-{}",std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path=root.join("mundo.dvxl");
    let extras=Default::default();
    let legacy=game_to_bytes(&world,Some(&player),&extras);
    assert_eq!(save_version_of(&legacy),Some(SAVE_VERSION));
    std::fs::write(&path,&legacy).unwrap();
    assert_eq!(load_game(&path).unwrap().player.unwrap().survival.exhaustion,0.0);
    player.survival.add_exhaustion(3.9);
    player.survival.phantom_rest.advance(600.);
    save_game(&world,&player,&extras,&path).unwrap();
    assert_eq!(std::fs::read(version_backup_path(&path,SAVE_VERSION)).unwrap(),legacy);
    let first=std::fs::read(&path).unwrap();
    assert_eq!(save_version_of(&first),Some(SAVE_VERSION_FOOD_EXHAUSTION));
    let mut restored=load_game(&path).unwrap().player.unwrap();
    assert_eq!(restored.survival.exhaustion,player.survival.exhaustion);
    assert_eq!(restored.survival.phantom_rest,player.survival.phantom_rest);
    restored.survival.saturation=0.;
    restored.survival.add_exhaustion(0.2);
    assert_eq!(restored.survival.hunger,19.);
    save_game(&world,&restored,&extras,&path).unwrap();
    let again=load_game(&path).unwrap().player.unwrap();
    assert_eq!(again.survival.exhaustion,restored.survival.exhaustion);
    assert_eq!(again.survival.hunger,19.);
    assert_eq!(std::fs::read(version_backup_path(&path,SAVE_VERSION)).unwrap(),legacy);
    // Fome ativa ainda exige leitor v49 antes do primeiro pulso.
    let mut p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    p.survival.effects.apply(EffectKind::Hunger,0,30.);
    let encoded=game_to_bytes(&world,Some(&p),&extras);
    assert_eq!(save_version_of(&encoded),Some(SAVE_VERSION_FOOD_EXHAUSTION));
    assert!(game_from_bytes(&encoded).unwrap().player.unwrap().survival.effects.has(EffectKind::Hunger));
    std::fs::remove_dir_all(root).unwrap();
    println!("EXHAUSTION_LEGACY_OK backup=1 reopens=2 rest=1");
}
