use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{slab_block,slab_info,AIR,STONE,WOOL},building::try_merge_slab,
    chunk::ChunkPos,generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_STONE_SLAB},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
const SEED:u64=20261215;
const Y:i32=152;
fn p(x:i32,z:i32)->IVec3 { IVec3::new(x,Y+1,z) }
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_mira_laje <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let mut w=World::new(SEED);
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    for cp in chunks {w.insert_chunk(generate_chunk(SEED,cp));}
    for x in 10..22 {for z in 4..14 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for dy in 0..7 {w.set_block_quiet(IVec3::new(x,Y+dy,z),AIR);}
    }}
    for (z,half) in [(7,0),(10,1)] {
        for x in [15,17] {w.set_block_quiet(IVec3::new(x,Y,z),STONE);}
        w.set_block_quiet(p(15,z),slab_block(true,half));
        w.set_block_quiet(p(17,z),WOOL);
    }
    for cp in chunks {w.relight_chunk(cp);}
    let feet=Vec3::new(12.5,Y as f32,7.5);
    let mut view=Player::new(feet);
    view.yaw=-std::f32::consts::FRAC_PI_2;
    let reg=ItemRegistry::new();
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_STONE_SLAB,3));
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Mira na metade vazia da laje",SEED,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,16);
    let mut w=back.world;
    assert_eq!(raycast(&w,view.eye(),view.look_dir(),6.).unwrap().block,p(17,7));
    let from=Vec3::new(12.5,Y as f32+1.25,10.5);
    assert_eq!(raycast(&w,from,Vec3::new(1.,0.,0.),6.).unwrap().block,p(17,10));
    let from=Vec3::new(14.,Y as f32+1.8,7.5);
    let dir=Vec3::new(1.,-0.2,0.).normalized();
    let hit=raycast(&w,from,dir,4.).unwrap();
    assert_eq!(hit.block,p(15,7));
    assert_eq!(hit.normal,IVec3::new(0,1,0));
    assert!(try_merge_slab(&mut w,hit.block,true,hit.normal.y,(from+dir*hit.distance).y.fract()));
    assert_eq!(slab_info(w.get_block(p(15,7))),Some((true,2)));
    assert_eq!(raycast(&w,view.eye(),view.look_dir(),6.).unwrap().block,p(15,7));
    println!("v16 reaberto: mira atravessou ambas as meias-células vazias; acertou topo interno e uniu a laje.");
    Ok(())
}
