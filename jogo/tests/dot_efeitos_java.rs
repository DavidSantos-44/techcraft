use jogo_voxel::{
    alchemy::{apply_potion_to_player, apply_potion_to_mob, EffectKind, EffectSet, PotionKind, PotionSpec, PotionVariant},
    block::GRASS,
    math::{Vec3, IVec3},
    mobs::{update_mobs, Mob, MobKind},
    save::{game_from_bytes, game_to_bytes, save_version_of, PlayerSave, SAVE_VERSION_EFFECT_PHASE},
    survival::SurvivalState,
    world::World,
};

#[test]
fn cadence_integer_duration_matches_countdown_oracle() {
    let mut cases=0;
    for (kind,base) in [(EffectKind::Poison,25u32),(EffectKind::Regeneration,50),(EffectKind::Wither,40)] {
        for amp in [0u8,1,2,5,31] {
            for duration in [1,12,25,50,101,450,1200,9600] {
                let period=base.checked_shr(u32::from(amp)).unwrap_or(0).max(1);
                let oracle=(1..=duration).filter(|t|(duration-t+1)%period==0).collect::<Vec<_>>();
                let mut effect=EffectSet::new();
                effect.apply_java_periodic(kind,amp,duration);
                let mut actual=Vec::new();
                for t in 1..=duration {
                    let count=[0.017,0.013,0.020].into_iter().flat_map(|dt|effect.tick(dt)).map(|(_,n)|n).sum::<u32>();
                    if count!=0 { assert_eq!(count,1); actual.push(t); }
                }
                assert_eq!(actual,oracle,"{kind:?} {amp} {duration}");
                assert!(effect.is_empty());
                cases+=1;
            }
        }
    }
    println!("JAVA_EFFECT_CADENCE_OK cases={cases} large_duration=9600");
}

#[test]
fn drink_and_splash_apply_periodic_and_preserve_save_phase() {
    let pos=Vec3::new(0.5,90.,0.5);
    let world=World::new(7);
    let mut cases=0;
    for kind in [EffectKind::Poison,EffectKind::Regeneration] {
        for splash in [false,true] {
            for variant in [PotionVariant::Base,PotionVariant::Strong,PotionVariant::Extended] {
                let spec=PotionSpec{kind:PotionKind::Effect(kind),variant,splash};
                let (_,amp,sec)=spec.effect().unwrap();
                let factor=if splash {0.8}else{1.};
                let ticks=(f64::from(sec*factor)*20.).round() as u32;
                let mut p=SurvivalState::new();
                p.hunger=10.;
                p.health=10.;
                apply_potion_to_player(&mut p,spec,factor);
                assert_eq!(p.effects.get(kind).unwrap().remaining,ticks as f32/20.);
                let before_tick=37.min(ticks-1);
                for _ in 0..before_tick {p.tick(0.05);}
                p.tick(0.019);
                let mut q=p.clone();
                let bytes=game_to_bytes(&world,Some(&PlayerSave::new(pos,0.,0.,pos,p)),&Default::default());
                assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_EFFECT_PHASE));
                let mut loaded=game_from_bytes(&bytes).unwrap().player.unwrap().survival;
                assert_eq!(loaded.effects,q.effects);
                for _ in before_tick..ticks {
                    loaded.tick(0.05);q.tick(0.05);
                    assert_eq!(loaded.effects,q.effects);
                    assert_eq!(loaded.health,q.health);
                }
                assert!(!loaded.effects.has(kind));
                let _=amp;
                cases+=1;
            }
        }
    }
    println!("JAVA_EFFECT_POTION_SAVE_OK cases={cases} reopens={cases}");
}

#[test]
fn poison_mob_stops_at_one_and_wither_can_kill() {
    let mut world=World::new(11);
    for x in -8..8 {for z in -8..8 {world.set_block_quiet(IVec3::new(x,80,z),GRASS);}}
    let p=Vec3::new(0.5,81.,0.5);
    let mut mobs=vec![Mob::new(MobKind::Cow,p,1)];
    mobs[0].health=2.5;
    let spec=PotionSpec {kind:PotionKind::Effect(EffectKind::Poison),variant:PotionVariant::Strong,splash:true};
    assert!(!apply_potion_to_mob(&mut mobs[0],spec,1.0));
    for _ in 0..120 {
        assert!(update_mobs(&mut mobs,&world,p,false,1.,0.05).deaths.is_empty());
        assert_eq!(mobs.len(),1);
    }
    assert_eq!(mobs[0].health,1.);
    mobs[0].health=0.5;
    for _ in 0..40 {
        assert!(update_mobs(&mut mobs,&world,p,false,1.,0.05).deaths.is_empty());
        assert_eq!(mobs[0].health,0.5);
    }
    mobs[0].effects.apply_java_periodic(EffectKind::Wither,0,40);
    let outcome=update_mobs(&mut mobs,&world,p,false,1.,0.05);
    assert_eq!(outcome.deaths.len(),1);
    assert!(mobs.is_empty());
    println!("JAVA_EFFECT_MOB_OK poison_floor=1 fractional=1 wither_death=1");
}
