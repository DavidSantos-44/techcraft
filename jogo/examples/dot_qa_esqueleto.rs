//! Plataforma original de QA, não acessa mundos pessoais.
use jogo_voxel::{
    block::{AIR,STONE},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},mobs::{update_mobs_weather,Mob,MobKind},
    endgame::{step_projectile,ProjectileEvent,ProjectileKind},
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_esqueleto <pasta-nova>")?);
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
    let behind=Vec3::new(8.5,141.,12.5);
    let exposed=Vec3::new(11.5,141.,10.5);
    let entry=create_world_entry(&out.join("mundos"),"QA esqueleto e parede",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(behind,0.,0.,behind,SurvivalState::new()),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let mut mobs=vec![Mob::new(MobKind::Skeleton,origin,18239)];
    mobs[0].shoot_cooldown=0.0;
    let blocked=update_mobs_weather(&mut mobs,&back.world,behind,true,0.5,0.05,false);
    assert!(!blocked.projectiles.iter().any(|p|p.kind==ProjectileKind::SkeletonArrow));
    let mut shooter=vec![Mob::new(MobKind::Skeleton,origin,18239)];
    assert_eq!(mobs[0].health,20.0);
    shooter[0].shoot_cooldown=0.0;
    let mut arrow=(0..100).find_map(|_|{
        update_mobs_weather(&mut shooter,&back.world,exposed,true,0.5,0.05,false)
            .projectiles.into_iter().find(|p|p.kind==ProjectileKind::SkeletonArrow)
    }).ok_or("o esqueleto não disparou com linha de visão")?;
    let mut hit=false;
    for _ in 0..100{
        match step_projectile(&mut arrow,&back.world,exposed,true,0.05){
            ProjectileEvent::HitPlayer=>{hit=true;break;},
            ProjectileEvent::HitBlock|ProjectileEvent::Expired=>break,
            ProjectileEvent::HitItemFrame(frame)=>return Err(format!("moldura inesperada no cenário de esqueleto: {frame:?}").into()),
            ProjectileEvent::HitPainting(i)=>return Err(format!("quadro inesperado no cenário de esqueleto: {i}").into()),
            ProjectileEvent::HitGateway(pos)=>return Err(format!("portal inesperado no cenário de esqueleto: {pos:?}").into()),
            #[cfg(feature="experimental-jukebox-loot")]
            ProjectileEvent::HitMob(i)=>return Err(format!("mob inesperado sem alvos de mob no cenário de esqueleto: {i}").into()),
            ProjectileEvent::Flying=>{},
        }
    }
    assert!(hit);
    println!("QA esqueleto e parede: nenhum disparo através da parede, flecha atingiu no lado exposto, sem fogo sob o teto.");
    Ok(())
}
