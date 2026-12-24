//! Sala descartável para marcar renascimento sem avançar o dia.
use jogo_voxel::{
    block::{AIR,GLOWSTONE,GOLD_BLOCK,IRON_BLOCK,LAVA,STONE},
    building::{bed_exists_near,place_bed,use_bed_for_sleep,SleepResult},
    chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    sky::DayCycle,survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_cama_dia <pasta-nova>")?);
    if args.next().is_some(){return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let c=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,c));
    for x in 1..=14 {for z in 2..=14 {for y in 145..=155 {
        let shell=x==1||x==14||z==2||z==14;
        let block=if shell||y<=147{STONE}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),block);
    }}}
    let bed=IVec3::new(8,148,7);
    assert!(place_bed(&mut w,bed,0));
    w.set_block_quiet(IVec3::new(3,147,11),GOLD_BLOCK);
    for z in 7..=9 {for x in 10..=12 {
        w.set_block_quiet(IVec3::new(x,147,z),if x==11&&z==8 {LAVA}else{IRON_BLOCK});
    }}
    w.set_block_quiet(IVec3::new(3,150,8),GLOWSTONE);
    w.relight_positions(&[c]);
    let state=SurvivalState::new();
    let start=Vec3::new(8.5,148.0,10.5);
    let fallback=Vec3::new(3.5,148.0,11.5);
    let entry=create_world_entry(&out.join("mundos"),"QA cama de dia",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(start,0.,-0.35,fallback,state),&HashMap::new(),&entry.save_path)?;
    let mut check=load_game(&entry.save_path)?;
    let mut player=check.player.take().ok_or("sem jogador")?;
    assert_eq!(player.spawn,fallback);
    let mut day=DayCycle{time_of_day:0.25,..Default::default()};
    let (outcome, spawn)=use_bed_for_sleep(&check.world,bed,&mut day,false).ok_or("sem cama")?;
    assert_eq!(outcome,SleepResult::Daytime);
    assert_eq!(day.time_of_day.to_bits(),0.25f32.to_bits());
    player.spawn=spawn.ok_or("ponto não marcado")?;
    assert_ne!(player.spawn,fallback);
    let verify=out.join("verificacao-interna.sav");
    save_game(&check.world,&player,&HashMap::new(),&verify)?;
    let reopened=load_game(&verify)?;
    assert_eq!(reopened.player.unwrap().spawn,player.spawn);
    assert!(bed_exists_near(&reopened.world,player.spawn));
    std::fs::remove_file(verify)?;
    println!("PASSOU: dia 0,25 intacto; spawn original {:?} → {:?}, salvo/reaberto.",fallback,player.spawn);
    Ok(())
}
