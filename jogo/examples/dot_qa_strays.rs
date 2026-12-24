// Arena descartável V106; sem spawn automático nem pacote.
use jogo_voxel::{world::World,block::{AIR,STONE},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    item::{ItemRegistry,ItemStack,ITEM_BOW,ITEM_ARROW},survival::{GameMode,SurvivalState},physics::Player,
    save::{save_game,load_game,PlayerSave},shell::{create_world_entry,list_worlds},tipped_arrow};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_strays <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    std::fs::create_dir(&dir)?;
    let mut world=World::new(906);let worlds=dir.join("mundos");
    for x in 1..=15{for z in 1..=15{world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=157{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let stray=Mob::new(MobKind::Stray,Vec3::new(11.5,150.,5.5),10601);
    assert!(world.set_qa_strays(&[stray]));
    let feet=Vec3::new(5.5,150.,5.5);let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    let registry=ItemRegistry::new();state.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM_BOW,1));
    state.inventory.slots[1]=Some(ItemStack::new(&registry,tipped_arrow::item_for_key("slowness").unwrap(),8));
    state.inventory.slots[2]=Some(ItemStack::new(&registry,tipped_arrow::item_for_key("poison").unwrap(),8));
    state.inventory.slots[3]=Some(ItemStack::new(&registry,ITEM_ARROW,8));
    let v=stray.pos+Vec3::new(0.,1.,0.)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-v.x).atan2(-v.z),v.y.atan2(v.x.hypot(v.z)),feet,state);
    let entry=create_world_entry(&worlds,"QA flechas com efeitos e esqueleto errante",906,GameMode::Survival.name())?;
    // Shell slugs are limited to 40 characters, including accents normalized.
    assert_eq!(entry.slug,"qa-flechas-com-efeitos-e-esqueleto-erran");
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let got=load_game(&entry.save_path)?;assert_eq!(got.versao,106);assert_eq!(got.world.qa_stray_count(),1);
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.slots[1].unwrap().item,tipped_arrow::item_for_key("slowness").unwrap());
    assert_eq!(list_worlds(&worlds).len(),1);println!("TIPPED_PREPARE_OK stray=1 tipped=16 save=106 reopens=1");
    Ok(())
}
