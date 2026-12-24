// Arena descartável: somente dois cave_spiders preparados; sem spawn natural.
use jogo_voxel::{world::World,block::{AIR,STONE},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    item::{ItemRegistry,ItemStack,ITEM_IRON_SWORD,ITEM_SHIELD,ITEM_MILK_BUCKET},survival::{GameMode,SurvivalState},physics::Player,
    save::{save_game,load_game,PlayerSave},shell::{create_world_entry,list_worlds}};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let dir=PathBuf::from(args.next().ok_or("use dot_qa_cave_spiders <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    std::fs::create_dir(&dir)?;
    let mut world=World::new(903);let worlds=dir.join("mundos");
    for x in 1..=15{for z in 1..=15{world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=157{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    // A vertical test face, away from both spawn positions and player.
    for z in 3..=5{for y in 150..=154{world.set_block_quiet(IVec3::new(7,y,z),STONE);}}
    let a=Mob::new(MobKind::CaveSpider,Vec3::new(5.5,150.,5.5),10401);
    let b=Mob::new(MobKind::CaveSpider,Vec3::new(11.5,150.,11.5),10403);
    assert!(world.set_qa_cave_spiders(&[a,b]));
    let feet=Vec3::new(8.5,150.,8.5);let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    let registry=ItemRegistry::new();state.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM_IRON_SWORD,1));
    state.inventory.slots[1]=Some(ItemStack::new(&registry,ITEM_SHIELD,1));
    state.inventory.slots[2]=Some(ItemStack::new(&registry,ITEM_MILK_BUCKET,1));
    let v=a.pos+Vec3::new(0.,1.,0.)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-v.x).atan2(-v.z),v.y.atan2(v.x.hypot(v.z)),feet,state);
    let entry=create_world_entry(&worlds,"QA aranhas das cavernas",903,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let got=load_game(&entry.save_path)?;assert_eq!(got.versao,104);assert_eq!(got.world.qa_cave_spider_count(),2);
    assert_eq!(list_worlds(&worlds).len(),1);println!("CAVE_SPIDER_PREPARE_OK mobs=2 save=104 reopens=1");
    Ok(())
}
