//! Um único cenário cumulativo: coleta segura, bebida e cria.
//! Só grava uma pasta inexistente, nunca a instalação pessoal.
use jogo_voxel::{bee::{HivePose,Phase,HONEY_MAX},block::{AIR,STONE,GLASS,LOG,FLOWER,DANDELION,CAMPFIRE_LIT},
    chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},
    item::{ItemRegistry,ItemStack,ITEM_SHEARS,ITEM_GLASS_BOTTLE},
    dye_palette::DANDELION_ITEM,save::{save_game,load_game,PlayerSave,SAVE_VERSION_BEES},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_abelhas_geral <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=56157;let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13 {for z in 2..=13 {for y in 142..=150 {
        let id=if y==142{STONE}else if y==148||x==2||x==13||z==2||z==13{GLASS}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    let nest=IVec3::new(5,145,5);let full=IVec3::new(10,145,5);let empty=IVec3::new(8,145,3);
    for (p,nest,full) in [(nest,true,true),(full,false,true),(empty,false,false)]{
        w.set_block_quiet(p+IVec3::new(0,1,0),LOG);
        w.set_block_quiet(p,HivePose{nest,facing:1,full}.id());
        if full{w.set_block_quiet(p+IVec3::new(0,-2,0),CAMPFIRE_LIT);}
    }
    for (x,id) in [(4,FLOWER),(6,DANDELION),(9,DANDELION),(11,FLOWER)]{
        w.set_block_quiet(IVec3::new(x,143,7),id);
    }
    for _ in 0..2{assert!(w.bees.add_inside_qa(empty));}
    for (i,b) in w.bees.bees.iter_mut().enumerate(){
        b.phase=Phase::Seek;b.pos=Vec3::new(7.3+i as f32*1.4,144.5,8.5);
    }
    assert_eq!(w.bees.hives[&nest].honey,HONEY_MAX);
    assert_eq!(w.bees.hives[&full].honey,HONEY_MAX);
    w.relight_chunk(cp);
    let pos=Vec3::new(8.,143.,11.);
    let mut s=SurvivalState::new();let items=ItemRegistry::new();
    s.hunger=12.;
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_SHEARS,1));
    s.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_GLASS_BOTTLE,3));
    s.inventory.slots[2]=Some(ItemStack::new(&items,DANDELION_ITEM,8));
    let entry=create_world_entry(&out.join("mundos"),"QA abelhas coleta e cria",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,s),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let bytes=std::fs::read(&entry.save_path)?;
    prepared_save_identity::assert_legacy_or_persisted_seagrass(&bytes,SAVE_VERSION_BEES,&w,back.versao);
    assert_eq!(back.world.bees,w.bees);
    assert!(back.world.bees.ages.is_empty());
    assert_eq!(back.player.unwrap().survival.inventory.slots[2].unwrap().count,8);
    println!("GENERAL_BEES_PREPARE_OK full=2 empty=1 adults=2 flowers=8 reopened=1");
    Ok(())
}
