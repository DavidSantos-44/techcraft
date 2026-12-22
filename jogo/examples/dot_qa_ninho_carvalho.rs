//! Arena de origem de abelhas por muda de carvalho; somente pasta nova.
use jogo_voxel::{bee_tree::{QA_SEED,mark_arena},block::{AIR,DIRT,GRASS,SAPLING,FLOWER,LOG},chunk::ChunkPos,
 generation::generate_chunk,math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_BONE_MEAL,ITEM_SAPLING,ITEM_FLOWER,ITEM_SHEARS,ITEM_GLASS_BOTTLE},
 farming::{apply_bone_meal,FarmRng,BoneMealResult},save::{save_game,load_game,PlayerSave,SAVE_VERSION_BEES},shell::create_world_entry,
 survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_ninho_carvalho <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(QA_SEED);
    w.insert_chunk(generate_chunk(QA_SEED,cp));mark_arena(&mut w);
    for x in 2..=13{for z in 2..=13{for y in 148..=158{
        w.set_block_quiet(IVec3::new(x,y,z),if y==149{GRASS}else if y==148{DIRT}else{AIR});
    }}}
    let first=IVec3::new(6,150,7);let second=IVec3::new(11,150,7);
    for p in [first,second]{w.set_block_quiet(p,SAPLING);w.set_block_quiet(p+IVec3::new(0,0,2),FLOWER);}
    assert!(matches!(apply_bone_meal(&mut w,first,&mut FarmRng::new(52)),BoneMealResult::Grew(_)));
    assert_eq!(w.get_block(first),LOG);assert_eq!(w.bees.hives.len(),1);assert_eq!(w.bees.bees.len(),3);
    assert_eq!(w.get_block(second),SAPLING);w.relight_chunk(cp);
    let pos=Vec3::new(8.5,150.,12.5);let items=ItemRegistry::new();let mut st=SurvivalState::new();
    for (i,(item,count)) in [(ITEM_BONE_MEAL,64),(ITEM_SAPLING,16),(ITEM_FLOWER,16),(ITEM_SHEARS,1),(ITEM_GLASS_BOTTLE,3)].into_iter().enumerate(){
        st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let entry=create_world_entry(&out.join("mundos"),"QA ninho de carvalho",QA_SEED,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,SAVE_VERSION_BEES);assert_eq!(back.world.bees,w.bees);
    println!("BEE_TREE_PREPARE_OK grown=1 sapling=1 nests=1 bees=3 reopened=1");
    Ok(())
}
