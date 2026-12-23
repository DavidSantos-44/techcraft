//! Cena descartável; não lê instalação nem mundos pessoais.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,GRASS,JUNGLE_LOG,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,cocoa::State,
    item::{ItemRegistry,ItemStack,ITEM_WHEAT,ITEM_BONE_MEAL},dye_palette::COCOA_BEANS_ITEM as BEANS,
    math::{IVec3,Vec3},physics::Player,raycast::raycast,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_cacau <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=78701;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 3..=13{for z in 3..=13{for y in 150..=157{
        w.set_block_quiet(IVec3::new(x,y,z),if y==150{GRASS}else{AIR});
    }}}
    let log=IVec3::new(8,152,7);
    for x in [8,5]{for y in 151..=154{w.set_block_quiet(IVec3::new(x,y,7),JUNGLE_LOG);}}
    let ripe=IVec3::new(5,152,8);
    w.set_block_quiet(ripe,State{age:2,facing:0}.id());
    let table=IVec3::new(11,151,10);w.set_block_quiet(table,CRAFTING_TABLE);w.relight_chunk(cp);
    let reg=ItemRegistry::new();let mut s=SurvivalState::new();s.mode=GameMode::Survival;s.hunger=8.;s.saturation=0.;
    for (slot,item,n) in [(0,BEANS,2),(1,ITEM_BONE_MEAL,4),(2,ITEM_WHEAT,4)]{s.inventory.slots[slot]=Some(ItemStack::new(&reg,item,n));}
    let feet=Vec3::new(8.5,151.,10.5);let p=Player::new(feet);
    let hit=raycast(&w,p.eye(),p.look_dir(),4.5).unwrap();assert_eq!(hit.block,log);assert_eq!(hit.place_pos(),IVec3::new(8,152,8));
    let entry=create_world_entry(&out.join("mundos"),"QA cacau e biscoito",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(feet,p.yaw,p.pitch,feet,s),&HashMap::new(),&entry.save_path)?;
    let before=std::fs::read(&entry.save_path)?;let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.world.get_block(log),JUNGLE_LOG);assert_eq!(reopened.world.get_block(ripe),State{age:2,facing:0}.id());
    assert_eq!(reopened.world.get_block(table),CRAFTING_TABLE);let player=reopened.player.unwrap();
    assert_eq!(player.survival.inventory.count_item(BEANS),2);assert_eq!(player.survival.inventory.count_item(ITEM_BONE_MEAL),4);
    assert_eq!(player.survival.inventory.count_item(ITEM_WHEAT),4);assert_eq!(player.survival.hunger,8.);
    assert_eq!(std::fs::read(&entry.save_path)?,before);
    println!("COCOA_PREPARE_OK blank_log=1 ripe=1 beans=2 meal=4 wheat=4 table=1 hunger=8 reopened=1 source_unchanged=1");Ok(())
}
