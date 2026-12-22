//! Clay, furnace, flower pots; disposable only.
use jogo_voxel::{block::{AIR,STONE,CLAY,FURNACE,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
 flower_pot::{self,Pot},math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_FLOWER_POT,ITEM_COAL,ITEM_IRON_SHOVEL},
 save::{save_game,load_game,PlayerSave,SAVE_VERSION_CLAY_POTS},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_vaso_flor <pasta-nova>")?);
 if args.next().is_some(){return Err("informe somente pasta nova".into());}std::fs::create_dir(&out)?;
 let seed=flower_pot::QA_SEED;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(generate_chunk(seed,cp));
 for x in 2..=13{for z in 2..=13{for y in 149..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
 flower_pot::mark_arena(&mut w);
 for i in 0..=8u8{w.set_block_quiet(IVec3::new(3+i as i32,150,5),Pot(i).id());}
 for i in 0..4{w.set_block_quiet(IVec3::new(3+i,150,9),CLAY);}
 let furnace=IVec3::new(9,150,10);w.set_block_quiet(furnace,FURNACE);w.set_block_quiet(IVec3::new(10,150,10),CRAFTING_TABLE);w.relight_chunk(cp);
 let pos=Vec3::new(8.5,150.,12.5);let items=ItemRegistry::new();let mut st=SurvivalState::new();
 for (i,(item,count)) in [(ITEM_IRON_SHOVEL,1),(ITEM_COAL,8),(ITEM_FLOWER_POT,2)].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));}
 for (i,item) in Pot::PLANTS.into_iter().enumerate(){st.inventory.slots[9+i]=Some(ItemStack::new(&items,item,2));}
 let entry=create_world_entry(&out.join("mundos"),"QA argila e vasos",seed,GameMode::Survival.name())?;
 save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
 let back=load_game(&entry.save_path)?;assert_eq!(back.versao,SAVE_VERSION_CLAY_POTS);
 for i in 0..=8u8{assert_eq!(back.world.get_block(IVec3::new(3+i as i32,150,5)),Pot(i).id());}
 println!("FLOWER_POT_PREPARE_QA_OK pots=9 clay=4 furnace=1 version=75 reopened=1");Ok(())
}
