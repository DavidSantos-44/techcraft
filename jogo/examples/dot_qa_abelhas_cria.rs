//! Arena nova e isolada de alimentação/reprodução, sem acessar saves pessoais.
use jogo_voxel::{bee::{HivePose,Phase},block::{AIR,STONE,GLASS,FLOWER},chunk::ChunkPos,
 generation::generate_chunk,math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_FLOWER},
 save::{save_game,load_game,PlayerSave,SAVE_VERSION_BEES},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_abelhas_cria <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=57101;let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 3..=12{for z in 3..=12{for y in 142..=149{
        let id=if y==142{STONE}else if y==147||x==3||x==12||z==3||z==12{GLASS}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    let hive=IVec3::new(7,145,4);w.set_block_quiet(hive,HivePose{nest:false,facing:1,full:false}.id());
    for x in [5,9]{w.set_block_quiet(IVec3::new(x,143,6),FLOWER);}
    for _ in 0..2{assert!(w.bees.add_inside_qa(hive));}
    for (i,b) in w.bees.bees.iter_mut().enumerate(){b.phase=Phase::Seek;b.pos=Vec3::new(7.3+i as f32*1.4,144.5,8.5);}
    w.relight_chunk(cp);
    let pos=Vec3::new(8.0,143.,11.);
    let mut s=SurvivalState::new();let items=ItemRegistry::new();
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_FLOWER,8));
    let entry=create_world_entry(&out.join("mundos"),"QA cria de abelhas",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,s),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,SAVE_VERSION_BEES);
    assert_eq!(back.world.bees,w.bees);assert!(back.world.bees.ages.is_empty());
    println!("BEES_BREED_PREPARE_OK adults=2 flowers=8 legacy=56 reopened=1");
    Ok(())
}
