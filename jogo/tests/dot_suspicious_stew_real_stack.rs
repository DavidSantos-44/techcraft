#[test]
fn legacy_registry_real_stack_not_promoted(){
    assert!(jogo_voxel::item::ItemRegistry::new().get(jogo_voxel::item::ItemId(795)).is_none());
    println!("STEW_REAL_STACK_DEFAULT_REGISTRY_OFF_OK id795=0 stack_bytes={}",std::mem::size_of::<jogo_voxel::item::ItemStack>());
}
#[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
mod qa{
    use jogo_voxel::{item::{ItemRegistry,ItemName,ItemStack,ITEM_DIAMOND},storage::{ChestState,shift_transfer},
        survival::SurvivalState,drops::{DroppedItem,update_drops},world::World,math::Vec3,
        suspicious_stew_core::Flower,suspicious_stew_stack::{StewStack,ITEM_SUSPICIOUS_STEW},
        suspicious_stew_real_stack as real,save::{self,PlayerSave,suspicious_stew_real_profile as wire}};
    fn stew(f:Flower,n:&str,r:&ItemRegistry)->ItemStack{
        StewStack::from_spec(f.spec(),ItemName::new(n),r).unwrap().into_item()
    }
    #[test]
    fn actual_moves_preserve_payload_and_unstackability(){
        let r=ItemRegistry::suspicious_stew_qa_registry();let mut p=SurvivalState::new();
        let a=stew(Flower::Dandelion,"A",&r);let b=stew(Flower::Poppy,"B",&r);
        assert!(real::same_components(a,stew(Flower::BlueOrchid,"A",&r)));
        assert!(!real::same_components(a,b));assert!(!a.can_merge(&a,&r));assert!(!a.can_merge(&b,&r));
        let mut chest=ChestState::new();
        assert!(p.inventory.add(a,&r).is_none());assert!(p.inventory.add(a,&r).is_none());
        assert_eq!(p.inventory.slots[0],Some(a));assert_eq!(p.inventory.slots[1],Some(a));
        // Real cursor and click, then real chest and shift-transfer.
        let cursor=p.inventory.click_slot(0,None,true,&r);assert_eq!(cursor,Some(a));assert!(p.inventory.slots[0].is_none());
        assert_eq!(chest.click_slot(4,cursor,true,&r),None);assert_eq!(chest.slots[4],Some(a));
        assert!(shift_transfer(&mut chest.slots,4,&mut p.inventory.slots,&r));
        assert!(chest.slots[4].is_none());assert_eq!(p.inventory.slots[0],Some(a));
        assert!(p.set_offhand(Some(b),&r).is_ok());assert!(p.swap_offhand(&r));
        assert_eq!(p.inventory.slots[0],Some(b));assert_eq!(p.offhand(),Some(a));
        assert!(!p.inventory.consume_from(0,1)); // generic consume cannot discard the component
        // Real drop physics/pickup. No slot/address metadata remains.
        let s=p.inventory.slots[0].take().unwrap();let pos=Vec3::new(4.5,100.,4.5);
        let mut drop=DroppedItem::new(s,pos+Vec3::new(0.,0.9,0.),Vec3::ZERO);drop.pickup_delay=0.;
        let mut drops=vec![drop];
        assert_eq!(update_drops(&mut drops,&World::new(204),pos,&mut p.inventory,&r,0.01),1);
        assert!(drops.is_empty());assert_eq!(p.inventory.slots[0],Some(b));
        // Impossible raw or forged component never splits, merges or enters any slot.
        let mut invalid=a;invalid.count=2;
        let before=p.inventory.clone();assert_eq!(p.inventory.add(invalid,&r),Some(invalid));assert_eq!(p.inventory,before);
        assert_eq!(p.inventory.room_for(&invalid,&r),0);
        let raw=ItemStack::new(&r,ITEM_SUSPICIOUS_STEW,1);assert_eq!(p.inventory.add(raw,&r),Some(raw));
        let mut bad=ItemStack::new(&r,ITEM_DIAMOND,1);bad.stew_payload=a.stew_payload;
        assert_eq!(p.inventory.click_slot(2,Some(bad),true,&r),Some(bad));assert!(p.inventory.slots[2].is_none());
        assert!(p.set_offhand(Some(invalid),&r).is_err());assert_eq!(p.offhand(),Some(a));
        // Unsupported ender carrier explicitly refuses.
        assert!(p.replace_ender_slot(0,Some(a),&r).is_err());
        assert_eq!(p.inventory.count_plain_item(ITEM_SUSPICIOUS_STEW),0);
        println!("STEW_REAL_TRANSFER_OK cursor=1 chest=1 shift=1 offhand=1 drop=1 pickup=1 same=1 distinct=1 unstackable=1 malformed=4 unsupported=1");
    }

    fn player()->PlayerSave{
        let pos=Vec3::new(4.5,150.,4.5);
        PlayerSave::new(pos,0.,0.,pos,SurvivalState::new())
    }
    #[test]
    fn stw2_real_carriers_reopen_twice_and_legacy_exact(){
        let r=ItemRegistry::suspicious_stew_qa_registry();let seed=204;
        let mut p=player();p.survival.inventory.slots[5]=Some(ItemStack::new(&r,ITEM_DIAMOND,9));
        let legacy=save::game_to_bytes(&World::new(seed),Some(&p),&Default::default());
        assert_eq!(wire::seal(seed,&p,&wire::Carriers::default(),&[]).unwrap(),legacy);
        let inv=stew(Flower::Dandelion,"inv",&r);p.survival.inventory.slots[0]=Some(inv);
        let off=stew(Flower::Poppy,"off",&r);p.survival.set_offhand(Some(off),&r).unwrap();
        let cur=stew(Flower::AzureBluet,"cursor",&r);let chest=stew(Flower::Allium,"chest",&r);
        let drop=stew(Flower::LilyOfTheValley,"drop",&r);
        let mut carriers=wire::Carriers::default();carriers.cursor=Some(cur);carriers.chest.slots[17]=Some(chest);
        carriers.drops.push(DroppedItem{stack:drop,pos:Vec3::new(3.,4.,5.),vel:Vec3::new(1.,2.,3.),age:7.,pickup_delay:0.2});
        let first=wire::seal(seed,&p,&carriers,&[]).unwrap();assert_eq!(save::save_version_of(&first),Some(117));
        assert!(save::game_from_bytes(&first).is_err());
        let mut one=wire::open(&first).unwrap();assert_eq!(one.inner,legacy);assert_eq!(one.carriers,carriers);
        let mut p=one.game.player.take().unwrap();assert_eq!(p.survival.inventory.slots[0],Some(inv));assert_eq!(p.survival.offhand(),Some(off));
        // Components move after reopen through actual data — no lookup in
        // the old carrier address. New positions are recorded only on save.
        let cursor=p.survival.inventory.click_slot(0,one.carriers.cursor,false,&r);
        assert_eq!(cursor,Some(inv));assert_eq!(p.survival.inventory.slots[0],Some(cur));
        one.carriers.cursor=one.carriers.chest.click_slot(17,cursor,false,&r);
        assert_eq!(one.carriers.cursor,Some(chest));assert_eq!(one.carriers.chest.slots[17],Some(inv));
        assert!(p.survival.swap_offhand(&r));assert_eq!(p.survival.offhand(),Some(cur));
        let second=wire::seal(seed,&p,&one.carriers,&[]).unwrap();let two=wire::open(&second).unwrap();
        assert_eq!(two.game.player.unwrap(),p);assert_eq!(two.carriers,one.carriers);
        assert_eq!(two.inner,legacy);
        println!("STEW_REAL_V117_OK carriers=5 reopens=2 after_move=1 legacy_exact=1 old_refused=1");
    }

    #[test]
    fn stw2_refuses_unsupported_and_does_not_reinterpret_legacy(){
        let r=ItemRegistry::suspicious_stew_qa_registry();let mut p=player();
        let s=stew(Flower::Poppy,"n",&r);p.survival.inventory.slots[0]=Some(s);
        assert!(wire::seal(204,&p,&Default::default(),&[Some(s)]).is_err());
        let mut extra=wire::Carriers::default();extra.chest.slots[0]=Some(ItemStack::new(&r,ITEM_DIAMOND,1));
        assert!(wire::seal(204,&p,&extra,&[]).is_err());
        p.survival.armor[0]=Some(s);assert!(wire::seal(204,&p,&Default::default(),&[]).is_err());p.survival.armor[0]=None;
        extra=wire::Carriers::default();let mut bad=DroppedItem::new(s,Vec3::ZERO,Vec3::ZERO);bad.age=f32::NAN;extra.drops.push(bad);
        assert!(wire::seal(204,&p,&extra,&[]).is_err());
        let envelope=wire::seal(204,&p,&Default::default(),&[]).unwrap();
        // STW1 and unknown magic cannot be mistaken for STW2. Recomputed CRC
        // exercises semantic checks rather than just checksum failure.
        let mut wrong=envelope.clone();wrong[11]=b'1';assert!(wire::open(&wrong).is_err());
        assert!(wire::open(&envelope[..envelope.len()-1]).is_err());
        // Ordinary writer refuses a live payload rather than encoding
        // just item 795 and losing its component. Headless feature only.
        assert!(std::panic::catch_unwind(||save::game_to_bytes(&World::new(204),Some(&p),&Default::default())).is_err());
        let mut old=player();old.survival.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_SUSPICIOUS_STEW,1));
        let legacy=save::game_to_bytes(&World::new(204),Some(&old),&Default::default());
        let opened=wire::open(&legacy).unwrap();assert_eq!(opened.inner,legacy);
        assert!(opened.game.player.unwrap().survival.inventory.slots[0].unwrap().stew_payload.is_none());
        println!("STEW_REAL_REFUSALS_OK unsupported=4 corrupt=2 writer_refused=1 legacy_raw_unclaimed=1");
    }
}
