//! Disposable default armless armor stand scenario.
use jogo_voxel::{block::{AIR,STONE,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
 armor_stand::{self,Stand},math::{Aabb,IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_ARMOR_STAND,ITEM_STICK,ITEM_STONE_SLAB,ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS,ITEM_IRON_BOOTS},
 save::{save_game,load_game,PlayerSave,SAVE_VERSION_ARMOR_STANDS},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_suporte_armadura <pasta-nova>")?);
 if args.next().is_some(){return Err("informe somente pasta nova".into());}std::fs::create_dir(&out)?;
 let seed=armor_stand::QA_SEED;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(generate_chunk(seed,cp));
 for x in 2..=13{for z in 2..=13{for y in 149..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
 armor_stand::mark_arena(&mut w);
 w.set_block_quiet(IVec3::new(6,150,11),CRAFTING_TABLE);w.relight_chunk(cp);
 let pos=Vec3::new(8.5,150.,12.5);let items=ItemRegistry::new();
 let player=Aabb::block(pos.block_pos());
 let left=Stand::new(Vec3::new(4.5,150.,6.5),0.).unwrap();
 let mut right=Stand::new(Vec3::new(8.5,150.,6.5),0.).unwrap();
 for (i,item) in [ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS,ITEM_IRON_BOOTS].into_iter().enumerate(){right.armor[i]=Some(ItemStack::new(&items,item,1));}
 assert!(w.place_armor_stand_qa(left,player));assert!(w.place_armor_stand_qa(right,player));
 let mut st=SurvivalState::new();
 for (i,(item,count)) in [(ITEM_ARMOR_STAND,2),(ITEM_STICK,24),(ITEM_STONE_SLAB,4),(ITEM_IRON_HELMET,1),(ITEM_IRON_CHESTPLATE,1),(ITEM_IRON_LEGGINGS,1),(ITEM_IRON_BOOTS,1)].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));}
 let entry=create_world_entry(&out.join("mundos"),"QA suporte de armadura",seed,GameMode::Survival.name())?;
 save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
 let back=load_game(&entry.save_path)?;prepared_save_identity::assert_legacy_or_persisted_seagrass(&std::fs::read(&entry.save_path)?,SAVE_VERSION_ARMOR_STANDS,&w,back.versao);assert_eq!(back.world.armor_stands(),w.armor_stands());
 println!("ARMOR_STAND_PREPARE_QA_OK stands=2 equipment=4 version=74 reopened=1");Ok(())
}
