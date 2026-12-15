use jogo_voxel::{
    block::{AIR,STONE}, chunk::ChunkPos, generation::generate_chunk,
    horse::{HorseFleet,HorseRecord}, item::{ItemRegistry,ItemStack,ITEM_APPLE,ITEM_GOLDEN_APPLE},
    math::{IVec3,Vec3}, save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_cavalo_alimento <pasta-nova>")?);
    if args.next().is_some() {return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=7;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 1..15 {for z in 1..15 {
        w.set_block_quiet(IVec3::new(x,140,z),STONE);
        for y in 141..147 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
        if x==1 || x==14 || z==1 || z==14 {w.set_block_quiet(IVec3::new(x,141,z),STONE);}
    }}
    w.relight_positions(&[cp]);
    let mut horses=HorseFleet::new(seed);
    let injured=HorseRecord{id:1,pos:Vec3::new(8.5,141.0,8.5),yaw:0.0,temper:100,tamed:true,saddled:true,health:10};
    let other=HorseRecord{id:2,pos:Vec3::new(5.5,141.0,5.5),yaw:0.8,temper:100,tamed:true,saddled:false,health:17};
    assert!(horses.restore(&[injured,other]));
    assert!(w.set_horse_records(horses.records()));
    let r=ItemRegistry::new();
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_APPLE,8));
    s.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_GOLDEN_APPLE,1));
    let p=Vec3::new(8.5,141.0,10.4);
    let player=PlayerSave::new(p,0.0,-0.20,p,s);
    let e=create_world_entry(&out.join("mundos"),"QA cavalo e alimento",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&e.save_path)?;
    let mut back=load_game(&e.save_path)?.world;
    assert!(horses.restore(&back.take_horse_records()));
    let mut eaten=0;
    for _ in 0..8 { if horses.feed(1,ITEM_APPLE) { eaten+=1; } }
    let healed=horses.records()[0].health;
    assert!((1..8).contains(&eaten) && healed>injured.health);
    assert!(!horses.feed(1,ITEM_GOLDEN_APPLE));
    let mut moved=0;
    let mut active_pose=false;
    for _ in 0..120 {
        moved+=horses.wander_near(&back,p,0.125);
        active_pose |= horses.visual_stride(1).1 > 0.0;
    }
    assert!(moved>0 && active_pose);
    assert!(horses.records().iter().all(|h|(2.0..14.0).contains(&h.pos.x) && (2.0..14.0).contains(&h.pos.z)));
    println!("QA cavalo e alimento: vida 10→{healed} com {eaten} maças e preservou dourada sem efeito; {moved} passos no cercado.");
    Ok(())
}
