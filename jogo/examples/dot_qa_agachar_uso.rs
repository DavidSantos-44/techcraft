use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{door_block,AIR,CHEST,FURNACE,STONE},
    chunk::ChunkPos,generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_STONE},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
const SEED:u64=20261215;
const Y:i32=152;
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_agachar_uso <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let mut w=World::new(SEED);
    let cp=ChunkPos::new(0,0);
    w.insert_chunk(generate_chunk(SEED,cp));
    for x in 3..14 {for z in 4..14 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for dy in 0..7 {w.set_block_quiet(IVec3::new(x,Y+dy,z),AIR);}
    }}
    w.set_block_quiet(IVec3::new(7,Y,7),CHEST);
    w.set_block_quiet(IVec3::new(9,Y,7),FURNACE);
    w.set_block_quiet(IVec3::new(11,Y,7),door_block(false,false,0));
    w.set_block_quiet(IVec3::new(11,Y+1,7),door_block(true,false,0));
    w.relight_chunk(cp);
    let feet=Vec3::new(7.5,Y as f32,10.5);
    let mut view=Player::new(feet);
    view.pitch=-0.32;
    let reg=ItemRegistry::new();let mut state=SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_STONE,6));
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Clique agachado na construcao",SEED,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let restored=load_game(&entry.save_path)?;
    assert_eq!(restored.versao,16);
    assert_eq!(raycast(&restored.world,view.eye(),view.look_dir(),6.).unwrap().id,CHEST);
    let player=restored.player.unwrap();
    assert!(player.survival.inventory.held().is_none()&&player.survival.offhand().is_none());
    assert_eq!(player.survival.inventory.slots[1].unwrap().item,ITEM_STONE);
    println!("v16 reaberto: mira no baú, duas mãos vazias, pedra no slot 2.");
    Ok(())
}
