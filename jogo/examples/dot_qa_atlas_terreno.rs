use jogo_voxel::{
    block::{AIR, DIRT, GRASS, GRAVEL, LEAVES, LOG, SAND, STONE, WATER},
    chunk::ChunkPos, generation::terrain_height, math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};

const SEED:u64=20261217;
fn main()->Result<(),Box<dyn std::error::Error>> {
    let path=PathBuf::from(std::env::args_os().nth(1).ok_or("informe uma pasta nova")?);
    std::fs::create_dir(&path)?;
    let mut world=World::new(SEED);
    let center=ChunkPos::new(0,0);
    world.generate_area(center,2);
    let y=(-15..=15).flat_map(|x|(-15..=11).map(move |z|terrain_height(SEED,x,z))).max().unwrap()+5;
    assert!((0..=235).contains(&y));
    for z in -15..=11 {for x in -15..=15 {world.set_block_quiet(IVec3::new(x,y-1,z),GRASS);}}
    let samples=[STONE,GRAVEL,SAND,DIRT,GRASS,LOG,LEAVES];
    for (i, block) in samples.into_iter().enumerate() {
        for x in (i as i32*4-13)..=(i as i32*4-11) {
            for z in -8..=-6 {
                world.set_block_quiet(IVec3::new(x,y,z),block);
                if z==-8 {world.set_block_quiet(IVec3::new(x,y+1,z),block);}
            }
        }
    }
    for z in -14..=-11 {for x in -8..=8 {
        world.set_block_quiet(IVec3::new(x,y,z),
            if z==-14 || z==-11 || x==-8 || x==8 {STONE}else{WATER});
    }}
    let eye_pos=Vec3::new(0.5,y as f32,9.5);
    assert_eq!(world.get_block(eye_pos.block_pos()),AIR);
    let mut s=SurvivalState::new();
    s.mode=GameMode::Survival;
    let player=PlayerSave::new(eye_pos,0.,-0.14,eye_pos,s);
    let entry=create_world_entry(&path.join("mundos"),"QA Atlas do terreno",SEED,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.player.as_ref(),Some(&player));
    assert_eq!(loaded.world.get_block(IVec3::new(0,y,-12)),WATER);
    assert_eq!(loaded.world.get_block(IVec3::new(-12,y,-7)),STONE);
    println!("Cena única reaberta: câmera {eye_pos:?}, amostras de terreno e água verificadas.");
    Ok(())
}
