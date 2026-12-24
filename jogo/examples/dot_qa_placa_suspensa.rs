//! Disposable QA for dry oak hanging signs; never overwrite existing output.
use jogo_voxel::{block::{AIR,STONE,OAK_FENCE,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
    hanging_sign::{self,HangingPose},sign::SignPose,math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_CHAIN,ITEM_STRIPPED_OAK_LOG,ITEM_OAK_HANGING_SIGN},
    save::{save_game,load_game,PlayerSave,SAVE_VERSION_HANGING_SIGNS},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_placa_suspensa <pasta-nova>")?);
 if args.next().is_some(){return Err("informe somente pasta nova".into());}
 std::fs::create_dir(&out)?;
 let seed=hanging_sign::QA_SEED;let mut w=World::new(seed);let cp=ChunkPos::new(0,0);w.insert_chunk(generate_chunk(seed,cp));
 for x in 2..=13{for z in 2..=13{for y in 149..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
 hanging_sign::mark_arena(&mut w);
 let a=IVec3::new(4,153,5);let b=IVec3::new(7,153,5);let c=IVec3::new(10,152,5);
 w.set_block_quiet(a+IVec3::new(0,1,0),STONE);w.set_block_quiet(b+IVec3::new(0,1,0),OAK_FENCE);w.set_block_quiet(c+IVec3::new(-1,0,0),STONE);
 for (pos,h) in [(a,HangingPose::Ceiling{rotation:0,attached:false}),(b,HangingPose::Ceiling{rotation:0,attached:true}),(c,HangingPose::Wall{facing:0})]{
    let p=SignPose::Hanging(h);assert!(w.place_sign(pos,p));assert!(w.set_sign_text(pos,p.id(),0,["QA".into(),"Placa suspensa".into(),String::new(),String::new()]));
 }
 w.set_block_quiet(IVec3::new(6,150,11),CRAFTING_TABLE);w.relight_chunk(cp);
 let pos=Vec3::new(8.5,150.,12.5);let items=ItemRegistry::new();let mut st=SurvivalState::new();
 for (i,(item,count)) in [(ITEM_OAK_HANGING_SIGN,8),(ITEM_CHAIN,4),(ITEM_STRIPPED_OAK_LOG,12)].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));}
 let entry=create_world_entry(&out.join("mundos"),"QA placa suspensa seca",seed,GameMode::Survival.name())?;
 save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
 let back=load_game(&entry.save_path)?;prepared_save_identity::assert_legacy_or_persisted_seagrass(&std::fs::read(&entry.save_path)?,SAVE_VERSION_HANGING_SIGNS,&w,back.versao);assert_eq!(back.world.sign_texts().len(),3);
 for p in [a,b,c]{assert_eq!(back.world.get_block(p),w.get_block(p));}
 println!("HANGING_QA_PREPARE_OK poses=3 version=72 reopened=1");Ok(())
}
