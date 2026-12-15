use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{wire_block,AIR,BUTTON_OFF,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,STONE},
    chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},
    physics::Player,raycast::raycast,redstone::Redstone,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
const Y:i32=152;
const SEED:u64=20261215;
fn p(x:i32,z:i32)->IVec3 { IVec3::new(x,Y,z) }
fn main()->Result<(),Box<dyn std::error::Error>>{
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_botao_pulso <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let mut w=World::new(SEED);
    let cs=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    for cp in cs { w.insert_chunk(generate_chunk(SEED,cp)); }
    for x in 12..21 { for z in 4..14 {
        w.set_block_quiet(p(x,z)+IVec3::new(0,-1,0),STONE);
        for dy in 0..7 { w.set_block_quiet(p(x,z)+IVec3::new(0,dy,0),AIR); }
    }}
    let (button,lamp)=(p(15,7),p(17,7));
    w.set_block_quiet(button,BUTTON_OFF);
    w.set_block_quiet(p(16,7),wire_block(0));
    w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
    for cp in cs { w.relight_chunk(cp); }
    let feet=Vec3::new(15.5,Y as f32,9.4);
    let mut view=Player::new(feet); view.pitch=-0.67;
    let state=SurvivalState::new();
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Pulso do botao",SEED,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let mut w=load_game(&entry.save_path)?.world;
    assert_eq!(raycast(&w,view.eye(),view.look_dir(),5.).unwrap().block,button);
    let mut red=Redstone::new();
    assert!(red.press_button(&mut w,button));
    for step in 1..=20 {
        assert!(!red.press_button(&mut w,button));
        red.tick(&mut w,0.05);
        assert_eq!(w.get_block(lamp),if step==20 {REDSTONE_LAMP_OFF} else {REDSTONE_LAMP_ON});
    }
    assert!(red.press_button(&mut w,button));
    red.tick(&mut w,0.);
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
    println!("Mira validada; 20 cliques a cada 50 ms não prolongam o pulso; novo clique religa após soltar.");
    Ok(())
}
