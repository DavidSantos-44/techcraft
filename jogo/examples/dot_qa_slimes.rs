// Mundo descartável; tamanho e posição preparados, sem spawn global.
use jogo_voxel::{world::World,block::{AIR,STONE},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    item::{ItemRegistry,ItemStack,ITEM_IRON_SWORD},survival::{GameMode,SurvivalState},physics::Player,
    save::{save_game,load_game,PlayerSave},shell::{create_world_entry,list_worlds}};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_slimes <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    std::fs::create_dir(&dir)?;
    let mut world=World::new(901);let worlds=dir.join("mundos");
    for x in 1..=15{for z in 1..=15{world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=157{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    // Two large specimens on opposite sides of the arena. Magma cube
    // placed here by explicit QA fixture, not natural Overworld spawn.
    let a=Mob::new_slime(MobKind::Slime,Vec3::new(5.5,150.,5.5),10001,4).unwrap();
    let b=Mob::new_slime(MobKind::MagmaCube,Vec3::new(11.5,150.,11.5),10003,4).unwrap();
    assert!(world.set_qa_slimes(&[a,b]));
    let feet=Vec3::new(8.5,150.,8.5);let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    let registry=ItemRegistry::new();state.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM_IRON_SWORD,1));
    let v=a.pos+Vec3::new(0.,1.,0.)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-v.x).atan2(-v.z),v.y.atan2(v.x.hypot(v.z)),feet,state);
    let entry=create_world_entry(&worlds,"QA slimes e cubos de magma",901,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let got=load_game(&entry.save_path)?;assert_eq!(got.versao,100);assert_eq!(got.world.qa_slime_count(),2);
    assert_eq!(list_worlds(&worlds).len(),1);println!("SLIME_PREPARE_OK mobs=2 size4=2 save=100 reopens=1");
    Ok(())
}
