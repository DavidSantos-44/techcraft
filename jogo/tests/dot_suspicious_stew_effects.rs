#![cfg(all(feature="experimental-suspicious-stew-core",not(feature="render")))]
use jogo_voxel::{suspicious_stew_core::Flower,suspicious_stew_effects_core::{StewEffects,FogLimits},survival::{SurvivalState,GameMode}};

#[test]
fn saturation_seven_integer_ticks_capped_and_last_exact(){
    let mut fx=StewEffects::default();let mut p=SurvivalState::new();p.hunger=4.;p.saturation=0.;
    assert!(fx.apply_stew(Flower::Dandelion.spec()));
    assert_eq!(fx.advance_elapsed(&mut p,0.049),Some(0));assert_eq!(p.hunger,4.);
    assert_eq!(fx.advance_elapsed(&mut p,0.001),Some(1));assert_eq!((p.hunger,p.saturation),(5.,2.));
    for _ in 0..5{for (dt,count) in [(0.017,0),(0.013,0),(0.020,1)]{assert_eq!(fx.advance_elapsed(&mut p,dt),Some(count));}}
    assert_eq!(fx.remaining_saturation(),1);assert_eq!((p.hunger,p.saturation),(10.,10.));
    assert_eq!(fx.advance_ticks(&mut p,1),Some(1));assert!(fx.is_empty());
    assert_eq!((p.hunger,p.saturation),(11.,11.));assert_eq!(fx.advance_ticks(&mut p,100),Some(0));
    p.hunger=20.;p.saturation=19.5;p.mode=GameMode::Creative;
    assert!(fx.apply_stew(Flower::BlueOrchid.spec()));
    assert_eq!(fx.advance_ticks(&mut p,7),Some(7));assert_eq!((p.hunger,p.saturation),(20.,20.));
    p.mode=GameMode::Survival;p.hunger=19.;p.saturation=0.;
    assert!(fx.apply_stew(Flower::BlueOrchid.spec()));assert_eq!(fx.advance_ticks(&mut p,4),Some(4));
    assert_eq!(fx.remaining_saturation(),3);assert!(fx.apply_stew(Flower::Dandelion.spec()));
    assert_eq!(fx.remaining_saturation(),7);assert_eq!(fx.advance_ticks(&mut p,100),Some(7));
    assert_eq!(p.hunger,20.);assert_eq!(p.saturation,20.);
    println!("STEW_SATURATION_OK ticks=7 exact_last=1 cap=1 refresh=1 creative=1");
}

#[test]
fn blindness_fog_last_twenty_ticks_sprint_and_crit(){
    let mut p=SurvivalState::new();let mut fx=StewEffects::default();
    assert_eq!(fx.blindness_fog(100.,false),None);assert!(!fx.blocks_sprint_start());assert!(!fx.blocks_critical());
    assert!(fx.apply_stew(Flower::AzureBluet.spec()));
    assert_eq!(fx.remaining_blindness(),160);assert!(fx.blocks_sprint_start());assert!(fx.blocks_critical());
    assert_eq!(fx.blindness_fog(100.,true),Some(FogLimits{start:0.,end:4.}));
    assert_eq!(fx.blindness_fog(100.,false),Some(FogLimits{start:1.25,end:5.}));
    assert_eq!(fx.advance_ticks(&mut p,140),Some(0));assert_eq!(fx.remaining_blindness(),20);
    assert_eq!(fx.blindness_fog(100.,false),Some(FogLimits{start:1.25,end:5.}));
    assert_eq!(fx.advance_ticks(&mut p,10),Some(0));
    assert_eq!(fx.blindness_fog(100.,false),Some(FogLimits{start:13.125,end:52.5}));
    assert_eq!(fx.blindness_fog(100.,true),Some(FogLimits{start:0.,end:42.}));
    assert_eq!(fx.advance_ticks(&mut p,9),Some(0));assert!(fx.blocks_sprint_start());assert!(fx.blocks_critical());
    assert_eq!(fx.remaining_blindness(),1);
    assert_eq!(fx.advance_ticks(&mut p,1),Some(0));assert!(fx.is_empty());
    assert_eq!(fx.blindness_fog(100.,false),None);assert!(!fx.blocks_sprint_start());assert!(!fx.blocks_critical());
    assert_eq!((p.hunger,p.saturation),(20.,5.));
    println!("STEW_BLINDNESS_OK ticks=160 stable=140 transition=20 sprint_gate=1 crit_gate=1");
}

#[test]
fn statuses_independent_and_invalid_input_refused_atomically(){
    let mut p=SurvivalState::new();let mut fx=StewEffects::default();
    assert!(!fx.apply_stew(Flower::Poppy.spec()));
    assert!(fx.apply_stew(Flower::Dandelion.spec()));assert!(fx.apply_stew(Flower::AzureBluet.spec()));
    let before=fx;p.hunger=f32::NAN;assert_eq!(fx.advance_elapsed(&mut p,0.1),None);assert_eq!(fx,before);
    p.hunger=20.;assert_eq!(fx.advance_elapsed(&mut p,f64::NAN),None);assert_eq!(fx,before);
    assert_eq!(fx.advance_ticks(&mut p,7),Some(7));assert_eq!(fx.remaining_saturation(),0);
    assert_eq!(fx.remaining_blindness(),153);assert!(fx.blocks_critical());
    assert!(fx.apply_stew(Flower::AzureBluet.spec()));assert_eq!(fx.remaining_blindness(),160);
    assert_eq!(fx.advance_ticks(&mut p,160),Some(0));assert!(fx.is_empty());
    println!("STEW_EFFECTS_INDEPENDENT_OK effects=2 invalid=2 refresh=1 other_refused=1");
}
