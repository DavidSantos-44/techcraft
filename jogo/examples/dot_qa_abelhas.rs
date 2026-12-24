//! Preparador isolado: só cria pasta nova, nenhuma instalação/saves pessoais.
use jogo_voxel::{bee::{HivePose,HONEY_MAX},block::{AIR,STONE,FLOWER,LOG,CAMPFIRE_LIT},chunk::ChunkPos,
 generation::generate_chunk,math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_SHEARS,ITEM_GLASS_BOTTLE},
 save::{save_game,load_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_abelhas <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=56101;let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 142..=150{w.set_block_quiet(IVec3::new(x,y,z),if y==142{STONE}else{AIR});}}}
    let nest=IVec3::new(5,146,5);let hive=IVec3::new(10,146,5);
    w.set_block_quiet(nest+IVec3::new(0,1,0),LOG);
    w.set_block_quiet(nest,HivePose{nest:true,facing:1,full:true}.id());
    w.set_block_quiet(hive,HivePose{nest:false,facing:1,full:true}.id());
    w.set_block_quiet(nest+IVec3::new(0,-3,0),CAMPFIRE_LIT);
    for x in [4,6,9,11]{w.set_block_quiet(IVec3::new(x,143,9),FLOWER);}
    for p in [nest,hive]{for _ in 0..3{assert!(w.bees.add_inside_qa(p));}assert_eq!(w.bees.hives[&p].honey,HONEY_MAX);}
    w.relight_chunk(cp);
    let pos=Vec3::new(7.5,143.,11.5);
    let mut s=SurvivalState::new();let items=ItemRegistry::new();
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_SHEARS,1));
    s.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_GLASS_BOTTLE,3));
    let entry=create_world_entry(&out.join("mundos"),"QA abelhas e colmeias",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,s),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.world.bees,w.bees);
    println!("BEES_QA_PREPARE_OK nest=1 hive=1 bees=6 honey=5,5 reopened=1");
    Ok(())
}
