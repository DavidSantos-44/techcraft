use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{piston_block,AIR,OBSIDIAN,GLOWSTONE,LEVER_OFF,PLANKS,STONE},
    chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},physics::Player,redstone::Redstone,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=152;
fn p(x:i32,z:i32)->IVec3{IVec3::new(x,Y,z)}
fn settle(rs:&mut Redstone,w:&mut World){
    for _ in 0..40 {
        rs.tick(w,0.05);
        if rs.pending()==0 {return;}
    }
    panic!("fila não convergiu");
}
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_pistao_cadeia <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    let mut w=World::new(seed);
    for cp in chunks {w.insert_chunk(generate_chunk(seed,cp));}
    for x in 2..22 {for z in 2..15 {
        w.set_block_quiet(p(x,z)+IVec3::new(0,-1,0),STONE);
        for y in Y..Y+8 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    for (z,n) in [(3,0),(6,12),(9,13),(12,3)] {
        w.set_block_quiet(p(4,z),LEVER_OFF);
        w.set_block_quiet(p(5,z),piston_block(0,2));
        for i in 0..n {
            w.set_block_quiet(p(6+i,z),if i%2==0 {STONE} else {PLANKS});
        }
    }
    w.set_block_quiet(p(17,6),GLOWSTONE);
    w.set_block_quiet(p(8,12),OBSIDIAN);
    w.relight_positions(&chunks);
    let feet=Vec3::new(4.5,Y as f32,14.4);
    let mut view=Player::new(feet);
    view.pitch=-0.5;
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,SurvivalState::new());
    let entry=create_world_entry(&out.join("mundos"),"QA Pistão de 12 blocos",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?.world;
    let mut rs=Redstone::new();
    for z in [3,6,9,12] {rs.toggle_lever(&mut back,p(4,z));}
    settle(&mut rs,&mut back);
    let confirm=|w:&World| {
        for z in [3,6] {assert_eq!(w.get_block(p(5,z)),piston_block(1,2));}
        for z in [9,12] {assert_eq!(w.get_block(p(5,z)),piston_block(0,2));}
        assert_eq!(w.get_block(p(18,6)),GLOWSTONE);
        assert_eq!(w.get_light(p(18,6)).1,15);
        assert_eq!(w.get_block(p(18,9)),STONE);
        assert_eq!(w.get_block(p(8,12)),OBSIDIAN);
    };
    confirm(&back);
    let scratch=out.join("pistao-reabertura.dvxl");
    save_game(&back,&player,&HashMap::new(),&scratch)?;
    let mut loaded=load_game(&scratch)?.world;
    let mut rs=Redstone::new();
    rs.revalidate_loaded_powered_rails(&loaded);
    settle(&mut rs,&mut loaded);
    confirm(&loaded);
    rs.toggle_lever(&mut loaded,p(4,6));
    settle(&mut rs,&mut loaded);
    assert_eq!(loaded.get_block(p(6,6)),AIR);
    assert_eq!(loaded.get_block(p(18,6)),GLOWSTONE);
    std::fs::remove_file(scratch)?;
    println!("QA Pistão de 12 blocos: vazio e 12 estendem; 13 e obsidiana não mexem; luz se desloca, reabertura não duplica, recolher não puxa.");
    Ok(())
}
