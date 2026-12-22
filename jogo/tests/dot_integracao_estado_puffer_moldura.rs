use jogo_voxel::{
    item::{ItemRegistry,ItemStack,ITEM_GOLDEN_APPLE,ITEM_PUFFERFISH,ITEM_STICK},
    item_frame::ItemFrame, block::STONE,
    save::{game_to_bytes,game_from_bytes,save_version_of,PlayerSave,SAVE_VERSION_EFFECT_PHASE},
    survival::SurvivalState, math::{Vec3,IVec3},world::World,
};
#[test]
fn moldura_e_quatro_rodapes_persistem_no_mesmo_mundo() {
    let items=ItemRegistry::new();
    let mut w=World::new(8);
    let support=IVec3::new(8,160,8);
    w.set_block_quiet(support,STONE);
    let f=ItemFrame::placed(support+IVec3::new(0,1,0),IVec3::new(0,1,0)).unwrap();
    assert!(w.place_item_frame(f));
    assert!(w.insert_frame_item(f,ItemStack::new(&items,ITEM_STICK,1),&items));
    let f=w.item_frames()[0];
    assert!(w.rotate_frame_item(f));
    let f=w.item_frames()[0];
    assert!(w.rotate_frame_item(f));
    let frame=w.item_frames()[0];
    let mut p=SurvivalState::new();
    p.hunger=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_GOLDEN_APPLE,1));
    assert!(p.eat_selected(&items));
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUFFERFISH,1));
    assert!(p.eat_selected(&items));
    p.damage(1.5);
    p.add_exhaustion(1.25);
    p.tick(0.05);
    let pos=Vec3::new(8.5,162.,8.5);
    let bytes=game_to_bytes(&w,Some(&PlayerSave::new(pos,0.,0.,pos,p.clone())),&Default::default());
    let n=bytes.len();
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_EFFECT_PHASE));
    assert_eq!(&bytes[n-8..n-4],b"EPH1");
    assert_eq!(&bytes[n-20..n-16],b"IFM2");
    assert_eq!(&bytes[n-28..n-24],b"ABS1");
    assert_eq!(&bytes[n-40..n-36],b"FEX1");
    let reopened=game_from_bytes(&bytes).unwrap();
    assert_eq!(reopened.world.item_frames(),&[frame]);
    let mut pp=reopened.player.unwrap().survival;
    assert_eq!(pp.effects,p.effects);
    assert_eq!(pp.absorption(),p.absorption());
    assert_eq!(pp.exhaustion,p.exhaustion);
    for _ in 0..50 { pp.tick(0.05);p.tick(0.05);assert_eq!(pp.effects,p.effects);assert_eq!(pp.health,p.health);assert_eq!(pp.absorption(),p.absorption());}
    println!("GENERAL_FOUR_FOOTERS_OK phase=52 frame=51 absorption=50 food=49 reopens=1");
}

#[test]
fn lulas_moldura_luminosa_e_seis_rodapes_juntos() {
    use jogo_voxel::{item::{ITEM_GLOW_INK_SAC,ITEM_GLOW_ITEM_FRAME},mobs::{Mob,MobKind},squid::snapshot,
        save::SAVE_VERSION_GLOW_FRAME};
    let items=ItemRegistry::new();let mut w=World::new(10);
    let normal_support=IVec3::new(8,160,8);let glow_support=IVec3::new(10,160,8);
    for support in [normal_support,glow_support]{w.set_block_quiet(support,STONE);}
    let normal=ItemFrame::placed(normal_support+IVec3::new(0,1,0),IVec3::new(0,1,0)).unwrap();
    let glow=ItemFrame::placed_variant(glow_support+IVec3::new(0,1,0),IVec3::new(0,1,0),true).unwrap();
    assert!(w.place_item_frame(normal));assert!(w.place_item_frame(glow));
    assert!(w.insert_frame_item(normal,ItemStack::new(&items,ITEM_STICK,1),&items));
    assert!(w.insert_frame_item(glow,ItemStack::new(&items,ITEM_GLOW_INK_SAC,1),&items));
    let rows=snapshot(&[Mob::new(MobKind::Squid,Vec3::new(8.5,141.,8.5),100),
        Mob::new(MobKind::GlowSquid,Vec3::new(10.5,141.,8.5),103)]);
    assert_eq!(rows.len(),2);assert!(w.set_squid_records(&rows));
    let expected=w.item_frames().to_vec();
    let mut p=SurvivalState::new();p.hunger=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_GOLDEN_APPLE,1));assert!(p.eat_selected(&items));
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUFFERFISH,1));assert!(p.eat_selected(&items));
    p.damage(1.5);p.add_exhaustion(1.25);p.tick(0.05);
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_GLOW_ITEM_FRAME,1));
    let pos=Vec3::new(8.5,162.,8.5);
    let bytes=game_to_bytes(&w,Some(&PlayerSave::new(pos,0.,0.,pos,p.clone())),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_GLOW_FRAME));
    let mut tail=bytes.len()-4;
    for (magic,inner,variable) in [(b"GFI1",53,true),(b"SQI1",52,true),(b"EPH1",51,false),
        (b"IFM2",50,false),(b"ABS1",49,false)] {
        assert_eq!(&bytes[tail-4..tail],magic);
        assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
        let n=if variable {u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap()) as usize+12}
            else if magic==b"IFM2" {8}else{12};
        tail-=n;
    }
    assert_eq!(&bytes[tail-4..tail],b"FEX1");
    let loaded=game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.world.item_frames(),&expected);
    assert_eq!(loaded.world.squid_records(),&rows);
    assert_eq!(loaded.player.as_ref().unwrap().survival.effects,p.effects);
    assert_eq!(loaded.player.as_ref().unwrap().survival.absorption(),p.absorption());
    assert_eq!(loaded.player.as_ref().unwrap().survival.exhaustion,p.exhaustion);
    let second=game_to_bytes(&loaded.world,loaded.player.as_ref(),&Default::default());
    let reopened=game_from_bytes(&second).unwrap();
    assert_eq!(reopened.world.item_frames(),&expected);
    assert_eq!(reopened.world.squid_records(),&rows);
    println!("GENERAL_SIX_FOOTERS_OK glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 reopens=2");
    // Placas usam um wrapper externo próprio sem modificar os seis
    // footers anteriores; as duas faces sobrevivem à mesma reabertura.
    let mut w=reopened.world;
    let p=reopened.player.unwrap();
    let sign_support=IVec3::new(12,160,8);w.set_block_quiet(sign_support,STONE);
    let sign_at=sign_support+IVec3::new(0,1,0);
    let pose=jogo_voxel::sign::SignPose::Standing(6);
    assert!(w.place_sign(sign_at,pose));
    let front=["Vale".into(),"Água".into(),"".into(),"".into()];
    let back=["Floresta".into(),"Açude".into(),"".into(),"".into()];
    assert!(w.set_sign_text(sign_at,pose.id(),0,front.clone()));
    assert!(w.set_sign_text(sign_at,pose.id(),1,back.clone()));
    let bytes=game_to_bytes(&w,Some(&p),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(jogo_voxel::save::SAVE_VERSION_SIGNS));
    let n=bytes.len();
    assert_eq!(&bytes[n-8..n-4],b"SGN1");
    assert_eq!(u32::from_le_bytes(bytes[n-12..n-8].try_into().unwrap()),54);
    let got=game_from_bytes(&bytes).unwrap();
    assert_eq!(got.world.sign_texts()[&sign_at].sides,[front,back]);
    assert_eq!(got.world.item_frames(),&expected);
    assert_eq!(got.world.squid_records(),&rows);
    assert_eq!(got.player.unwrap().survival,p.survival);
    println!("GENERAL_SEVEN_FOOTERS_OK signs=55 glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 reopens=3");
}
