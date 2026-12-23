// Arena isolada; nenhum arquivo do jogador, instalador ou recurso redistribuído.
use jogo_voxel::{world::World,block::{AIR,STONE},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    item::{ItemRegistry,ItemStack,ITEM_IRON_SWORD,ITEM_MILK_BUCKET},
    survival::{GameMode,SurvivalState},physics::Player,
    save::{save_game,load_game,PlayerSave},shell::{create_world_entry,list_worlds}};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_bruxa <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    std::fs::create_dir(&dir)?;
    let mut world=World::new(733);let worlds=dir.join("mundos");
    for x in 2..=15{for z in 3..=8{
        world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=154{world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    let pos=Vec3::new(5.5,150.,5.5);let feet=Vec3::new(12.5,150.,5.5);
    let witch=Mob::new(MobKind::Witch,pos,7101);assert!(world.set_qa_witches(&[witch]));
    let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    let r=ItemRegistry::new();state.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_IRON_SWORD,1));
    state.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_MILK_BUCKET,1));
    let v=pos+Vec3::new(0.,1.2,0.)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-v.x).atan2(-v.z),v.y.atan2(v.x.hypot(v.z)),feet,state);
    let entry=create_world_entry(&worlds,"QA bruxa",733,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let got=load_game(&entry.save_path)?;assert_eq!(got.versao,95);assert_eq!(got.world.qa_witch_count(),1);
    assert_eq!(list_worlds(&worlds).len(),1);println!("WITCH_PREPARE_OK witches=1 save=95 reopens=1");
    Ok(())
}
