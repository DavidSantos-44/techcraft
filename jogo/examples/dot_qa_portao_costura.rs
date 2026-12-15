use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{gate_block,AIR,OAK_FENCE,STONE},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},physics::Player,raycast::raycast,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
const Y:i32=152;
const SEED:u64=20261215;
fn p(x:i32,z:i32)->IVec3 { IVec3::new(x,Y,z) }
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_portao_costura <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let mut w=World::new(SEED);
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    for cp in chunks { w.insert_chunk(generate_chunk(SEED,cp)); }
    for x in 11..22 { for z in 4..15 {
        w.set_block_quiet(p(x,z)+IVec3::new(0,-1,0),STONE);
        for dy in 0..7 { w.set_block_quiet(p(x,z)+IVec3::new(0,dy,0),AIR); }
    }}
    for x in [14,15,17,18] { w.set_block_quiet(p(x,7),OAK_FENCE); }
    w.set_block_quiet(p(16,7),gate_block(false,0));
    w.set_block_quiet(p(15,11),OAK_FENCE);
    w.set_block_quiet(p(16,11),gate_block(false,2));
    for cp in chunks { w.relight_chunk(cp); }
    let feet=Vec3::new(16.5,Y as f32,9.4);
    let mut view=Player::new(feet);
    view.pitch=-0.4;
    let state=SurvivalState::new();
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Portao na costura",SEED,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let mut w=load_game(&entry.save_path)?.world;
    assert_eq!(raycast(&w,view.eye(),view.look_dir(),5.).unwrap().block,p(16,7));
    let touches=|w:&World,z| w.collision_boxes(p(15,z)).iter().any(|b| b.max.x==16.);
    assert!(touches(&w,7));
    assert!(!touches(&w,11));
    assert!(!w.collision_boxes(p(16,7)).is_empty());
    assert_eq!(jogo_voxel::building::toggle_gate(&mut w,p(16,7)),Some(true));
    assert!(touches(&w,7)); assert!(w.collision_boxes(p(16,7)).is_empty());
    println!("Costura X=16 reaberta: alinhado liga e alterna colisão, perpendicular não cria braço.");
    Ok(())
}
