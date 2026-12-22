//! Mundo descartável para testar o primeiro avanço por portal, com
//! catálogo da instalação Java em runtime. Não incorpora dados locais.
use jogo_voxel::{advancement_qa,dimension::create_portal,math::Vec3,save::{save_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(args.next().ok_or("use dot_qa_avancos <pasta-nova>")?);
    if args.next().is_some(){return Err("pasta nova única".into());}
    std::fs::create_dir(&root)?;
    let seed=693;let mut w=World::new(seed);
    let portal=create_portal(&mut w,Vec3::new(8.5,160.,8.5));
    let pos=Vec3::new(portal.min.x as f32+0.5,portal.min.y as f32,portal.min.z as f32+1.5);
    let p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    let entry=create_world_entry(&root.join("mundos"),"QA avanços",seed,GameMode::Survival.name())?;
    save_game(&w,&p,&Default::default(),&entry.save_path)?;
    advancement_qa::sign_new(&root,&entry.save_path)?;
    assert!(advancement_qa::is_qa_save(&root,&entry.save_path));
    assert!(advancement_qa::Session::open(&root,&entry.save_path)?.0.progress.obtained.is_empty());
    println!("ADVANCEMENT_QA_PREPARE_OK portal=1 signed=1 empty=1");
    Ok(())
}
