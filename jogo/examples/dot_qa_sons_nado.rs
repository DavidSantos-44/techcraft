use jogo_voxel::{
    audio::Sound, block::{AIR,GLOWSTONE,STONE,WATER}, chunk::ChunkPos,
    generation::generate_chunk, math::{IVec3,Vec3}, physics::EYE_HEIGHT,
    save::{load_game,save_game,PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, swim_audio::SwimAudio, world::World,
};
use std::{collections::HashMap,path::PathBuf};
const Y:i32=149;
const SEED:u64=20261215;
const DECK:Vec3=Vec3::new(8.5,Y as f32+0.01,12.5);
const UNDER:Vec3=Vec3::new(8.5,Y as f32-2.15,6.5);
fn room()->World{
    let c=ChunkPos::from_world(8,8);
    let mut w=World::new(SEED);
    w.insert_chunk(generate_chunk(SEED,c));
    for x in 1..=14 { for z in 2..=14 { for y in (Y-5)..=(Y+5) {
        let border=x==1||x==14||z==2||z==14;
        let id=if border||y==Y+5||y<=Y-5 {STONE}
        else if (3..=11).contains(&x)&&(4..=10).contains(&z) && y<Y {WATER}
        else if y<Y {STONE}
        else {AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    } } }
    // Patamar próprio para subir do lado esquerdo e sair na plataforma.
    for z in 4..=10 {
        w.set_block_quiet(IVec3::new(3,Y-1,z),STONE);
        w.set_block_quiet(IVec3::new(4,Y-2,z),STONE);
    }
    for (x,z) in [(4,4),(8,6),(11,9),(8,12)] {
        w.set_block_quiet(IVec3::new(x,Y+4,z),GLOWSTONE);
    }
    w.relight_positions(&[c]);
    w
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_sons_nado <pasta-nova>")?);
    if args.next().is_some() {return Err("informe só a pasta nova".into());}
    std::fs::create_dir(&out)?;
    for (name,spawn,wet) in [("QA audio nado 1 - piscina",DECK,false),("QA audio nado 2 - reabrir submerso",UNDER,true)] {
        let mode=GameMode::Survival;
        let state=SurvivalState::new();
        let entry=create_world_entry(&out.join("mundos"),name,SEED,mode.name())?;
        save_game(&room(),&PlayerSave::new(spawn,0.0,0.0,DECK,state),&HashMap::new(),&entry.save_path)?;
        let reopened=load_game(&entry.save_path)?;
        let at=reopened.player.ok_or("sem jogador")?.pos;
        assert_eq!((at-spawn).length(),0.0);
        let mut sound=SwimAudio::default();
        let simulate=|s:&mut SwimAudio,at:Vec3|s.advance(&reopened.world,at,at+Vec3::new(0.,EYE_HEIGHT,0.),Vec3::ZERO,false,0.05);
        for _ in 0..10{assert_eq!(simulate(&mut sound,at),[None,None]);}
        if wet {
            simulate(&mut sound,DECK);
            assert_eq!(simulate(&mut sound,DECK),[None,Some(Sound::UnderwaterExit)]);
        }else{
            simulate(&mut sound,UNDER);
            assert_eq!(simulate(&mut sound,UNDER),[Some(Sound::WaterSplash),Some(Sound::UnderwaterEnter)]);
        }
        println!("PASSOU {name}: reabertura silenciosa e transição real confirmada");
    }
    Ok(())
}
