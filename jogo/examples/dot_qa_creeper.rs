//! Plataforma original de QA, não acessa mundos pessoais.
use jogo_voxel::{
    block::{AIR,STONE},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},mobs::{update_mobs_weather,Mob,MobKind},
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_creeper <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::from_world(8,8);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for z in 1..=14 {for x in 2..=13 {
        for y in 140..=145 {
            let wall=(x==2||x==13||z==1||z==14)||(z==8&&(7..=9).contains(&x)&&y<144);
            w.set_block_quiet(IVec3::new(x,y,z),if y==140||y==145||wall{STONE}else{AIR});
        }
    }}
    w.relight_positions(&[cp]);
    let origin=Vec3::new(8.5,141.,4.5);
    let behind=Vec3::new(8.5,141.,9.5);
    let exposed=Vec3::new(8.5,141.,6.5);
    let entry=create_world_entry(&out.join("mundos"),"QA creeper e cobertura",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(behind,0.,0.,behind,SurvivalState::new()),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let mut mobs = vec![Mob::new(MobKind::Creeper, origin, 18247)];
    let first = update_mobs_weather(&mut mobs, &back.world, exposed, true, 0.5, 0.05, false);
    assert_eq!(first.creeper_ignited.len(), 1);
    assert!(first.creeper_explosions.is_empty());
    let sheltered = update_mobs_weather(&mut mobs, &back.world, behind, true, 0.5, 0.05, false);
    assert!(sheltered.creeper_explosions.is_empty());
    assert_eq!(mobs[0].creeper_fuse_progress(), 0.0);
    let mut mobs = vec![Mob::new(MobKind::Creeper, origin, 18247)];
    let mut ticks = 0;
    let center = loop {
        ticks += 1;
        let step = update_mobs_weather(&mut mobs, &back.world, exposed, true, 0.5, 0.05, false);
        if let Some(center) = step.creeper_explosions.first() {
            assert_eq!(step.creeper_explosions.len(), 1);
            break *center;
        }
        assert!(ticks < 40);
    };
    assert_eq!(ticks, 30);
    assert!(mobs.is_empty());
    let mut world = back.world;
    let before = jogo_voxel::mobs::creeper_blast_exposure(&world, center, exposed);
    assert!(before > 0.0);
    let (changed, _) = jogo_voxel::structures::explode_destroyed(
        &mut world, center.block_pos(), jogo_voxel::mobs::CREEPER_BLAST_RADIUS,
    );
    assert!(!changed.is_empty());
    println!("QA creeper: cobertura cancelou o pavio; em área aberta, 1 evento no tick {ticks} e {} blocos afetados.", changed.len());
    Ok(())
}
