// Arena descartável: somente dois husks preparados; sem spawn natural.
use jogo_voxel::{world::World,block::{AIR,STONE,GLASS,WATER},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    item::{ItemRegistry,ItemStack,ITEM_IRON_SWORD,ITEM_SHIELD},survival::{GameMode,SurvivalState},physics::Player,
    save::{save_game,load_game,PlayerSave},shell::{create_world_entry,list_worlds}};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_husks <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    std::fs::create_dir(&dir)?;
    let mut world=World::new(903);let worlds=dir.join("mundos");
    for x in 1..=15{for z in 1..=15{world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=157{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    for x in 9..=13{for z in 9..=13{for y in 150..=155{
        world.set_block_quiet(IVec3::new(x,y,z),if x==9||x==13||z==9||z==13||y==155{GLASS}else if y<=153{WATER}else{AIR});
    }}}
    let a=Mob::new(MobKind::Husk,Vec3::new(5.5,150.,5.5),10301);
    let b=Mob::new(MobKind::Husk,Vec3::new(11.5,150.,11.5),10303);
    assert!(world.set_qa_husks(&[a,b]));
    let feet=Vec3::new(8.5,150.,8.5);let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    let registry=ItemRegistry::new();state.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM_IRON_SWORD,1));
    state.inventory.slots[1]=Some(ItemStack::new(&registry,ITEM_SHIELD,1));
    let v=a.pos+Vec3::new(0.,1.,0.)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-v.x).atan2(-v.z),v.y.atan2(v.x.hypot(v.z)),feet,state);
    let entry=create_world_entry(&worlds,"QA zumbis do deserto",903,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let got=load_game(&entry.save_path)?;assert_eq!(got.versao,103);assert_eq!(got.world.qa_husk_count(),2);
    assert_eq!(list_worlds(&worlds).len(),1);println!("HUSK_PREPARE_OK mobs=2 basin=1 save=103 reopens=1");
    Ok(())
}
