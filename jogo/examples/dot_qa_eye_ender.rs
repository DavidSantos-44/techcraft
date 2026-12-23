use jogo_voxel::{world::World,block::{AIR,STONE},math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_EYE_OF_ENDER,ItemName},survival::{GameMode,SurvivalState},save::{PlayerSave,save_game,load_game},shell::create_world_entry};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_eye_ender <pasta-nova>")?);
 if args.next().is_some(){return Err("somente uma pasta nova".into());}std::fs::create_dir(&dir)?;
 let seed=91;let mut w=World::new(seed);
 for x in 0..=31{for z in 0..=31{w.set_block_quiet(IVec3::new(x,149,z),STONE);for y in 150..=156{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
 let r=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
 let mut stack=ItemStack::new(&r,ITEM_EYE_OF_ENDER,32);stack.name=ItemName::new("Meu olho");state.inventory.slots[0]=Some(stack);
 let feet=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(feet,0.,1.35,feet,state);
 let entry=create_world_entry(&dir.join("mundos"),"QA olhos do Ender",seed,GameMode::Survival.name())?;
 save_game(&w,&player,&HashMap::new(),&entry.save_path)?;let got=load_game(&entry.save_path)?;
 assert_eq!(got.player.unwrap().survival.inventory.slots[0],Some(stack));
 assert_eq!(got.endgame.eye_counter,0);
 println!("EYE_PREPARE_OK ordinary_overworld=1 eyes=32 named=1 counter0=1 reopens=1");Ok(())
}
