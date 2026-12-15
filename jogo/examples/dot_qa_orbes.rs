//! Plataforma original para testar XP no chão sem usar saves pessoais.
use jogo_voxel::{
    block::{AIR,GLASS,GRASS},chunk::ChunkPos,drops::{update_xp_orbs,XpOrb},
    generation::generate_chunk,math::{IVec3,Vec3},save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut a=std::env::args_os().skip(1);
    let out=PathBuf::from(a.next().ok_or("use dot_qa_orbes <pasta-nova>")?);
    if a.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    let y=(0..=15).flat_map(|z|(4..=12).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 0..=15 {for x in 4..=12 {
        let edge=x==4||x==12||z==0||z==15;
        w.set_block_quiet(IVec3::new(x,y,z),GRASS);
        w.set_block_quiet(IVec3::new(x,y+1,z),if edge{GLASS}else{AIR});
        w.set_block_quiet(IVec3::new(x,y+2,z),AIR);
        w.set_block_quiet(IVec3::new(x,y+3,z),AIR);
    }}
    w.relight_positions(&[cp]);
    let pos=Vec3::new(8.0,(y+1) as f32,13.75);
    let goal=Vec3::new(8.0,pos.y,3.0);
    let drops=[(3,-0.22),(7,0.22),(17,0.)].map(|(amount,dx)|XpOrb{
        amount,pos:Vec3::new(goal.x+dx,goal.y+0.12,goal.z),vel:Vec3::ZERO,age:0.,pickup_delay:0.,
    });
    w.set_orb_records(&drops).map_err(|e|format!("{e:?}"))?;
    let entry=create_world_entry(&out.join("mundos"),"QA orbes de experiência",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,-0.11,pos,SurvivalState::new()),&HashMap::new(),&entry.save_path)?;
    let mut loaded=load_game(&entry.save_path)?;
    let mut pool=loaded.world.take_orb_records();
    assert_eq!(pool.len(),3);
    assert!(loaded.world.take_orb_records().is_empty());
    assert_eq!(update_xp_orbs(&mut pool,&loaded.world,pos,0.05),0);
    let got=update_xp_orbs(&mut pool,&loaded.world,goal,0.05);
    assert_eq!(got,27);
    assert_eq!(update_xp_orbs(&mut pool,&loaded.world,goal,0.05),0);
    let data=loaded.player.ok_or("sem jogador")?;
    let mut collected=data.survival;
    collected.experience.add(got);
    loaded.world.set_orb_records(&pool).map_err(|e|format!("{e:?}"))?;
    let check=jogo_voxel::save::game_from_bytes(&jogo_voxel::save::game_to_bytes(&loaded.world,Some(&PlayerSave::new(goal,0.,0.,pos,collected)),&HashMap::new()))?;
    assert!(check.world.orb_records().is_empty());
    assert_eq!(check.player.unwrap().survival.experience.total,27);
    println!("QA orbes de experiência: 3 orbes reabertos, 27 XP recolhidos uma vez, 0 orbes após salvar");
    Ok(())
}
