use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{trapdoor_block,CHEST,STONE},chunk::{Chunk,ChunkPos},
    item::{ItemRegistry,ItemStack,ITEM_STONE},math::{IVec3,Vec3},physics::Player,
    raycast::{raycast,raycast_selection},save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=131;
fn p(x:i32,z:i32)->IVec3 {IVec3::new(x,Y,z)}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let dir=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_mira_alcapao <pasta-nova>")?);
    std::fs::create_dir(&dir)?;
    let cp=ChunkPos::new(0,0);let seed=20261215;
    let mut w=World::new(seed);w.insert_chunk(Chunk::new(cp));
    for x in 4..15 {for z in 4..15 { w.set_block_quiet(p(x,z)+IVec3::new(0,-1,0),STONE); }}
    for (x,open) in [(8,false),(11,true)] {
        w.set_block_quiet(p(x,8),trapdoor_block(false,open,3));
        w.set_block_quiet(p(x,7),CHEST);
    }
    w.relight_chunk(cp);
    let feet=Vec3::new(8.5,Y as f32,11.5);
    let mut player=Player::new(feet);
    player.pitch=-0.30;
    let reg=ItemRegistry::new();let mut state=SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_STONE,4));
    let player=PlayerSave::new(feet,player.yaw,player.pitch,feet,state);
    let entry=create_world_entry(&dir.join("mundos"),"QA Mira no vao do alcapao",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.versao,16);
    for (x,solid_x,solid_pitch) in [(8,8.5,-0.47),(11,11.1,-0.30)] {
        let mut view=Player::new(Vec3::new(x as f32+0.5,Y as f32,11.5));
        view.pitch=-0.30;
        assert_eq!(raycast(&reopened.world,view.eye(),view.look_dir(),6.).unwrap().block,p(x,8));
        assert_eq!(raycast_selection(&reopened.world,view.eye(),view.look_dir(),6.).unwrap().block,p(x,7));
        let mut view=Player::new(Vec3::new(solid_x,Y as f32,11.5));
        view.pitch=solid_pitch;
        assert_eq!(raycast_selection(&reopened.world,view.eye(),view.look_dir(),6.).unwrap().block,p(x,8));
    }
    println!("Mundo v16 reaberto: seleção no vão pega baú; na placa, alçapão aberto ou fechado.");
    Ok(())
}
