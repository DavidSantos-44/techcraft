//! Arena descartável com três eixos, bancada e água de controle.
#[path="support/legacy_pot_claim.rs"]
mod legacy_pot_claim;
use jogo_voxel::{block::{AIR,STONE,WATER,CHAIN_X,CHAIN_Y,CHAIN_Z,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_CHAIN,ITEM_IRON_INGOT,ITEM_IRON_NUGGET,ITEM_IRON_PICKAXE,ITEM_STONE},
    save::{save_game,load_game,PlayerSave,SAVE_VERSION_CHAINS},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_correntes <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=65101;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);let generated=generate_chunk(seed,cp);let generated_clay=legacy_pot_claim::clay_cells(&generated);w.insert_chunk(generated);
    for x in 2..=13{for z in 2..=13{for y in 149..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    for x in 4..=7{w.set_block_quiet(IVec3::new(x,152,4),CHAIN_X);}
    for z in 4..=7{w.set_block_quiet(IVec3::new(10,152,z),CHAIN_Z);}
    for y in 150..=153{w.set_block_quiet(IVec3::new(7,y,7),CHAIN_Y);}
    w.set_block_quiet(IVec3::new(7,154,7),STONE);w.set_block_quiet(IVec3::new(6,150,11),CRAFTING_TABLE);
    w.set_block_quiet(IVec3::new(11,150,10),STONE);w.set_block_quiet(IVec3::new(12,150,10),WATER);
    w.relight_chunk(cp);let pos=Vec3::new(8.5,150.,12.5);let items=ItemRegistry::new();let mut st=SurvivalState::new();
    for (i,(item,count)) in [(ITEM_CHAIN,24),(ITEM_IRON_INGOT,8),(ITEM_IRON_NUGGET,16),(ITEM_IRON_PICKAXE,1),(ITEM_STONE,32)].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));}
    let entry=create_world_entry(&out.join("mundos"),"QA correntes de ferro",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;assert_eq!(back.versao,jogo_voxel::save::SAVE_VERSION_CLAY_POTS);
    legacy_pot_claim::assert_pot1_legacy(&entry.save_path,SAVE_VERSION_CHAINS,cp,&generated_clay,&w,&back.world)?;
    for id in [CHAIN_X,CHAIN_Y,CHAIN_Z]{assert_eq!(back.world.chunks().flat_map(|c|c.blocks()).filter(|&&b|b==id).count(),4);}
    println!("CHAIN_PREPARE_OK axes=3 chains=12 version=65 reopened=1");Ok(())
}
