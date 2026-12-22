#[cfg(test)]
#[test]
fn carvalho_descascado_qa_v68_portadores_e_recusa_downgrade(){
    use crate::{item::{ItemRegistry,ItemStack,ITEM_STRIPPED_OAK_LOG},save::{self,SaveExtras,PlayerSave,SAVE_VERSION_OAK_AXES},
        survival::SurvivalState,tech::TechState,block::{conduit_block,CHEST,HOPPER,STONE},storage::ChestState};
    use std::collections::HashMap;
    use crate::{world::World,math::{IVec3,Vec3},dimension::Dimension};
    let reg=ItemRegistry::new();let mut w=World::new(65101);
    assert_ne!(save::save_version_of(&save::world_to_bytes(&w)),Some(SAVE_VERSION_OAK_AXES));
    let a=IVec3::new(8,160,8);w.set_block_quiet(a,crate::block::OAK_LOG_X);
    let bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_OAK_AXES));
    assert_eq!(save::game_from_bytes(&bytes).unwrap().world.get_block(a),crate::block::OAK_LOG_X);
    let mut removed=bytes[..bytes.len()-12].to_vec();let footer=bytes.len()-12;
    removed[4..8].copy_from_slice(&bytes[footer..footer+4]);let crc=crate::texpack::crc32(&removed).to_le_bytes();removed.extend_from_slice(&crc);
    assert!(save::game_from_bytes(&removed).is_err());
    w.set_block_quiet(a,crate::block::AIR);let c=IVec3::new(8,160,9);w.set_block_quiet(c,conduit_block(0));
    let mut tech=TechState::new();tech.ensure_conduit(c).faces[0].filter=Some(ITEM_STRIPPED_OAK_LOG);
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();let enc=HashMap::new();let anv=HashMap::new();
    let ex=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions(65101,&w,None,&ex,&[]);
    assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_OAK_AXES));assert_eq!(save::game_from_bytes(&bytes).unwrap().tech.conduits[&c].faces[0].filter,Some(ITEM_STRIPPED_OAK_LOG));
    let mut s=SurvivalState::new();let stack=ItemStack::new(&reg,ITEM_STRIPPED_OAK_LOG,2);s.inventory.slots[0]=Some(stack);s.replace_ender_slot(1,Some(stack),&reg).unwrap();
    let h=IVec3::new(8,160,10);w.set_block_quiet(h,HOPPER);tech.kinetic.ensure_node(h).hopper_buffer=Some(stack);
    w.set_drop_records(&[crate::drops::DroppedItem::from_block(stack,a)],&reg).unwrap();
    let frame_support=IVec3::new(9,160,8);w.set_block_quiet(frame_support,STONE);
    let frame=crate::item_frame::ItemFrame::placed(frame_support+IVec3::new(1,0,0),IVec3::new(1,0,0)).unwrap();
    assert!(w.place_item_frame(frame));assert!(w.insert_frame_item(frame,ItemStack{count:1,..stack},&reg));
    let mut nether=World::new_dimension(65101,Dimension::Infernal);let chest_pos=IVec3::new(8,160,8);nether.set_block_quiet(chest_pos,CHEST);
    let mut chest=ChestState::new();chest.slots[0]=Some(stack);let ch2=HashMap::from([(chest_pos,chest)]);
    let other=SaveExtras{furnaces:&f,chests:&ch2,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    w.set_block_quiet(IVec3::new(5,160,5),crate::block::CHAIN_Y);let hive=IVec3::new(7,160,7);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));let packed=crate::hive_bundle::extract(&mut w,hive,&mut s.hive_bundles,&reg).unwrap();s.inventory.slots[1]=Some(packed);
    let pos=Vec3::new(8.5,161.,11.5);let player=PlayerSave::new(pos,0.,0.,pos,s);
    let ex=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions(65101,&w,Some(&player),&ex,&[(&nether,&other)]);
    assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_OAK_AXES));
    let back=save::game_from_bytes(&bytes).unwrap();assert_eq!(back.world.get_block(IVec3::new(5,160,5)),crate::block::CHAIN_Y);let p=back.player.unwrap();
    assert_eq!(p.survival.inventory.slots[0],Some(stack));assert_eq!(p.survival.ender_storage().unwrap().slots[1],Some(stack));
    assert_eq!(p.survival.hive_bundles,player.survival.hive_bundles);
    assert_eq!(back.world.drop_records()[0].stack,stack);assert_eq!(back.world.item_frames()[0].content.unwrap().item,ITEM_STRIPPED_OAK_LOG);
    assert_eq!(back.tech.kinetic.nodes[&h].hopper_buffer,Some(stack));assert_eq!(back.others[0].chests[&chest_pos].slots[0],Some(stack));
    println!("OAK_SAVE_OK version=68 carriers=6 tech_only=1 dims=2 nested_v60=1 downgrade_refused=1 ordinary_unchanged=1");
}


#[cfg(test)]
#[test]
fn carvalho_descascado_qa_portadores_de_envelope_shulker_funil(){
    use crate::{item::{ItemRegistry,ItemStack,ITEM_STRIPPED_OAK_LOG,ITEM_SHULKER_BOX},shulker_box::{ShulkerBoxes,BoxAnchor},save::{self,PlayerSave,SaveExtras,shulker_box_profile::{self,HopperExtension}},
        survival::SurvivalState,tech::TechState,block::{STONE,HOPPER}};
    use std::collections::HashMap;
    use crate::{world::World,math::{IVec3,Vec3}};
    let items=ItemRegistry::new();let mut w=World::new(65101);let stack=ItemStack::new(&items,ITEM_STRIPPED_OAK_LOG,2);
    let mut boxes=ShulkerBoxes::default();let box_id=boxes.create_packed().unwrap();
    let p=IVec3::new(8,160,8);w.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
    let mut box_stack=Some(ItemStack{shulker_box:Some(box_id),..ItemStack::new(&items,ITEM_SHULKER_BOX,1)});
    boxes.place_from_slot(&mut w,p,&mut box_stack,&items).unwrap();
    assert!(boxes.insert(BoxAnchor{dimension:w.dimension,pos:p},stack,&items).is_none());
    let drop=boxes.break_into_drop(&mut w,p,&items).unwrap();
    let mut st=SurvivalState::new();st.inventory.slots[0]=Some(drop.stack);
    let pos=Vec3::new(8.5,161.,10.5);let player=PlayerSave::new(pos,0.,0.,pos,st);
    let hopper=IVec3::new(9,160,8);w.set_block_quiet(hopper,HOPPER);let mut tech=TechState::new();tech.kinetic.ensure_node(hopper);
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();let enc=HashMap::new();let anv=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_extras(&w,Some(&player),&extras);
    assert_ne!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_OAK_AXES));
    let bindings=shulker_box_profile::collect_bindings(&player,[(&w,&ch)]).unwrap();
    let rows=[HopperExtension{dimension:w.dimension.id(),pos:hopper,tail:[Some(stack),None,None,None]}];
    let profile=shulker_box_profile::seal_with_hoppers(&bytes,&boxes,&bindings,&rows,&items).unwrap();
    let (back,stored)=shulker_box_profile::open(&profile,&items).unwrap();
    assert_eq!(stored.contents(box_id).unwrap().slots[0],Some(stack));assert_eq!(back.tech.kinetic.nodes[&hopper].hopper_slots_qa()[1],Some(stack));
    // Envelopes externos já recusam IDs não registrados, mesmo se
    // não há referência de mel dentro do save base.
    let bad=ItemStack{item:crate::item::ItemId(u16::MAX-1),..stack};
    assert!(!crate::shulker_box::valid_contents(bad,&items));
    let invalid=[HopperExtension{dimension:w.dimension.id(),pos:hopper,tail:[Some(bad),None,None,None]}];
    assert!(shulker_box_profile::seal_with_hoppers(&bytes,&boxes,&bindings,&invalid,&items).is_err());
    println!("OAK_EXTERNAL_OK shulker=1 hopper_tail=1 unknown_refused=2");
}

#[cfg(test)]
#[test]
fn carvalho_descascado_qa_receita_eixos_geracao(){
 use crate::{block::*,item::{ItemRegistry,ItemStack,ITEM_STRIPPED_OAK_LOG,ITEM_LOG,ITEM_PLANKS},crafting::{CraftingGrid,recipes},texture as t,chunk::ChunkPos,generation::generate_chunk};
 let reg=ItemRegistry::new();
 let resolver=crate::vanilla_data::IdResolver::new();assert_eq!(resolver.item("minecraft:stripped_oak_log"),Some(ITEM_STRIPPED_OAK_LOG));
 assert_eq!(oak_axis_tile(LOG,1),None);
 assert_eq!(oak_grain_uv(LOG,0,[1.,2.,3.]),None);
 for axis in 0..3 {
  let old=oak_log_block(false,axis).unwrap();let new=oak_log_block(true,axis).unwrap();
  assert_eq!(oak_log_state(old),Some((false,axis)));assert_eq!(oak_log_state(new),Some((true,axis)));
  assert_eq!(reg.item_for_block(old),Some(ITEM_LOG));assert_eq!(reg.item_for_block(new),Some(ITEM_STRIPPED_OAK_LOG));
  assert!(is_log(old)&&is_log(new)&&is_full_cube(old)&&is_full_cube(new));
  for face in 0..3 {assert_eq!(oak_axis_tile(new,face),Some(if face==axis as usize{t::TILE_STRIPPED_OAK_TOP}else{t::TILE_STRIPPED_OAK_SIDE}));}
  if axis!=1{
   let mut p=[0.;3];p[axis as usize]=1.;
   assert_eq!(oak_grain_uv(new,1,p),Some([0.,-1.]));assert_eq!(oak_grain_uv(old,1,p),Some([0.,-1.]));
  }
 }
 let mut g=CraftingGrid::new(2,2);g.cells[0]=Some(ItemStack::new(&reg,ITEM_STRIPPED_OAK_LOG,1));
 assert_eq!(g.craft_once(&recipes(),&reg),Some(ItemStack::new(&reg,ITEM_PLANKS,4)));
 for seed in [3,17,68101] {let c=generate_chunk(seed,ChunkPos::new(0,0));assert!(!c.blocks().iter().any(|b|(650..=654).contains(&b.0)));}
 println!("OAK_CORE_OK axes=6 recipe=1 generation_new_ids=0 old_log_unchanged=1");
}

#[cfg(test)]
#[test]
fn prerequisitos_placa_suspensa_save_coexistente(){
 use crate::{block::{STONE,HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z},item::{ItemRegistry,ItemStack,ITEM_HONEY_BLOCK,ITEM_CHAIN,ITEM_STRIPPED_OAK_LOG},math::{IVec3,Vec3},world::World,sign::{SignPose,StyleAction},dye_palette::DyeColor,save::{self,PlayerSave,SAVE_VERSION_OAK_AXES},survival::SurvivalState};
 let mut w=World::new(68101);let reg=ItemRegistry::new();
 let at=IVec3::new(8,160,8);let pose=SignPose::Standing(3);
 w.set_block_quiet(pose.support(at),STONE);assert!(w.place_sign(at,pose));
 assert!(w.set_sign_text(at,pose.id(),0,["Açude".into(),String::new(),String::new(),String::new()]));
 assert!(w.apply_sign_style(at,0,StyleAction::Dye(DyeColor::Blue)));
 assert!(w.apply_sign_style(at,0,StyleAction::Glow(true)));assert!(w.apply_sign_style(at,0,StyleAction::Wax));
 let mut s=SurvivalState::new();
 for (i,(id,item)) in [(HONEY_BLOCK,ITEM_HONEY_BLOCK),(CHAIN_X,ITEM_CHAIN),(STRIPPED_OAK_Z,ITEM_STRIPPED_OAK_LOG)].into_iter().enumerate(){
   w.set_block_quiet(IVec3::new(3+i as i32*2,160,4),id);s.inventory.slots[i]=Some(ItemStack::new(&reg,item,2));
 }
 let hive=IVec3::new(12,160,8);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
 assert!(w.bees.add_inside_qa(hive));let packed=crate::hive_bundle::extract(&mut w,hive,&mut s.hive_bundles,&reg).unwrap();s.inventory.slots[3]=Some(packed);
 let pos=Vec3::new(8.5,161.,11.5);let p=PlayerSave::new(pos,0.,0.,pos,s);
 let bytes=save::game_to_bytes(&w,Some(&p),&Default::default());assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_OAK_AXES));
 let reopened=save::game_from_bytes(&bytes).unwrap();assert_eq!(reopened.world.sign_texts(),w.sign_texts());
 for (i,id) in [HONEY_BLOCK,CHAIN_X,STRIPPED_OAK_Z].into_iter().enumerate(){assert_eq!(reopened.world.get_block(IVec3::new(3+i as i32*2,160,4)),id);}
 let back=reopened.player.unwrap();assert_eq!(back.survival.hive_bundles,p.survival.hive_bundles);
 assert_eq!(&back.survival.inventory.slots[..4],&p.survival.inventory.slots[..4]);
 let again=save::game_to_bytes(&reopened.world,Some(&back),&Default::default());assert_eq!(again,bytes);
 println!("HANGING_PREREQS_SAVE_OK styles=1 hive=1 honey=1 chain=1 oak=1 version=68 exact_reencode=1");
}
