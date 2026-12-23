#[test]
fn ordinary_registry_not_promoted(){
    assert!(jogo_voxel::item::ItemRegistry::new().get(jogo_voxel::item::ItemId(795)).is_none());
    println!("STEW_STACK_REGISTRY_DEFAULT_OFF_OK id795=0");
}
#[cfg(all(feature="experimental-suspicious-stew-stack",not(feature="render")))]
mod qa{
    use jogo_voxel::{item::{ItemRegistry,ItemName,ItemStack,ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_FLOWER,ITEM_DIAMOND},
        crafting::CraftingGrid,survival::SurvivalState,suspicious_stew_core::Flower,
        suspicious_stew_stack::{StewStack,StewSlots,StewUse,ITEM_SUSPICIOUS_STEW,FOOD_SATURATION},
        suspicious_stew_effects_core::StewEffects,alchemy::EffectKind};
    #[test]
    fn stack_identity_and_transactional_craft(){
        let r=ItemRegistry::suspicious_stew_qa_registry();let mut p=SurvivalState::new();
        assert_eq!(r.max_stack(ITEM_SUSPICIOUS_STEW),1);
        assert!(r.get(ITEM_SUSPICIOUS_STEW).unwrap().food.is_none()); // ordinary route intentionally unavailable
        let sat=StewStack::from_spec(Flower::Dandelion.spec(),None,&r).unwrap();
        let same=StewStack::from_spec(Flower::BlueOrchid.spec(),None,&r).unwrap();
        let other=StewStack::from_spec(Flower::Poppy.spec(),None,&r).unwrap();
        assert!(sat.same_components(same));assert!(!sat.same_components(other));assert!(!sat.can_merge(sat));
        assert!(!sat.same_components(sat.with_name(ItemName::new("sopa secreta"))));
        let mut all=Vec::new();
        for f in Flower::ALL {let stack=StewStack::from_spec(f.spec(),None,&r).unwrap();assert_eq!(stack.item(),ITEM_SUSPICIOUS_STEW);assert_eq!(stack.count(),1);
            if !all.iter().any(|s|stack.same_components(*s)){all.push(stack);}}
        assert_eq!(all.len(),9);
        let mut slots=StewSlots::default();p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_DIAMOND,1));
        let mut grid=CraftingGrid::new(2,2);
        for (i,id) in [ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_FLOWER].into_iter().enumerate(){grid.cells[i]=Some(ItemStack::new(&r,id,2));}
        let before=grid.clone();
        assert!(!slots.craft_to_slot(&mut grid,0,&r,&p.inventory));assert_eq!(grid,before);assert!(slots.is_empty());
        assert!(slots.craft_to_slot(&mut grid,1,&r,&p.inventory));assert_eq!(slots.get(1),Some(other));
        assert!(grid.cells.iter().all(|s|s.unwrap().count==1));
        let before=grid.clone();assert!(!slots.craft_to_slot(&mut grid,1,&r,&p.inventory));assert_eq!(grid,before);
        assert!(slots.move_slot(1,9,&p.inventory));assert_eq!(slots.get(9),Some(other));assert_eq!(slots.get(1),None);
        assert!(slots.craft_to_slot(&mut grid,1,&r,&p.inventory));
        assert!(grid.cells.iter().all(Option::is_none));
        println!("STEW_STACK_IDENTITY_OK effects=9 same_component=1 different=1 name=1 stack1=1 crafts=2 refusals=2");
    }
    #[test]
    fn stack_eats_only32_ticks_with_same_claim_and_bowl(){
        let r=ItemRegistry::suspicious_stew_qa_registry();let mut p=SurvivalState::new();
        p.hunger=4.;p.saturation=0.;
        let mut slots=StewSlots::default();let mut effects=StewEffects::default();let mut usefx=StewUse::default();
        let night=StewStack::from_spec(Flower::Poppy.spec(),None,&r).unwrap();
        assert!(slots.insert(0,night,&p.inventory));assert!(slots.insert(1,night,&p.inventory));
        assert!(usefx.begin(&p,&slots));assert!(usefx.advance(true,31,&mut p,&mut slots,&mut effects,&r).is_none());
        assert_eq!(p.hunger,4.);assert_eq!(slots.get(0),Some(night));
        // Named or substituted component after beginning invalidates the claim identity.
        assert!(slots.rename(0,ItemName::new("renomeado"),&p.inventory));
        assert!(usefx.advance(true,1,&mut p,&mut slots,&mut effects,&r).is_none());assert!(!usefx.is_active());
        assert!(usefx.begin(&p,&slots));p.inventory.selected=1;
        assert!(usefx.advance(true,1,&mut p,&mut slots,&mut effects,&r).is_none());
        assert!(usefx.begin(&p,&slots));assert!(usefx.advance(false,1,&mut p,&mut slots,&mut effects,&r).is_none());
        assert!(usefx.begin(&p,&slots));assert!(usefx.advance(true,31,&mut p,&mut slots,&mut effects,&r).is_none());
        assert_eq!(usefx.advance(true,1,&mut p,&mut slots,&mut effects,&r),Some(night.spec()));
        assert_eq!(p.hunger,10.);assert_eq!(p.saturation,FOOD_SATURATION);
        assert_eq!(p.inventory.slots[1].unwrap().item,ITEM_BOWL);
        assert_eq!(p.effects.get(EffectKind::NightVision).unwrap().remaining,5.);
        assert!(usefx.advance(true,100,&mut p,&mut slots,&mut effects,&r).is_none());
        assert_eq!(slots.iter().count(),1);assert_eq!(p.inventory.slots[1].unwrap().count,1);
        println!("STEW_STACK_CONSUME_OK ticks=32 bowl=1 nutrition=6 saturation=7.2 cancel=3 duplicate=0");
    }
}
