use std::collections::HashMap;
use jogo_voxel::{
    block::{FURNACE,SMOKER},
    drops::split_xp_orbs,
    furnace::{FurnaceKind,FurnaceState},
    item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_RAW_BEEF},
    math::{IVec3,Vec3},
    save::{game_from_bytes,game_to_bytes,PlayerSave},
    survival::SurvivalState,
    world::World,
};
const POS: IVec3 = IVec3::new(3,30,3);
fn stock(r:&ItemRegistry,n:u8)->FurnaceState {
    FurnaceState {
        input:Some(ItemStack::new(r,ITEM_RAW_BEEF,n)),
        fuel:Some(ItemStack::new(r,ITEM_COAL,1)),
        ..FurnaceState::default()
    }
}
#[test]
fn porcoes_unitarias_nao_apagam_xp_e_rendem_o_mesmo_em_media() {
    let r=ItemRegistry::new();
    let mut small_total=0;
    let mut batch_total=0;
    let mut legacy=0;
    let mut legacy_batch=0;
    const RUNS:u64=4096;
    for seed in 1..=RUNS {
        let mut small=stock(&r,8);
        let mut counter=0;
        for _ in 0..8 {
            assert_eq!(small.tick_for(FurnaceKind::Smoker,5.,&r),1);
            assert_eq!(small.output.take().unwrap().count,1);
            legacy+=small.xp_pending.floor() as u32;
            let xp=small.claim_player_xp(seed,POS,&mut counter);
            assert!(xp<=1);
            small_total+=xp;
            assert_eq!(small.claim_player_xp(seed,POS,&mut counter),0);
        }
        assert_eq!(counter,8);
        let mut batch=stock(&r,8);
        assert_eq!(batch.tick_for(FurnaceKind::Smoker,40.,&r),8);
        assert_eq!(batch.output.take().unwrap().count,8);
        legacy_batch+=batch.xp_pending.floor() as u32;
        batch_total+=batch.claim_player_xp(seed,POS,&mut 0);
    }
    assert_eq!(legacy,0);
    assert_eq!(legacy_batch,8192);
    let expected=RUNS as f64 * 8. * 0.35;
    assert!((f64::from(small_total)-expected).abs()<200.);
    assert!((f64::from(batch_total)-expected).abs()<200.);
    eprintln!("XP pós 4096 séries x 8 porções, esperado {:.1}: retirada unitária {legacy}->{small_total}; lote {legacy_batch}->{batch_total}",expected);
}

#[test]
fn primeira_retirada_parcial_libera_saldo_existente_e_quebra_nao_duplica() {
    let r=ItemRegistry::new();
    let mut state=stock(&r,8);
    assert_eq!(state.tick(80.,&r),8);
    state.output.as_mut().unwrap().count-=1; // jogador só retirou uma
    let mut counter=0;
    let xp=state.claim_player_xp(11,POS,&mut counter);
    assert!(matches!(xp,2|3));
    assert_eq!(state.output.unwrap().count,7);
    assert_eq!(split_xp_orbs(xp,Vec3::ZERO).iter().map(|o|o.amount).sum::<u32>(),xp);
    let _=state.take_contents();
    assert_eq!(state.claim_player_xp(11,POS,&mut counter),0);
    assert_eq!(counter,1);
}

#[test]
fn save_reabre_antes_e_depois_do_pagamento_sem_versao_nova() {
    let r=ItemRegistry::new();
    for (block,kind,seconds) in [(FURNACE,FurnaceKind::Furnace,30.),(SMOKER,FurnaceKind::Smoker,15.)] {
        let mut world=World::new(45);
        world.set_block(POS,block);
        let mut f=stock(&r,8);
        assert_eq!(f.tick_for(kind,seconds,&r),3);
        let mut s=SurvivalState::new();
        s.use_counter=11;
        let pos=Vec3::new(3.5,31.,5.5);
        let before=game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,s)),&HashMap::from([(POS,f)]));
        let mut back=game_from_bytes(&before).unwrap();
        let p=back.player.as_mut().unwrap();
        assert_eq!(p.survival.use_counter,11);
        let state=back.furnaces.get_mut(&POS).unwrap();
        assert_eq!(*state,f);
        state.output.as_mut().unwrap().count-=1;
        let awarded=state.claim_player_xp(world.seed,POS,&mut p.survival.use_counter);
        assert!((1..=2).contains(&awarded));
        let after=game_to_bytes(&back.world,Some(p),&back.furnaces);
        assert_eq!(&before[4..8],&after[4..8]);
        let mut again=game_from_bytes(&after).unwrap();
        let mut counter=again.player.unwrap().survival.use_counter;
        assert_eq!(counter,12);
        assert_eq!(again.furnaces[&POS].output.unwrap().count,2);
        assert_eq!(again.furnaces.get_mut(&POS).unwrap().claim_player_xp(world.seed,POS,&mut counter),0);
        assert_eq!(counter,12);
    }
}
