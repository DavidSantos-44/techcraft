use jogo_voxel::{
    block::{LANTERN,LANTERN_HANGING}, chunk::ChunkPos, generation::generate_chunk,
    math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, village::village_plan, world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_vila_contato <pasta-nova>")?);
    if args.next().is_some() {return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261212;
    let center=village_plan(seed,(0,0)).ok_or("vila de QA ausente")?.center;
    assert_eq!(center,IVec3::new(53,146,75));
    let mut w=World::new(seed);
    let cp=ChunkPos::from_world(center.x,center.z);
    w.insert_chunks_batch((-2..=2).flat_map(|dz|(-2..=2).map(move|dx|cp.offset(dx,dz))).map(|p|generate_chunk(seed,p)).collect());
    let posts=[(48,70),(48,80),(58,70),(58,80)];
    let count=posts.iter().filter(|&&(x,z)|(148..=151).any(|y|w.get_block(IVec3::new(x,y,z))==LANTERN)).count();
    assert_eq!(count,4);
    assert!((148..=151).any(|y|w.get_block(IVec3::new(53,y,75))==LANTERN_HANGING));
    let mut pos=None;
    'search: for z in 80..=85 {for x in 50..=55 {for y in 147..=150 {
        let p=Vec3::new(x as f32+0.5,y as f32,z as f32+0.5);
        if w.is_solid(IVec3::new(x,y-1,z))&&!w.is_solid(IVec3::new(x,y,z))&&!w.is_solid(IVec3::new(x,y+1,z)) {
            pos=Some(p);
            break 'search;
        }
    }}}
    let p=pos.ok_or("sem apoio de spawn na praça")?;
    let yaw=(-(53.5-p.x)).atan2(-(75.5-p.z));
    let save=PlayerSave::new(p,yaw,-0.05,p,SurvivalState::new());
    let entry=create_world_entry(&out.join("mundos"),"QA vila e apoios",seed,GameMode::Survival.name())?;
    save_game(&w,&save,&HashMap::new(),&entry.save_path)?;
    assert_eq!(load_game(&entry.save_path)?.player,Some(save));
    println!("QA vila: seed {seed}, praça X53 Y146 Z75, quatro postes e lanterna do poço presentes; ponto seguro gravado.");
    Ok(())
}
