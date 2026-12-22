//! Sala descartável, sem arte de terceiros. O jogo lê as pinturas do
//! Java instalado ao abrir; paredes em tamanhos diferentes permitem
//! testar os quadros que cabem, apoio, quebra e reabertura.
use jogo_voxel::{block::{AIR,STONE,PLANKS},chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},
    item::{ItemRegistry,ItemStack,ITEM_PAINTING,ITEM_STICK,ITEM_WOOL},save::{save_game,load_game,PlayerSave,SAVE_VERSION_PAINTINGS},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_quadros <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let seed=63101;let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=148{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for (x0,x1,y0,y1) in [(3,3,142,142),(5,6,142,143),(9,12,141,144)]{
        for x in x0..=x1{for y in y0..=y1{w.set_block_quiet(IVec3::new(x,y,5),PLANKS);}}
    }
    w.relight_chunk(cp);
    let pos=Vec3::new(7.5,141.,9.5);
    let items=ItemRegistry::new();let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PAINTING,8));
    s.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_STICK,8));
    s.inventory.slots[2]=Some(ItemStack::new(&items,ITEM_WOOL,1));
    let entry=create_world_entry(&out.join("mundos"),"QA quadros decorativos",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,s),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,SAVE_VERSION_PAINTINGS);
    assert!(back.world.paintings().is_empty());
    assert_eq!(back.player.unwrap().survival.inventory.slots[0].unwrap().count,8);
    println!("PAINTING_QA_PREPARE_OK walls=3 item=8 local_art=runtime reopened=1");
    Ok(())
}
