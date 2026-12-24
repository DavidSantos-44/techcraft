//! Barris 27 slots em bancada descartável; nunca sobrescrever.
use jogo_voxel::{barrel::{self,Facing},block::{AIR,STONE,HOPPER,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
 math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_BARREL,ITEM_DIAMOND,ITEM_IRON_AXE},save::{save_game_extras,load_game,PlayerSave,SaveExtras,SAVE_VERSION_BARREL},
 shell::create_world_entry,survival::{SurvivalState,GameMode},storage::ChestState,tech::TechState,world::World};
use std::{collections::HashMap,path::PathBuf};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_barril <pasta-nova>")?);
 if args.next().is_some(){return Err("informe somente pasta nova".into());}std::fs::create_dir(&out)?;
 let seed=barrel::QA_SEED;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(generate_chunk(seed,cp));
 for x in 2..=13{for z in 2..=13{for y in 148..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
 barrel::mark_arena(&mut w);
 let items=ItemRegistry::new();let mut chests=HashMap::new();
 for i in 0..6u8{let at=IVec3::new(3+i as i32,150,5);w.set_block_quiet(at,Facing(i).id());let mut ch=ChestState::new();ch.slots[0]=Some(ItemStack::new(&items,ITEM_DIAMOND,i+1));chests.insert(at,ch);}
 w.set_block_quiet(IVec3::new(3,151,5),STONE);
 let source=IVec3::new(10,152,9);let at=IVec3::new(10,150,9);let hop=IVec3::new(10,151,9);
 w.set_block_quiet(source,Facing(4).id());w.set_block_quiet(at,Facing(1).id());w.set_block_quiet(hop,HOPPER);
 let mut ch=ChestState::new();ch.slots[0]=Some(ItemStack::new(&items,ITEM_DIAMOND,5));chests.insert(source,ch);chests.insert(at,ChestState::new());
 let mut tech=TechState::new();tech.ensure_kinetic(hop);
 w.set_block_quiet(IVec3::new(12,150,10),CRAFTING_TABLE);w.relight_chunk(cp);
 let pos=Vec3::new(8.5,150.,12.5);let mut st=SurvivalState::new();st.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_BARREL,2));st.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_IRON_AXE,1));
 let entry=create_world_entry(&out.join("mundos"),"QA barris",seed,GameMode::Survival.name())?;
 let furnaces=HashMap::new();let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
 let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
 save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,st),&extra,&entry.save_path)?;
 let back=load_game(&entry.save_path)?;prepared_save_identity::assert_legacy_or_persisted_seagrass(&std::fs::read(&entry.save_path)?,SAVE_VERSION_BARREL,&w,back.versao);
 for i in 0..6u8{let at=IVec3::new(3+i as i32,150,5);assert_eq!(back.world.get_block(at),Facing(i).id());assert_eq!(back.chests[&at].slots[0].unwrap().count,i+1);}
 println!("BARREL_PREPARE_QA_OK forms=6 covered=1 hopper=1 stores=8 version=77 reopened=1");Ok(())
}
