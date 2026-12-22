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
