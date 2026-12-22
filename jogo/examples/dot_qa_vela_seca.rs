//! Vela seca bancada descartável: não sobrescrever, updater desligado.
use jogo_voxel::{candle::{self,State},block::{AIR,STONE,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
 math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_CANDLE,ITEM_FLINT_AND_STEEL,ITEM_STRING,ITEM_HONEYCOMB},save::{save_game_extras,load_game,PlayerSave,SaveExtras,SAVE_VERSION_CANDLE},
 shell::create_world_entry,survival::{SurvivalState,GameMode},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_vela_seca <pasta-nova>")?);
 if args.next().is_some(){return Err("informe somente pasta nova".into());}std::fs::create_dir(&out)?;
 let seed=candle::QA_SEED;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(generate_chunk(seed,cp));
 for x in 2..=13{for z in 2..=13{for y in 148..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
 candle::mark_arena(&mut w);
 for count in 1..=4u8{for lit in [false,true]{
  let at=IVec3::new(3+2*(count as i32-1),150,if lit{8}else{5});
  w.set_block_quiet(at,State{count,lit}.id());
 }}
 w.set_block_quiet(IVec3::new(12,150,10),CRAFTING_TABLE);w.relight_chunk(cp);
 let items=ItemRegistry::new();let pos=Vec3::new(8.5,150.,12.5);let mut st=SurvivalState::new();
 for (slot,item,count) in [(0,ITEM_CANDLE,8),(1,ITEM_FLINT_AND_STEEL,1),(2,ITEM_STRING,4),(3,ITEM_HONEYCOMB,4)]{st.inventory.slots[slot]=Some(ItemStack::new(&items,item,count));}
 let entry=create_world_entry(&out.join("mundos"),"QA vela seca",seed,GameMode::Survival.name())?;
 let furnaces=HashMap::new();let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();let chests=HashMap::new();
 let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
 save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,st),&extra,&entry.save_path)?;
 let back=load_game(&entry.save_path)?;assert_eq!(back.versao,SAVE_VERSION_CANDLE);assert!(candle::qa_scope(&back.world));
 for count in 1..=4u8{for lit in [false,true]{assert_eq!(back.world.get_block(IVec3::new(3+2*(count as i32-1),150,if lit{8}else{5})),State{count,lit}.id());}}
 println!("CANDLE_PREPARE_QA_OK variants=8 inventory=4 version=87 reopened=1");Ok(())
}
