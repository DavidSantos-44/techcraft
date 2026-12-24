//! Horta original de teste; não lê nenhum save pessoal.
use jogo_voxel::{
    block::{AIR,CARROT_0,DIRT,FARMLAND,GRASS,SAPLING,crop_stage,wheat_block,wheat_stage},
    chunk::ChunkPos,
    crafting::{recipes,CraftingGrid},
    farming::{apply_bone_meal,BoneMealResult,FarmRng},
    generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BONE,ITEM_BONE_MEAL},
    math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,
    survival::{GameMode,SurvivalState},
    world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut a=std::env::args_os().skip(1);
    let out=PathBuf::from(a.next().ok_or("use dot_qa_farinha <pasta-nova>")?);
    if a.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::from_world(8,8);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    let y=(3..=11).flat_map(|z|(3..=11).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 3..=11 {for x in 3..=11 {
        w.set_block_quiet(IVec3::new(x,y,z),GRASS);
        w.set_block_quiet(IVec3::new(x,y+1,z),AIR);
        w.set_block_quiet(IVec3::new(x,y+2,z),AIR);
    }}
    let wheat=IVec3::new(7,y+1,7); let carrot=IVec3::new(8,y+1,7); let mature=IVec3::new(9,y+1,7);
    let invalid=IVec3::new(9,y,8); let sapling=IVec3::new(5,y+1,5);
    for x in 7..=9{w.set_block_quiet(IVec3::new(x,y,7),FARMLAND);}
    w.set_block_quiet(wheat,wheat_block(0));
    w.set_block_quiet(carrot,CARROT_0);
    w.set_block_quiet(mature,wheat_block(3));
    w.set_block_quiet(invalid,DIRT);
    w.set_block_quiet(sapling,SAPLING);
    w.relight_positions(&[cp]);
    let pos=Vec3::new(8.5,(y+1) as f32,9.35);
    let reg=ItemRegistry::new();
    let mut player=SurvivalState::new();
    player.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_BONE,3));
    player.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_BONE_MEAL,8));
    let entry=create_world_entry(&out.join("mundos"),"QA farinha de osso",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,-0.35,pos,player),&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    let mut grid=CraftingGrid::new(2,2);
    grid.cells[2]=Some(ItemStack::new(&reg,ITEM_BONE,1));
    let made=grid.craft_once_with_remainders(&recipes(),&reg).ok_or("receita de osso não encontrada")?;
    assert_eq!((made.output.item,made.output.count),(ITEM_BONE_MEAL,3));
    let mut rng=FarmRng::new(seed);
    for pos in [wheat,carrot] {
        let grew=apply_bone_meal(&mut back.world,pos,&mut rng);
        assert!(grew.consumes());
        assert!(matches!(grew,BoneMealResult::Grew(_)));
    }
    assert!(wheat_stage(back.world.get_block(wheat)).unwrap()>0);
    assert!(crop_stage(back.world.get_block(carrot)).unwrap().1>0);
    for pos in [mature,invalid]{
        assert!(!apply_bone_meal(&mut back.world,pos,&mut rng).consumes());
    }
    println!("QA farinha de osso: 1 osso→3; trigo/cenoura cresceram; trigo maduro e terra não consumiram.");
    Ok(())
}
