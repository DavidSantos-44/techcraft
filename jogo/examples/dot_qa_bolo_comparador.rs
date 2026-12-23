//! A short visible analog line: seven bites, fourteen to zero.
use jogo_voxel::{block::{AIR,CAKE,STONE,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,FINAL_FRAME,comparator_block,comparator_state,wire_block,wire_power},
    chunk::ChunkPos,math::{IVec3,Vec3},physics::Player,redstone::Redstone,
    endgame::{final_frame_positions,final_portal_cells},item::{ItemRegistry,ItemStack,ITEM_EYE_OF_ENDER},
    save::{save_game,load_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let root=PathBuf::from(args.next().ok_or("use dot_qa_bolo_comparador <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}std::fs::create_dir(&root)?;
    let mut w=World::new(28301);let mut redstone=Redstone::new();
    for x in 4..=25{for z in 4..=25{for y in 149..=156{
        w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});
    }}}
    let cake=IVec3::new(7,150,7);let cmp=IVec3::new(8,150,7);
    w.set_block_quiet(cake,CAKE);w.set_block_quiet(cmp,comparator_block(2,false,0));
    redstone.notify(cake);redstone.notify(cmp);
    for i in 0..14{
        let wire=IVec3::new(9+i,150,7);let lamp=IVec3::new(9+i,150,8);
        w.set_block_quiet(wire,wire_block(0));w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
        redstone.notify(wire);redstone.notify(lamp);
    }
    let center=IVec3::new(8,148,21);
    let frame=IVec3::new(8,150,19);let frame_cmp=IVec3::new(8,150,18);let frame_lamp=IVec3::new(8,150,17);
    for p in final_frame_positions(center){w.set_block_quiet(p,FINAL_FRAME);redstone.notify(p);}
    w.set_block_quiet(frame_cmp,comparator_block(0,false,0));w.set_block_quiet(frame_lamp,REDSTONE_LAMP_OFF);
    redstone.notify(frame_cmp);redstone.notify(frame_lamp);
    for _ in 0..20{redstone.tick(&mut w,0.05);}
    assert_eq!(w.get_block(frame),FINAL_FRAME);assert_eq!(comparator_state(w.get_block(frame_cmp)).unwrap().output,0);
    assert!(final_portal_cells(center).into_iter().all(|p|w.get_block(p)==AIR));
    assert_eq!(comparator_state(w.get_block(cmp)).unwrap().output,14);
    for i in 0..14{assert_eq!(wire_power(w.get_block(IVec3::new(9+i,150,7))),Some((14-i)as u8));}
    let lit=(0..14).filter(|&i|w.get_block(IVec3::new(9+i,150,8))==REDSTONE_LAMP_ON).count();
    assert_eq!(lit,14);
    w.relight_positions(&[ChunkPos::new(0,0),ChunkPos::new(1,0),ChunkPos::new(0,1),ChunkPos::new(1,1)]);
    let feet=Vec3::new(7.88,150.,9.5);let d=Vec3::new(7.88,150.25,7.5)-Player::new(feet).eye();
    let mut state=SurvivalState::new();state.mode=GameMode::Survival;state.hunger=2.;state.saturation=0.;
    state.inventory.slots[1]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_EYE_OF_ENDER,1));
    let entry=create_world_entry(&root.join("mundos"),"QA bolo e comparador",28301,GameMode::Survival.name())?;
    assert_eq!(entry.slug,"qa-bolo-e-comparador");
    save_game(&w,&PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state),&HashMap::new(),&entry.save_path)?;
    let bytes=std::fs::read(&entry.save_path)?;let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.world.get_block(cake),CAKE);
    assert_eq!(comparator_state(loaded.world.get_block(cmp)).unwrap().output,14);
    assert_eq!(loaded.player.as_ref().unwrap().survival.hunger,2.);assert_eq!(loaded.player.as_ref().unwrap().survival.inventory.count_item(ITEM_EYE_OF_ENDER),1);
    assert_eq!(std::fs::read(&entry.save_path)?,bytes);
    println!("GENERAL_CAKE_COMPARATOR_PREPARE_OK bites=7 signal=14 lamps=14 wires=14 hunger=2 frame=0 eye=1 reopened=1 source_unchanged=1");Ok(())
}
