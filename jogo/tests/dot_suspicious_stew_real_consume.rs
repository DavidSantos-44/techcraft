#![cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
use jogo_voxel::{alchemy::EffectKind,item::{ItemRegistry,ItemStack,ItemName,ITEM_BOWL,ITEM_DIAMOND},
    survival::{SurvivalState,GameMode},suspicious_stew_core::{Flower,StewEffect},
    suspicious_stew_stack::{StewStack,ITEM_SUSPICIOUS_STEW,FOOD_SATURATION},
    suspicious_stew_real_stack::RealStewUse,suspicious_stew_effects_core::StewEffects,
    math::Vec3,world::World,save::{self,PlayerSave,suspicious_stew_real_profile as wire}};

fn stack(f:Flower,r:&ItemRegistry)->ItemStack{StewStack::from_spec(f.spec(),None,r).unwrap().into_item()}
fn player()->PlayerSave{
    let mut p=SurvivalState::new();p.hunger=4.;p.saturation=0.;
    let pos=Vec3::new(4.5,150.,4.5);PlayerSave::new(pos,0.,0.,pos,p)
}
#[test]
fn each_real_recipe_component_consumes_once_at31_plus1(){
    let r=ItemRegistry::suspicious_stew_qa_registry();let mut seen=Vec::new();
    for flower in Flower::ALL{
        let spec=flower.spec();if seen.contains(&spec){continue;}seen.push(spec);
        let mut p=player().survival;let s=stack(flower,&r);p.inventory.slots[0]=Some(s);
        assert!(!p.can_eat_selected(&r)); // the normal route intentionally stays off
        let mut state=RealStewUse::default();let mut effects=StewEffects::default();let carriers=wire::Carriers::default();
        assert!(state.begin(&p,&r,&carriers,&[]));assert!(state.advance(true,31,&mut p,&mut effects,&r,&carriers,&[]).is_none());
        assert_eq!((p.hunger,p.saturation),(4.,0.));assert_eq!(p.inventory.slots[0],Some(s));assert!(effects.is_empty());assert!(p.effects.is_empty());
        assert_eq!(state.advance(true,1,&mut p,&mut effects,&r,&carriers,&[]),Some(spec));
        assert_eq!((p.hunger,p.saturation),(10.,FOOD_SATURATION));
        let bowl=p.inventory.slots[0].unwrap();assert_eq!((bowl.item,bowl.count),(ITEM_BOWL,1));assert!(bowl.stew_payload.is_none());
        match spec.kind {
            StewEffect::Saturation=>{assert_eq!(effects.remaining_saturation(),7);assert!(p.effects.is_empty());}
            StewEffect::Blindness=>{assert_eq!(effects.remaining_blindness(),160);assert!(p.effects.is_empty());}
            other=>{
                let kind=match other {
                    StewEffect::NightVision=>EffectKind::NightVision,StewEffect::FireResistance=>EffectKind::FireResistance,
                    StewEffect::Weakness=>EffectKind::Weakness,StewEffect::Regeneration=>EffectKind::Regeneration,
                    StewEffect::Leaping=>EffectKind::Leaping,StewEffect::Poison=>EffectKind::Poison,StewEffect::Wither=>EffectKind::Wither,
                    _=>unreachable!()
                };
                let e=p.effects.get(kind).unwrap();assert_eq!(e.amplifier,0);assert_eq!(e.remaining,f32::from(spec.ticks)/20.);assert!(effects.is_empty());
            }
        }
        assert!(state.advance(true,100,&mut p,&mut effects,&r,&carriers,&[]).is_none());assert!(!state.begin(&p,&r,&carriers,&[]));assert_eq!(p.inventory.slots[0],Some(bowl));
    }
    assert_eq!(seen.len(),9);
    println!("STEW_REAL_CONSUME_OK effects=9 ticks31plus1=9 bowls=9 repeated=0 normal_off=1");
}
#[test]
fn cancel_and_malformed_player_do_not_consume_real_payload(){
    let r=ItemRegistry::suspicious_stew_qa_registry();let original=player().survival;
    let a=stack(Flower::Dandelion,&r);let b=stack(Flower::Poppy,&r);
    let mut cases=0;
    for which in 0..7{
        let mut p=original.clone();p.inventory.slots[0]=Some(a);p.inventory.slots[1]=Some(b);
        let mut usefx=RealStewUse::default();let mut effects=StewEffects::default();let mut carriers=wire::Carriers::default();
        assert!(usefx.begin(&p,&r,&carriers,&[]));assert!(usefx.advance(true,31,&mut p,&mut effects,&r,&carriers,&[]).is_none());
        let held=match which{
            0=>false,
            1=>{p.inventory.selected=1;true},
            2=>{p.inventory.slots[0]=Some(b);true},
            3=>{p.inventory.slots[0].as_mut().unwrap().name=ItemName::new("renomeado");true},
            4=>{p.mode=GameMode::Creative;true},
            5=>{p.hunger=20.;true},
            _=>{carriers.chest.slots[0]=Some(ItemStack::new(&r,ITEM_DIAMOND,1));true}
        };
        let before=p.inventory.clone();let hunger=p.hunger;
        assert!(usefx.advance(held,1,&mut p,&mut effects,&r,&carriers,&[]).is_none());assert!(!usefx.is_active());
        assert_eq!(p.inventory,before);assert_eq!(p.hunger,hunger);assert!(effects.is_empty());cases+=1;
    }
    let mut p=original;p.inventory.slots[0]=Some(a);
    let mut usefx=RealStewUse::default();let carriers=wire::Carriers::default();
    let mut bad=a;bad.count=2;p.inventory.slots[1]=Some(bad);
    assert!(!usefx.begin(&p,&r,&carriers,&[]));p.inventory.slots[1]=None;
    p.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_SUSPICIOUS_STEW,1));assert!(!usefx.begin(&p,&r,&carriers,&[]));p.inventory.slots[1]=None;
    p.armor[0]=Some(a);assert!(!usefx.begin(&p,&r,&carriers,&[]));p.armor[0]=None;
    p.inventory.selected=9;assert!(!usefx.begin(&p,&r,&carriers,&[]));
    p.inventory.selected=0;assert!(!usefx.begin(&p,&r,&carriers,&[Some(a)]));
    assert_eq!(cases,7);println!("STEW_REAL_CONSUME_REFUSALS_OK cancel=7 carrier_invalid=5 no_debit=1");
}
#[test]
fn stw2_active_effects_two_reopens_bowls_and_fraction(){
    let r=ItemRegistry::suspicious_stew_qa_registry();let seed=204;
    let mut p=player();p.survival.inventory.slots[0]=Some(stack(Flower::AzureBluet,&r));
    p.survival.inventory.slots[1]=Some(stack(Flower::Dandelion,&r));
    p.survival.inventory.slots[8]=Some(ItemStack::new(&r,ITEM_DIAMOND,11));
    let carriers=wire::Carriers::default();
    let mut state=RealStewUse::default();let mut effects=StewEffects::default();let carriers=wire::Carriers::default();
    assert!(state.begin(&p.survival,&r,&carriers,&[]));
    assert!(state.advance(true,31,&mut p.survival,&mut effects,&r,&carriers,&[]).is_none());assert_eq!(p.survival.hunger,4.);
    assert_eq!(state.advance(true,1,&mut p.survival,&mut effects,&r,&carriers,&[]),Some(Flower::AzureBluet.spec()));
    assert_eq!(effects.remaining_blindness(),160);assert_eq!(p.survival.inventory.slots[0].unwrap().item,ITEM_BOWL);
    assert_eq!(effects.advance_elapsed(&mut p.survival,0.175),Some(0));
    assert_eq!(effects.remaining_blindness(),157);assert!((effects.subtick()-0.5).abs()<1e-8);
    let bytes=wire::seal_with_effects(seed,&p,&carriers,&[],effects).unwrap();
    assert_eq!(save::save_version_of(&bytes),Some(117));assert!(save::game_from_bytes(&bytes).is_err());
    let raw_count=u16::from_le_bytes(bytes[16..18].try_into().unwrap());assert_eq!(raw_count&0x8000,0x8000);
    assert_eq!(raw_count&0x7fff,1);
    let mut one=wire::open(&bytes).unwrap();assert_eq!(one.effects,effects);
    let mut p=one.game.player.take().unwrap();assert_eq!(p.survival.inventory.slots[1],Some(stack(Flower::Dandelion,&r)));
    assert_eq!(p.survival.inventory.slots[8].unwrap().count,11);
    p.survival.inventory.selected=1;let mut state=RealStewUse::default();assert!(state.begin(&p.survival,&r,&one.carriers,&[]));
    assert_eq!(one.effects.advance_ticks(&mut p.survival,31),Some(0));
    assert!(state.advance(true,31,&mut p.survival,&mut one.effects,&r,&one.carriers,&[]).is_none());assert_eq!(p.survival.hunger,10.);
    assert_eq!(one.effects.advance_ticks(&mut p.survival,1),Some(0));
    assert_eq!(state.advance(true,1,&mut p.survival,&mut one.effects,&r,&one.carriers,&[]),Some(Flower::Dandelion.spec()));
    assert_eq!(p.survival.hunger,16.);assert_eq!(one.effects.remaining_saturation(),7);assert_eq!(one.effects.remaining_blindness(),125);
    assert_eq!(p.survival.inventory.slots[1].unwrap().item,ITEM_BOWL);
    let bytes=wire::seal_with_effects(seed,&p,&one.carriers,&[],one.effects).unwrap();
    let raw_count=u16::from_le_bytes(bytes[16..18].try_into().unwrap());assert_eq!(raw_count,0x8000); // effects-only wrapper
    let mut two=wire::open(&bytes).unwrap();let mut p=two.game.player.take().unwrap();
    assert_eq!(two.effects.remaining_saturation(),7);assert_eq!(two.effects.remaining_blindness(),125);
    assert!((two.effects.subtick()-0.5).abs()<1e-8);assert_eq!(p.survival.inventory.slots[8].unwrap().count,11);
    assert_eq!(two.effects.advance_elapsed(&mut p.survival,0.025),Some(1));assert_eq!(p.survival.hunger,17.);
    assert_eq!(two.effects.remaining_blindness(),124);
    assert_eq!(two.effects.advance_ticks(&mut p.survival,6),Some(6));assert_eq!(p.survival.hunger,20.);assert_eq!(p.survival.saturation,20.);
    assert_eq!(two.effects.remaining_blindness(),118);assert_eq!(two.effects.advance_ticks(&mut p.survival,118),Some(0));assert!(two.effects.is_empty());
    let final_inner=save::game_to_bytes(&World::new(seed),Some(&p),&Default::default());
    assert_eq!(wire::seal_with_effects(seed,&p,&two.carriers,&[],two.effects).unwrap(),final_inner);
    assert!(save::game_from_bytes(&final_inner).is_ok());
    println!("STEW_REAL_EFFECTS_STW2_OK reopens=2 bowls=2 sat_pulses=7 blind_ticks=160 fractional=1 effect_only=1 legacy_exact=1");
}
