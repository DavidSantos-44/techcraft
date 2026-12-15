use jogo_voxel::{
    block::{AIR,CAMPFIRE_LIT,CAMPFIRE_UNLIT,STONE}, campfire::{set_lit,Campfires},
    chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_COOKED_BEEF,ITEM_FLINT_AND_STEEL,ITEM_RAW_BEEF,ITEM_WOODEN_SHOVEL},
    math::{IVec3,Vec3}, save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_fogueira <pasta-nova>")?);
    if args.next().is_some() {return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    for x in 4..14 {for z in 4..14 {
        w.set_block_quiet(IVec3::new(x,140,z),STONE);
        for y in 141..=148 { w.set_block_quiet(IVec3::new(x,y,z),AIR); }
    }}
    let fire=IVec3::new(7,141,8);
    w.set_block_quiet(fire,CAMPFIRE_LIT);
    w.set_block_quiet(IVec3::new(11,141,8),CAMPFIRE_LIT);
    w.relight_positions(&[chunk]);
    let r=ItemRegistry::new();
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_RAW_BEEF,9));
    s.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_WOODEN_SHOVEL,1));
    s.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_FLINT_AND_STEEL,1));
    let pos=Vec3::new(7.5,141.0,10.3);
    let player=PlayerSave::new(pos,0.0,-0.60,pos,s);
    let entry=create_world_entry(&out.join("mundos"),"QA fogueira de Survival",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;
    let mut back=loaded.world;
    let mut inv=loaded.player.ok_or("sem jogador")?.survival.inventory;
    let mut fires=Campfires::default();
    for i in 0..4 {assert_eq!(fires.insert(&back,fire,&mut inv,GameMode::Survival,&r),Some(i));}
    assert!(fires.insert(&back,fire,&mut inv,GameMode::Survival,&r).is_none());
    assert_eq!(inv.count_item(ITEM_RAW_BEEF),5);
    for _ in 0..100 {assert!(fires.tick(&back,0.05,&r).is_empty());}
    assert!(set_lit(&mut back,fire,false));
    assert_eq!(back.get_block(fire),CAMPFIRE_UNLIT);
    for _ in 0..20 {assert!(fires.tick(&back,0.05,&r).is_empty());}
    assert!(fires.slots_at(fire).unwrap().iter().flatten().all(|s|s.elapsed==60));
    assert!(back.set_campfire_records(&fires.records().collect::<Vec<_>>(),&r));
    let checkpoint=out.join("fogueira-qa.sav");
    save_game(&back,&player,&HashMap::new(),&checkpoint)?;
    back=load_game(&checkpoint)?.world;
    let rows=back.take_campfire_records();
    assert!(fires.restore(&rows,&r));
    assert!(set_lit(&mut back,fire,true));
    for _ in 0..539 {assert!(fires.tick(&back,0.05,&r).is_empty());}
    let ready=fires.tick(&back,0.05,&r);
    assert_eq!(ready.len(),4);
    assert!(ready.iter().all(|drop| drop.stack.item==ITEM_COOKED_BEEF&&drop.stack.count==1));
    assert!(fires.tick(&back,0.05,&r).is_empty());
    assert!(fires.take_contents(fire).is_empty());
    println!("QA fogueira: 4/4 preparos simultâneos; 5ª tentativa não consumiu; apagada recuou 100→60; reabriu e entregou 4 porções uma vez.");
    Ok(())
}
