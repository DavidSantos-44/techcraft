//! Arena descartável de carvalho axial.
use jogo_voxel::{block::{AIR,STONE,LOG,OAK_LOG_X,OAK_LOG_Z,STRIPPED_OAK_X,STRIPPED_OAK_Y,STRIPPED_OAK_Z,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_LOG,ITEM_STRIPPED_OAK_LOG,ITEM_IRON_AXE,ITEM_STONE},
    save::{save_game,load_game,PlayerSave,SAVE_VERSION_OAK_AXES},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_carvalho_descascado <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=68101;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 149..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    let states=[OAK_LOG_X,LOG,OAK_LOG_Z,STRIPPED_OAK_X,STRIPPED_OAK_Y,STRIPPED_OAK_Z];
    for (i,id) in states.into_iter().enumerate(){w.set_block_quiet(IVec3::new(3+i as i32*2,150,5),id);}
    w.set_block_quiet(IVec3::new(6,150,11),CRAFTING_TABLE);w.relight_chunk(cp);
    let pos=Vec3::new(8.5,150.,12.5);let items=ItemRegistry::new();let mut st=SurvivalState::new();
    for (i,(item,count)) in [(ITEM_IRON_AXE,1),(ITEM_LOG,16),(ITEM_STRIPPED_OAK_LOG,8),(ITEM_STONE,16)].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));}
    let entry=create_world_entry(&out.join("mundos"),"QA carvalho descascado",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;assert_eq!(back.versao,SAVE_VERSION_OAK_AXES);
    for (i,id) in states.into_iter().enumerate(){assert_eq!(back.world.get_block(IVec3::new(3+i as i32*2,150,5)),id);}
    println!("OAK_PREPARE_OK states=6 version=68 reopened=1");Ok(())
}
