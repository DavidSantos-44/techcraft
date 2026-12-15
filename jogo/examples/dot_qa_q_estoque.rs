use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{AIR,CHEST,STONE},chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_LOG,ITEM_STONE,ITEM_WHEAT},math::{IVec3,Vec3},physics::Player,
    raycast::raycast,save::{load_game,save_game_extras,PlayerSave,SaveExtras},
    shell::create_world_entry,storage::ChestState,survival::{GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_q_estoque <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    let floor=(5..=11).flat_map(|x|(5..=11).map(move |z|(x,z)))
        .map(|(x,z)|w.surface_height(x,z)).max().unwrap()+3;
    for x in 5..=11 {for z in 5..=11 {for y in floor..=floor+4 {
        w.set_block_quiet(IVec3::new(x,y,z),if y==floor {STONE}else{AIR});
    }}}

    let chest=IVec3::new(8,floor+1,7);
    w.set_block(chest,CHEST);
    w.relight_positions(&[chunk]);
    let r=ItemRegistry::new();
    let mut stock=ChestState::new();
    stock.slots[0]=Some(ItemStack::new(&r,ITEM_WHEAT,6));
    let chests=HashMap::from([(chest,stock)]);
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_LOG,5));
    s.inventory.slots[10]=Some(ItemStack::new(&r,ITEM_STONE,4));
    let start=Vec3::new(8.5,(floor+1) as f32,9.6);
    let pitch=-0.48;
    let furnaces=HashMap::new();
    let buttons=HashMap::new();
    let enchanting=HashMap::new();
    let anvils=HashMap::new();
    let extra=SaveExtras {
        furnaces:&furnaces,chests:&chests,button_timers:&buttons,
        enchanting:&enchanting,anvils:&anvils,tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    let entry=create_world_entry(&out.join("mundos"),"QA Q no inventário e baú",seed,GameMode::Survival.name())?;
    save_game_extras(&w,&PlayerSave::new(start,0.,pitch,start,s),&extra,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let p=back.player.unwrap();
    let mut body=Player::new(p.pos);
    body.pitch=p.pitch;
    assert_eq!(raycast(&back.world,body.eye(),body.look_dir(),6.).unwrap().block,chest);
    assert_eq!(p.survival.mode,GameMode::Survival);
    assert_eq!(p.survival.inventory.slots[0].unwrap().count,5);
    assert_eq!(p.survival.inventory.slots[10].unwrap().count,4);
    assert_eq!(back.chests[&chest].slots[0].unwrap().count,6);
    println!("Save reaberto já mirando o baú, com 5 troncos selecionados, 4 pedras no inventário e 6 trigos no baú.");
    Ok(())
}
