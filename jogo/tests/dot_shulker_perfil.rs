use std::collections::HashMap;
use jogo_voxel::{
    block::{AIR,SHULKER_BOX_QA,STONE,CHEST},
    dimension::Dimension,
    drops::update_drops,
    item::{ItemRegistry,ItemStack,ITEM_CHEST,ITEM_DIAMOND,ITEM_SHULKER_BOX,ITEM_SHULKER_SHELL},
    math::{IVec3,Vec3},
    save::{self,PlayerSave,SaveExtras,shulker_box_profile::{self,Binding,Carrier}},
    shulker_box::{BoxAnchor,BoxError,BoxOwner,ShulkerBoxes},
    storage::ChestState,
    survival::SurvivalState,
    world::World,
};

fn voxel(x: i32) -> IVec3 { IVec3::new(x,101,3) }

fn projection(world:&World, player:&PlayerSave, chests:&HashMap<IVec3,ChestState>) -> Vec<u8> {
    let extras = SaveExtras {
        furnaces:&HashMap::new(),chests,button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,
        village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    save::game_to_bytes_dimensions(world.seed,world,Some(player),&extras,&[])
}

#[test]
fn fabrica_guarda_quebra_salva_drop_coleta_e_recoloca_com_conteudo() {
    let items=ItemRegistry::new();
    let mut boxes=ShulkerBoxes::default();
    let mut world=World::new(96);
    for x in 3..=6 {world.set_block_quiet(voxel(x)+IVec3::new(0,-1,0),STONE);}
    let pos=Vec3::new(3.5,101.5,3.5);
    let mut player=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    let shell=ItemStack::new(&items,ITEM_SHULKER_SHELL,2);
    let chest=ItemStack::new(&items,ITEM_CHEST,1);
    let mut input=[Some(shell),Some(chest),Some(shell)];
    let item=boxes.craft_packed(&mut input,&items).unwrap();
    let id=item.shulker_box.unwrap();
    assert_eq!(input.map(|s|s.map(|t|t.count)),[Some(1),None,Some(1)]);
    assert!(boxes.craft_packed(&mut input,&items).is_err());
    assert!(!item.can_merge(&item,&items));
    assert!(!jogo_voxel::digital::is_storable(&item));
    assert!(!player.survival.inventory.pick_block(item,true));
    assert!(player.survival.inventory.add(item,&items).is_none());
    let old=voxel(3);
    let anchor=BoxAnchor {dimension:Dimension::Overworld,pos:old};
    boxes.place_from_slot(&mut world,old,&mut player.survival.inventory.slots[0],&items).unwrap();
    assert_eq!(world.get_block(old),SHULKER_BOX_QA);
    assert!(player.survival.inventory.slots[0].is_none());
    let treasure=ItemStack::new(&items,ITEM_DIAMOND,64);
    for _ in 0..27 {assert!(boxes.insert(anchor,treasure,&items).is_none());}

    let placed=shulker_box_profile::seal(&projection(&world,&player,&HashMap::new()),&boxes,&[],&items).unwrap();
    assert!(save::game_from_bytes(&placed).is_err());
    let (mut made,mut boxes)=shulker_box_profile::open(&placed,&items).unwrap();
    assert_eq!(boxes.owner(id),Some(BoxOwner::Placed(anchor)));
    let original=made.world.get_block(old);
    let mut copy=Some(item);
    assert_eq!(boxes.place_from_slot(&mut made.world,voxel(4),&mut copy,&items),Err(BoxError::WrongOwner));
    assert_eq!(made.world.get_block(old),original);
    assert_eq!(made.world.get_block(voxel(4)),AIR);
    let mut drop=boxes.break_into_drop(&mut made.world,old,&items).unwrap();
    assert_eq!(made.world.get_block(old),AIR);
    assert_eq!(drop.stack.shulker_box,Some(id));
    drop.pickup_delay=0.;
    made.world.set_drop_records(&[drop],&items).unwrap();
    let player=made.player.take().unwrap();
    let in_air=projection(&made.world,&player,&HashMap::new());
    let binding=Binding::from_slot(Carrier::Ground {dim:0,row:0},Some(drop.stack)).unwrap().unwrap();
    assert!(shulker_box_profile::seal(&in_air,&boxes,&[],&items).is_err());
    let saved=shulker_box_profile::seal(&in_air,&boxes,&[binding],&items).unwrap();
    let (mut back,boxes)=shulker_box_profile::open(&saved,&items).unwrap();
    let mut drops=back.world.take_drop_records();
    let mut player=back.player.take().unwrap();
    assert_eq!(drops[0].stack.shulker_box,Some(id));
    assert_eq!(update_drops(&mut drops,&back.world,pos,&mut player.survival.inventory,&items,0.05),1);
    assert!(drops.is_empty());
    assert!(player.survival.swap_offhand(&items));

    let hands=projection(&back.world,&player,&HashMap::new());
    let bind_hand=Binding {carrier:Carrier::Offhand,box_id:id};
    let wrapped=shulker_box_profile::seal(&hands,&boxes,&[bind_hand],&items).unwrap();
    let (mut back,mut boxes_after)=shulker_box_profile::open(&wrapped,&items).unwrap();
    let mut player=back.player.take().unwrap();
    assert_eq!(player.survival.offhand().unwrap().shulker_box,Some(id));
    assert!(player.survival.swap_offhand(&items));
    boxes_after.place_from_slot(&mut back.world,voxel(6),&mut player.survival.inventory.slots[0],&items).unwrap();
    assert_eq!(boxes_after.contents(id).unwrap().slots,[Some(treasure);27]);
    assert!(boxes_after.break_into_drop(&mut back.world,old,&items).is_err());
}

#[test]
fn caixa_em_bau_verifica_slot_e_nao_duplica_no_dvxl() {
    let items=ItemRegistry::new();
    let mut boxes=ShulkerBoxes::default();
    let mut world=World::new(97);
    let p=Vec3::new(3.5,101.,3.5);
    let mut player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
    let mut inputs=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
                    Some(ItemStack::new(&items,ITEM_CHEST,1)),
                    Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
    let stack=boxes.craft_packed(&mut inputs,&items).unwrap();
    let id=stack.shulker_box.unwrap();
    let anchor=voxel(4);
    world.set_block_quiet(anchor,CHEST);
    let mut chest=ChestState::new();
    chest.slots[22]=Some(stack);
    let storage=HashMap::from([(anchor,chest)]);
    let inner=projection(&world,&player,&storage);
    let binding=Binding {carrier:Carrier::Chest {dim:0,x:anchor.x,y:anchor.y,z:anchor.z,slot:22},box_id:id};
    let bytes=shulker_box_profile::seal(&inner,&boxes,&[binding],&items).unwrap();
    let (loaded,_)=shulker_box_profile::open(&bytes,&items).unwrap();
    assert_eq!(loaded.chests[&anchor].slots[22],Some(stack));
    assert!(shulker_box_profile::seal(&inner,&boxes,&[binding,binding],&items).is_err());
    player.survival.inventory.slots[0]=Some(stack);
    let duplicate=projection(&world,&player,&storage);
    assert!(shulker_box_profile::seal(&duplicate,&boxes,&[binding,Binding {carrier:Carrier::Inventory(0),box_id:id}],&items).is_err());
    assert!(shulker_box_profile::open(&bytes[..bytes.len()-1],&items).is_err());
    assert!(shulker_box_profile::seal(&projection(&World::new(97),&player,&HashMap::new()),
        &ShulkerBoxes::default(),&[],&items).is_err());
    player.survival.inventory.slots[0]=None;
    let normal=projection(&World::new(97),&player,&HashMap::new());
    assert_eq!(shulker_box_profile::seal(&normal,&ShulkerBoxes::default(),&[],&items).unwrap(),normal);
    let mut cell=jogo_voxel::digital::StorageCell::new(1);
    assert_eq!(cell.insert(ITEM_SHULKER_BOX,1),1);
}
