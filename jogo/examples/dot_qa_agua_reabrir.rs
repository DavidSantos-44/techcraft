use jogo_voxel::{
    block::{fluid_block,fluid_info,FluidKind,AIR,GOLD_BLOCK,STONE,WATER},chunk::{Chunk,ChunkPos},
    fluid::FluidSystem,math::{IVec3,Vec3},save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    streaming::{ChunkStreamer,StreamConfig},survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
const END:IVec3=IVec3::new(47,245,6);
const EAST:ChunkPos=ChunkPos { x:3,z:0 };
fn make(water:bool)->World{
    let mut world=World::new(17);
    world.insert_chunk(Chunk::new(ChunkPos::new(2,0)));
    for x in 43..48 {for z in 4..9 {world.set_block_quiet(IVec3::new(x,244,z),STONE);}}
    world.set_block(IVec3::new(47,244,6),GOLD_BLOCK);
    world.set_block(END,fluid_block(FluidKind::Water,7,false));
    if water {
        world.insert_chunk(Chunk::new(EAST));
        for x in 48..52 {for z in 4..9 {world.set_block_quiet(IVec3::new(x,244,z),STONE);}}
        world.set_block(IVec3::new(48,245,6),WATER);
    }
    world
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_agua_reabrir <pasta-nova>")?);
    if args.next().is_some() {return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let p=Vec3::new(45.1,245.0,6.5);
    let save=PlayerSave::new(p,-std::f32::consts::FRAC_PI_2,-0.52,p,SurvivalState::new());
    for (name,water) in [("QA fronteira seca",false),("QA fronteira com fonte",true)] {
        let entry=create_world_entry(&out.join("mundos"),name,17,GameMode::Survival.name())?;
        let w=make(water);
        save_game(&w,&save,&HashMap::new(),&entry.save_path)?;
        let mut w=load_game(&entry.save_path)?.world;
        let mut stream=ChunkStreamer::new(StreamConfig{radius:2,unload_margin:1,load_budget:1});
        let mut fluid=FluidSystem::new();
        for pos in stream.prime(&mut w,ChunkPos::from_world(p.x as i32,p.z as i32),1) {
            fluid.notify_primed_chunk_border(&w,pos);
        }
        assert!(w.is_resident(IVec3::new(48,245,6)));
        assert_eq!(fluid.pending(),1);
        for _ in 0..60 {fluid.tick(&mut w,0.05);}
        if water {
            assert_eq!(w.get_block(IVec3::new(48,245,6)),WATER);
            assert_eq!(fluid_info(w.get_block(END)).unwrap().1,1);
        }else{
            assert_eq!(w.get_block(END),AIR);
        }
    }
    println!("QA água reabrir: a borda seca removeu o derivado; a fonte legítima ficou e sustentou nível 1.");
    Ok(())
}
