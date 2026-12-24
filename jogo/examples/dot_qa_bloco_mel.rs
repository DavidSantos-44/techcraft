//! Arena de comparação QA, sem alterar mundos existentes.
use jogo_voxel::{honey::{self,QA_SEED},block::{AIR,STONE,HONEY_BLOCK,CRAFTING_TABLE,piston_block,LEVER_OFF},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_HONEY_BOTTLE,ITEM_GLASS_BOTTLE,ITEM_HONEY_BLOCK,ITEM_STONE,ITEM_IRON_PICKAXE},
    save::{save_game,load_game,PlayerSave,SAVE_VERSION_HONEY_BLOCK},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_bloco_mel <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(QA_SEED);w.insert_chunk(generate_chunk(QA_SEED,cp));honey::mark_arena(&mut w);
    for x in 2..=13{for z in 2..=13{for y in 149..=160{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    // Duas pistas de mesma extensão, pedra e mel.
    for z in 3..=8{w.set_block_quiet(IVec3::new(4,149,z),HONEY_BLOCK);}
    for y in 150..=156{w.set_block_quiet(IVec3::new(10,y,6),HONEY_BLOCK);}
    for x in 9..=11{for z in 8..=10{w.set_block_quiet(IVec3::new(x,149,z),HONEY_BLOCK);}}
    w.set_block_quiet(IVec3::new(10,156,9),STONE);
    w.set_block_quiet(IVec3::new(6,150,11),CRAFTING_TABLE);
    // Pistão flutuante e mel livre com um bloco lateral aderente.
    let base=IVec3::new(6,152,4);let h=base+IVec3::new(1,0,0);
    w.set_block_quiet(base,piston_block(0,2));w.set_block_quiet(h,HONEY_BLOCK);
    w.set_block_quiet(h+IVec3::new(0,0,1),STONE);w.set_block_quiet(base+IVec3::new(0,0,-1),LEVER_OFF);
    w.relight_chunk(cp);
    let pos=Vec3::new(6.5,150.,12.5);let items=ItemRegistry::new();let mut st=SurvivalState::new();
    for (i,(item,count)) in [(ITEM_HONEY_BOTTLE,8),(ITEM_GLASS_BOTTLE,8),(ITEM_HONEY_BLOCK,8),(ITEM_STONE,64),(ITEM_IRON_PICKAXE,1)].into_iter().enumerate(){
        st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let entry=create_world_entry(&out.join("mundos"),"QA bloco de mel",QA_SEED,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;prepared_save_identity::assert_legacy_or_persisted_seagrass(&std::fs::read(&entry.save_path)?,SAVE_VERSION_HONEY_BLOCK,&w,back.versao);assert!(honey::qa_scope(&back.world));
    let count=back.world.chunks().flat_map(|c|c.blocks()).filter(|&&b|b==HONEY_BLOCK).count();
    assert_eq!(count,23); // pista 6 + parede 7 + colchão 9 + pistão 1
    println!("HONEY_PREPARE_OK honey=23 craft=1 piston=1 version=64 reopened=1");Ok(())
}
