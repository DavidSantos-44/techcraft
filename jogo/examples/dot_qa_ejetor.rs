use jogo_voxel::{block::{AIR,STONE,CHEST,BUTTON_OFF,LEVER_OFF},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_DROPPER,ITEM_DISPENSER,ITEM_DIAMOND,ITEM_WATER_BUCKET,ITEM_REDSTONE,ITEM_STONE,ITEM_WOODEN_PICKAXE},
    dispenser::{self as d,Kind,State},save::{save_game,load_game,PlayerSave,SAVE_VERSION_DISPENSER},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_ejetor <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let seed=70101;
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=147{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    let horizontal=IVec3::new(4,141,5);
    w.set_block_quiet(horizontal,d::block(State{kind:Kind::Dropper,facing:0,triggered:false}));
    w.set_block_quiet(horizontal+IVec3::new(1,0,0),BUTTON_OFF);
    w.set_block_quiet(horizontal+IVec3::new(0,0,-1),CHEST);
    // O eixo vertical aponta para o baú sobre o ejetor.
    let vertical=IVec3::new(8,141,5);
    w.set_block_quiet(vertical,d::block(State{kind:Kind::Dropper,facing:4,triggered:false}));
    w.set_block_quiet(vertical+IVec3::new(1,0,0),BUTTON_OFF);
    w.set_block_quiet(vertical+IVec3::new(0,1,0),CHEST);
    // Bacia rasa, dispensador voltado para dentro.
    let basin=IVec3::new(11,141,9);
    w.set_block_quiet(basin,d::block(State{kind:Kind::Dispenser,facing:0,triggered:false}));
    w.set_block_quiet(basin+IVec3::new(1,0,0),LEVER_OFF);
    for q in [IVec3::new(10,141,8),IVec3::new(12,141,8),IVec3::new(11,141,7)]{
        w.set_block_quiet(q,STONE);
    }
    w.relight_chunk(cp);
    let p=Vec3::new(7.5,141.,10.5);
    let items=ItemRegistry::new();let mut s=SurvivalState::new();
    for (i,(item,count)) in [(ITEM_DIAMOND,8),(ITEM_WATER_BUCKET,1),(ITEM_DROPPER,2),(ITEM_DISPENSER,2),
        (ITEM_REDSTONE,8),(ITEM_STONE,16),(ITEM_WOODEN_PICKAXE,1)].into_iter().enumerate(){
        s.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let entry=create_world_entry(&out.join("mundos"),"QA ejetor e dispensador",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(p,0.,0.,p,s),&HashMap::new(),&entry.save_path)?;
    let restored=load_game(&entry.save_path)?;
    assert_eq!(restored.versao,SAVE_VERSION_DISPENSER);
    assert_eq!(d::state(restored.world.get_block(horizontal)).unwrap().facing,0);
    assert_eq!(d::state(restored.world.get_block(vertical)).unwrap().facing,4);
    assert_eq!(d::state(restored.world.get_block(basin)).unwrap().kind,Kind::Dispenser);
    println!("DROPPER_PREPARE_OK horizontal=1 vertical=1 bucket=1 reopened=1");
    Ok(())
}
