use std::{collections::{HashMap,HashSet},path::PathBuf};
use jogo_voxel::{
    block::{wire_block,AIR,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,STONE,STONE_PLATE_OFF,STONE_PLATE_ON},
    chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_IRON_PICKAXE,ITEM_PRESSURE_PLATE},
    math::{IVec3,Vec3},physics::Player,pressure_plate::{contacts,StonePlates,RECHECK_TICKS},
    redstone::Redstone,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=152;
const SEED:u64=20261215;
fn p(x:i32,z:i32)->IVec3 {IVec3::new(x,Y,z)}

fn main()->Result<(),Box<dyn std::error::Error>>{
    let dir=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_placa_pressao <pasta-nova>")?);
    std::fs::create_dir(&dir)?;
    let mut w=World::new(SEED);
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    for cp in chunks {w.insert_chunk(generate_chunk(SEED,cp));}
    for x in 11..22 {for z in 4..15 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for dy in 0..7 {w.set_block_quiet(p(x,z)+IVec3::new(0,dy,0),AIR);}
    }}
    let plate=p(15,8);
    let lamp=p(17,8);
    let floor_lamp=IVec3::new(15,Y-1,7);
    w.set_block_quiet(plate,STONE_PLATE_OFF);
    w.set_block_quiet(p(16,8),wire_block(0));
    w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
    w.set_block_quiet(floor_lamp,REDSTONE_LAMP_OFF);
    for cp in chunks {w.relight_chunk(cp);}
    let feet=Vec3::new(15.5,Y as f32,10.6);
    let mut view=Player::new(feet);
    view.pitch=-0.65;
    let reg=ItemRegistry::new();
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_PRESSURE_PLATE,3));
    state.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_IRON_PICKAXE,1));
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&dir.join("mundos"),"QA Placa de pressao de pedra",SEED,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.versao,28);
    let mut w=reopened.world;
    let mut r=Redstone::new();let mut runtime=StonePlates::default();
    assert_eq!((w.get_block(lamp),w.get_block(floor_lamp)),(REDSTONE_LAMP_OFF,REDSTONE_LAMP_OFF));
    let on=Player::new(Vec3::new(15.5,Y as f32,8.5));
    let mut contact=HashSet::new();contacts(&w,on.aabb(),|p|{contact.insert(p);});
    assert_eq!(contact,HashSet::from([plate]));
    assert_eq!(runtime.step(&mut w,&mut r,contact,|_|true,1),vec![plate]);
    r.tick(&mut w,0.05);
    assert_eq!(w.get_block(plate),STONE_PLATE_ON);
    assert_eq!((w.get_block(lamp),w.get_block(floor_lamp)),(REDSTONE_LAMP_ON,REDSTONE_LAMP_ON));
    for _ in 0..RECHECK_TICKS {runtime.step(&mut w,&mut r,HashSet::new(),|_|true,1);r.tick(&mut w,0.05);}
    assert_eq!((w.get_block(lamp),w.get_block(floor_lamp)),(REDSTONE_LAMP_OFF,REDSTONE_LAMP_OFF));
    println!("Mundo v28 reaberto: as duas lâmpadas respondem pelo pó e pelo suporte; ambas apagam ao sair.");
    Ok(())
}
