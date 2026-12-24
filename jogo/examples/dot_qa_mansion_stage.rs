//! Disposable normal-generator mansion scene for one consolidated QA package.
//! No asset embedding, no structure overrides, no personal saves.
use jogo_voxel::{
    block::AIR,chunk::ChunkPos,item::*,mansao::{mansion_plan,MansionPlan},
    math::{IVec3,Vec3},save::{self,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn rotate(plan:&MansionPlan,dx:i32,dy:i32,dz:i32)->IVec3{
    let (rx,rz)=match plan.facing{0=>(dx,dz),1=>(-dx,-dz),2=>(-dz,dx),_=>(dz,-dx)};
    IVec3::new(plan.center.x+rx,plan.center.y+dy,plan.center.z+rz)
}
fn prepare(dir:PathBuf)->Result<(),Box<dyn std::error::Error>>{
    // Require a brand new root; no reuse or overwrite of another world.
    std::fs::create_dir(&dir)?;
    let seed=42;let mut plan=None;
    'search:for rz in -10..=10{for rx in -10..=10{if let Some(p)=mansion_plan(seed,(rx,rz)){plan=Some(p);break 'search;}}}
    let plan=plan.ok_or("seed QA sem mansão")?;
    let cp=ChunkPos::from_world(plan.center.x,plan.center.z);
    let mut world=World::new(seed);
    for dz in -3..=3{for dx in -3..=3{world.ensure_chunk(cp.offset(dx,dz)).edited=true;}}
    let spawn=(-13..=-10).map(|z|rotate(&plan,0,1,z)).find(|&p|world.get_block(p)==AIR&&world.get_block(IVec3::new(p.x,p.y+1,p.z))==AIR&&world.is_solid(IVec3::new(p.x,p.y-1,p.z))).ok_or("entrada nativa sem espaço livre")?;
    let feet=Vec3::new(spawn.x as f32+0.5,spawn.y as f32,spawn.z as f32+0.5);
    let yaw=match plan.facing{0=>std::f32::consts::PI,1=>0.,2=>std::f32::consts::FRAC_PI_2,_=>-std::f32::consts::FRAC_PI_2};
    let items=ItemRegistry::new();let mut survival=SurvivalState::new();
    survival.mode=GameMode::Survival;
    for (i,(id,count)) in [(ITEM_DIAMOND_SWORD,1),(ITEM_TORCH,32),(ITEM_COOKED_BEEF,32),(ITEM_BOW,1),(ITEM_ARROW,64)].into_iter().enumerate(){survival.inventory.slots[i]=Some(ItemStack::new(&items,id,count));}
    for (i,id) in [ITEM_DIAMOND_HELMET,ITEM_DIAMOND_CHESTPLATE,ITEM_DIAMOND_LEGGINGS,ITEM_DIAMOND_BOOTS].into_iter().enumerate(){survival.armor[i]=Some(ItemStack::new(&items,id,1));}
    survival.set_offhand(Some(ItemStack::new(&items,ITEM_SHIELD,1)),&items).map_err(|_|"escudo inválido")?;
    let player=PlayerSave::new(feet,yaw,0.,feet,survival);
    let entry=create_world_entry(&dir.join("mundos"),"QA Mansao Nativa",seed,GameMode::Survival.name())?;
    save::save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let loaded=save::load_game(&entry.save_path)?;
    assert_eq!(loaded.world.chunk_positions().len(),49);
    for dz in -3..=3{for dx in -3..=3{let p=cp.offset(dx,dz);assert_eq!(loaded.world.chunk(p).unwrap().blocks(),world.chunk(p).unwrap().blocks());}}
    assert_eq!(loaded.player.as_ref().unwrap().pos,feet);
    assert_eq!(loaded.player.as_ref().unwrap().survival.inventory,player.survival.inventory);
    assert_eq!(loaded.player.as_ref().unwrap().survival.armor,player.survival.armor);
    assert_eq!(loaded.player.as_ref().unwrap().survival.offhand(),player.survival.offhand());
    assert_eq!(loaded.world.get_block(spawn),AIR);
    assert_eq!(plan.evokers.len()+plan.vindicators.len(),10);
    println!("MANSION_NATIVE_STAGE_OK seed=42 chunks=49 blocks_exact=1 residents=10 fresh_loot=1 spawn={:?} slug={}",feet,entry.slug);
    Ok(())
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let root=PathBuf::from(args.next().ok_or("informe pasta nova descartável")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    // The native save envelope is exercised on a bounded worker stack in debug builds.
    std::thread::Builder::new().name("mansion-qa-preparer".into()).stack_size(8*1024*1024).spawn(move||prepare(root).map_err(|e|e.to_string()))?.join().map_err(|_|"preparador interrompido")??;
    Ok(())
}
