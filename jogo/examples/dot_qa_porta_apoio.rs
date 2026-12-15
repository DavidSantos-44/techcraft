use std::{collections::HashMap, path::PathBuf};
use jogo_voxel::{
    block::{door_info,AIR,STONE,STONE_SLAB_BOTTOM,STONE_SLAB_TOP,STONE_SLAB_DOUBLE},
    building::{place_door,prune_door_at_support},
    chunk::ChunkPos, generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_IRON_PICKAXE,ITEM_WOODEN_DOOR},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=152;
const SEED:u64=20261215;
fn p(x:i32)->IVec3 { IVec3::new(x,Y,7) }
const UP:IVec3=IVec3::new(0,1,0);

fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_porta_apoio <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(SEED);
    w.insert_chunk(generate_chunk(SEED,cp));
    for x in 3..14 { for z in 3..14 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for y in Y..Y+7 { w.set_block_quiet(IVec3::new(x,y,z),AIR); }
    }}
    w.set_block_quiet(p(5),STONE_SLAB_BOTTOM);
    w.set_block_quiet(p(7),STONE_SLAB_DOUBLE);
    w.set_block_quiet(p(9),STONE_SLAB_TOP);
    assert!(place_door(&mut w,p(7)+UP,0));
    w.relight_chunk(cp);
    let feet=Vec3::new(7.5,Y as f32,9.9);
    let mut view=Player::new(feet);
    view.pitch=-0.37;
    let items=ItemRegistry::new();
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_WOODEN_DOOR,3));
    state.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_IRON_PICKAXE,1));
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Apoio de porta",SEED,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    assert_eq!(raycast(&back.world,view.eye(),view.look_dir(),5.).unwrap().block,p(7));
    assert!(door_info(back.world.get_block(p(7)+UP)).is_some());
    assert!(!place_door(&mut back.world,p(5)+UP,0));
    assert!(place_door(&mut back.world,p(9)+UP,0));
    back.world.set_block(p(7),AIR);
    let loss=prune_door_at_support(&mut back.world,p(7)).unwrap();
    assert_eq!((loss.lower,loss.upper),(p(7)+UP,Some(p(7)+UP+UP)));
    assert!(prune_door_at_support(&mut back.world,p(7)).is_none());
    assert!(door_info(back.world.get_block(p(9)+UP)).is_some());
    println!("Reabriu com mira no piso central; sem porta na laje inferior, aceita laje invertida, as duas metades centrais caem juntas uma vez.");
    Ok(())
}
