use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{AIR,GRAVEL,SAND,STONE,TORCH},chunk::ChunkPos,
    falling_blocks::FallingRuntime,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_IRON_PICKAXE},math::{IVec3,Vec3},physics::Player,raycast::raycast,
    save::{load_game,save_game,save_version_of,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
const Y:i32=151;
fn p(x:i32,y:i32,z:i32)->IVec3 {IVec3::new(x,y,z)}
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_gravidade <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 4..13 {for z in 4..13 {
        w.set_block_quiet(p(x,Y,z),STONE);
        for y in Y+1..Y+12 {w.set_block_quiet(p(x,y,z),AIR);}
    }}
    for (x,block) in [(8,SAND),(10,GRAVEL)] {
        let panel=p(x,Y+6,7);
        w.set_block_quiet(panel,STONE);
        for y in Y+7..Y+10 {w.set_block_quiet(p(x,y,7),block);}
    }
    w.set_block_quiet(p(10,Y+1,7),TORCH);
    w.relight_chunk(cp);
    let feet=Vec3::new(8.5,(Y+1) as f32,10.25);
    let mut view=Player::new(feet);
    view.pitch=0.96;
    let mut survival=SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_IRON_PICKAXE,1));
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,survival);
    let entry=create_world_entry(&out.join("mundos"),"QA Gravidade de areia e cascalho",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let mut demo=load_game(&entry.save_path)?.world;
    let hit=raycast(&demo,view.eye(),view.look_dir(),7.).ok_or("mira da QA não acerta apoio")?;
    assert_eq!(hit.block,p(8,Y+6,7));
    let mut r=FallingRuntime::default();
    demo.set_block(hit.block,AIR);
    r.notice(&demo,hit.block,true);
    let s=p(10,Y+6,7);
    demo.set_block(s,AIR);
    r.notice(&demo,s,true);
    for _ in 0..12 {let _=r.advance(&mut demo,0.05,|_|true);}
    assert!(!r.active().is_empty());
    assert!(demo.set_falling_records(&r.saved_records(&demo).unwrap()));
    let temporary=out.join("em-voo-prova.dvxl");
    save_game(&demo,&player,&HashMap::new(),&temporary)?;
    assert_eq!(save_version_of(&std::fs::read(&temporary)?),Some(24));
    let mut demo=load_game(&temporary)?.world;
    let mut r=FallingRuntime::restore(&demo.take_falling_records()).unwrap();
    let mut drops=Vec::new();
    for _ in 0..120 {drops.extend(r.advance(&mut demo,0.05,|_|true).drops);}
    for y in Y+1..Y+4 {assert_eq!(demo.get_block(p(8,y,7)),SAND);}
    assert_eq!(demo.get_block(p(10,Y+1,7)),TORCH);
    assert_eq!(drops.len(),3);
    assert!(drops.iter().all(|d|d.block==GRAVEL));
    assert!(r.saved_records(&demo).unwrap().is_empty());
    std::fs::remove_file(temporary)?;
    println!("QA Gravidade: mira no apoio da areia; 3 areias assentam, tocha devolve 3 cascalhos, voo salvo e reaberto v24, nenhuma queda residual.");
    Ok(())
}
