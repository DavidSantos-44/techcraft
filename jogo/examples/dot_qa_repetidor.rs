//! Maquete descartável de redstone; sem abrir mundos pessoais.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{repeater_block,repeater_state,wire_block,AIR,CRAFTING_TABLE,LEVER_OFF,
        REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,STONE},
    chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_REPEATER,ITEM_REDSTONE_TORCH,ITEM_REDSTONE,ITEM_STONE},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,redstone::{Redstone,repeater_locked},
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=152;
fn at(x:i32,z:i32)->IVec3 { IVec3::new(x,Y,z) }
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_repetidor <pasta-nova>")?);
    if args.next().is_some(){return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 3..14 {for z in 4..14 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for y in Y..Y+7 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    let (input,rep,lamp,lock,lock_input)=(at(6,9),at(8,9),at(9,9),at(8,8),at(8,7));
    w.set_block_quiet(input,LEVER_OFF);
    w.set_block_quiet(at(7,9),wire_block(0));
    w.set_block_quiet(rep,repeater_block(2,4,false));
    w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
    w.set_block_quiet(lock,repeater_block(1,1,false));
    w.set_block_quiet(lock_input,LEVER_OFF);
    w.set_block_quiet(at(10,11),CRAFTING_TABLE);
    w.relight_chunk(cp);
    let items=ItemRegistry::new();
    let mut state=SurvivalState::new();
    for (i,item,count) in [(0,ITEM_REPEATER,1),(1,ITEM_REDSTONE_TORCH,2),(2,ITEM_REDSTONE,1),(3,ITEM_STONE,3)] {
        state.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let feet=Vec3::new(8.5,Y as f32,11.6);
    let mut camera=Player::new(feet);
    camera.pitch=-0.62;
    let player=PlayerSave::new(feet,camera.yaw,camera.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Repetidor de redstone",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.player.as_ref(),Some(&player));
    let mut a=back.world;
    assert_eq!(raycast(&a,camera.eye(),camera.look_dir(),5.).unwrap().block,rep);
    let mut rs=Redstone::new();
    let step=|rs:&mut Redstone,w:&mut World,n| {for _ in 0..n {rs.tick(w,0.05);}};
    rs.toggle_lever(&mut a,input);rs.tick(&mut a,0.);
    step(&mut rs,&mut a,7);
    assert_eq!(a.get_block(lamp),REDSTONE_LAMP_OFF);
    step(&mut rs,&mut a,1);
    assert_eq!(a.get_block(lamp),REDSTONE_LAMP_ON);
    rs.toggle_lever(&mut a,lock_input);rs.tick(&mut a,0.);
    step(&mut rs,&mut a,2);
    assert!(repeater_locked(&a,rep));
    rs.toggle_lever(&mut a,input);rs.tick(&mut a,0.);
    step(&mut rs,&mut a,8);
    assert_eq!(a.get_block(lamp),REDSTONE_LAMP_ON);
    rs.toggle_lever(&mut a,lock_input);rs.tick(&mut a,0.);
    step(&mut rs,&mut a,2);
    assert!(!repeater_locked(&a,rep));
    step(&mut rs,&mut a,8);
    assert_eq!(a.get_block(lamp),REDSTONE_LAMP_OFF);
    assert!(rs.cycle_repeater(&mut a,rep));
    assert_eq!(repeater_state(a.get_block(rep)).unwrap().delay,1);
    println!("QA Repetidor de redstone: mira no repetidor; 8 game ticks pro acendimento; trava mantém lâmpada, ao destravar apaga; direito muda 4→1.");
    Ok(())
}
