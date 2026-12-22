//! Bolo com vela e bolo normal numa bancada descartável; nunca sobrescrever.
use jogo_voxel::{candle,candle_cake,block::{AIR,STONE,CAKE,CRAFTING_TABLE,cake_block},chunk::ChunkPos,generation::generate_chunk,
 math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_CANDLE,ITEM_FLINT_AND_STEEL,ITEM_CAKE},save::{save_game_extras,load_game,PlayerSave,SaveExtras,SAVE_VERSION_CANDLE_CAKE},
 shell::create_world_entry,survival::{SurvivalState,GameMode},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_bolo_vela <pasta-nova>")?);
 if args.next().is_some(){return Err("informe somente pasta nova".into());}std::fs::create_dir(&out)?;
 let seed=candle::QA_SEED;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(generate_chunk(seed,cp));
 for x in 2..=13{for z in 2..=13{for y in 148..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
 candle::mark_arena(&mut w);
 let cases=[(3,CAKE),(5,cake_block(1).unwrap()),(7,candle_cake::id(false)),(9,candle_cake::id(true))];
 for(x,id)in cases{w.set_block_quiet(IVec3::new(x,150,7),id);}
 w.set_block_quiet(IVec3::new(12,150,10),CRAFTING_TABLE);w.relight_chunk(cp);
 let items=ItemRegistry::new();let pos=Vec3::new(8.5,150.,12.5);let mut st=SurvivalState::new();st.hunger=14.;st.saturation=2.;
 for (slot,item,count) in [(0,ITEM_CANDLE,6),(1,ITEM_FLINT_AND_STEEL,1),(2,ITEM_CAKE,1)]{st.inventory.slots[slot]=Some(ItemStack::new(&items,item,count));}
 let entry=create_world_entry(&out.join("mundos"),"QA bolo com vela",seed,GameMode::Survival.name())?;
 let furnaces=HashMap::new();let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();let chests=HashMap::new();
 let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
 save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,st),&extra,&entry.save_path)?;
 let back=load_game(&entry.save_path)?;assert_eq!(back.versao,SAVE_VERSION_CANDLE_CAKE);assert!(candle::qa_scope(&back.world));
 for(x,id)in cases{assert_eq!(back.world.get_block(IVec3::new(x,150,7)),id);}
 println!("CANDLE_CAKE_PREPARE_OK variants=4 inventory=3 version=90 reopened=1");Ok(())
}
