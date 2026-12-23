use jogo_voxel::{eating::{EatingUse,EAT_TICKS,CHORUS_COOLDOWN_TICKS},item::{ItemRegistry,ItemStack,ITEM_CHORUS_FRUIT,ITEM_BREAD},survival::{SurvivalState,GameMode}};

#[test]
fn chorus_twenty_ticks_by_item_not_slot_and_cancel_preserves(){
    let r=ItemRegistry::new();let mut p=SurvivalState::new();let mut use_food=EatingUse::default();
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_CHORUS_FRUIT,3));
    p.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_CHORUS_FRUIT,2));
    p.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_BREAD,1));p.hunger=20.;
    assert!(use_food.begin(&p,&r));
    for _ in 1..EAT_TICKS{assert!(use_food.advance(0.05,true,&mut p,&r).is_none());assert_eq!(use_food.chorus_remaining_ticks(),0);}
    let use_result=use_food.advance(0.05,true,&mut p,&r).unwrap();assert!(use_result.consumed);
    assert_eq!(p.inventory.held().unwrap().count,2);assert_eq!(use_food.chorus_remaining_ticks(),CHORUS_COOLDOWN_TICKS);
    use_food.cancel();p.inventory.set_selected(1);assert!(!use_food.begin(&p,&r));
    // Another food is not blocked. Cancel after one actual tick; only that
    // tick counts toward the chorus cooldown.
    p.inventory.set_selected(2);p.hunger=10.;assert!(use_food.begin(&p,&r));assert!(use_food.advance(0.05,true,&mut p,&r).is_none());
    use_food.cancel();p.inventory.set_selected(1);assert_eq!(use_food.chorus_remaining_ticks(),19);
    for _ in 0..18{assert!(use_food.advance(0.05,false,&mut p,&r).is_none());assert!(!use_food.begin(&p,&r));}
    assert_eq!(use_food.chorus_remaining_ticks(),1);
    assert!(use_food.advance(0.05,false,&mut p,&r).is_none());
    assert_eq!(use_food.chorus_remaining_ticks(),0);assert!(use_food.begin(&p,&r));
    for _ in 0..EAT_TICKS{let _=use_food.advance(0.05,true,&mut p,&r);}
    assert_eq!(p.inventory.held().unwrap().count,1);assert_eq!(use_food.chorus_remaining_ticks(),20);
    println!("CHORUS_COOLDOWN_OK ticks=20 slot_shared=1 other_food_allowed=1 cancel_preserved=1 eaten=2");
}

#[test]
fn chorus_creative_cooldown_and_fractional_ticks(){
    let r=ItemRegistry::new();let mut p=SurvivalState::new();p.mode=GameMode::Creative;
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_CHORUS_FRUIT,1));let mut e=EatingUse::default();
    assert!(e.begin(&p,&r));for _ in 1..EAT_TICKS{assert!(e.advance(0.05,true,&mut p,&r).is_none());}
    assert!(!e.advance(0.05,true,&mut p,&r).unwrap().consumed);assert_eq!(p.inventory.held().unwrap().count,1);
    assert_eq!(e.chorus_remaining_ticks(),20);
    for _ in 0..19{for dt in [0.017,0.013,0.020]{e.advance(dt,false,&mut p,&r);}assert!(!e.begin(&p,&r));}
    assert_eq!(e.chorus_remaining_ticks(),1);
    for dt in [0.017,0.013,0.020]{e.advance(dt,false,&mut p,&r);}
    assert_eq!(e.chorus_remaining_ticks(),0);assert!(e.begin(&p,&r));
    println!("CHORUS_CREATIVE_COOLDOWN_OK ticks=20 no_consume=1 fractional=1");
}

#[test]
fn chorus_overlay_full_fractional_half_last_and_empty(){
    let r=ItemRegistry::new();let mut p=SurvivalState::new();p.mode=GameMode::Creative;
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_CHORUS_FRUIT,1));
    let mut e=EatingUse::default();assert_eq!(e.chorus_overlay_rows(),0);
    assert!(e.begin(&p,&r));for _ in 0..EAT_TICKS{e.advance(0.05,true,&mut p,&r);}
    assert_eq!(e.chorus_overlay_rows(),16);
    for elapsed in 1..=20{
        // At each half tick and full tick, match the quantized reference independently
        // using exact integer half-tick units, avoiding floating rounding in the oracle.
        for half in 0..2{
            e.advance(0.025,false,&mut p,&r);
            let remaining=40-(elapsed-1)*2-half-1;
            let expect=((16*remaining+39)/40) as u8;
            assert_eq!(e.chorus_overlay_rows(),expect,"elapsed={elapsed} half={half}");
        }
    }
    assert_eq!(e.chorus_overlay_rows(),0);
    println!("CHORUS_OVERLAY_ROWS_OK steps=40 full=16 half=8 last=1 empty=0");
}
