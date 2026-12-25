//! Disposable ordinary-world test room. No signed QA mode or external assets.
use jogo_voxel::{
    block::{AIR,STONE,FURNACE,HOPPER,LEVER_OFF,oriented_hopper},
    chunk::{Chunk,ChunkPos},
    common_hopper::HopperFacing,
    item::{ItemRegistry,ItemStack,ITEM_HOPPER,ITEM_SEEDS,ITEM_RAW_IRON,ITEM_COAL,ITEM_LEVER,ITEM_IRON_PICKAXE,ITEM_STONE,ITEM_CHEST},
    math::{IVec3,Vec3},save::{self,PlayerSave,SaveExtras},shell::create_world_entry,
    storage::{ChestState,ChestPose,ChestHalf,ChestFacing,chest_block},
    survival::{GameMode,SurvivalState},tech::TechState,world::World,
};
use std::{collections::HashMap,io::Write,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=PathBuf::from(std::env::args_os().nth(1).ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||std::env::args_os().count()!=2{return Err("raiz nova absoluta".into());}
    std::fs::create_dir(&root)?;
    let mut w=World::new(73);let items=ItemRegistry::new();
    for x in 0..2{for z in 0..2{w.insert_chunk(Chunk::new(ChunkPos::new(x,z)));}}
    for x in 1..=28{for z in 2..=15{for y in 147..=155{
        w.set_block_quiet(IVec3::new(x,y,z),if y==147||y==149{STONE}else{AIR});
    }}}
    let mut chests=HashMap::new();let mut tech=TechState::new();
    let single=chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Single});
    // A: install a side hopper between a top source, side double and lower decoy.
    let a=IVec3::new(6,151,8);let source=a+IVec3::new(0,1,0);let decoy=a+IVec3::new(0,-1,0);let left=a+IVec3::new(1,0,0);let right=left+IVec3::new(0,0,1);
    for at in [source,decoy]{w.set_block_quiet(at,single);chests.insert(at,ChestState::new());}
    w.set_block_quiet(left,chest_block(ChestPose{facing:ChestFacing::East,half:ChestHalf::Left}));
    w.set_block_quiet(right,chest_block(ChestPose{facing:ChestFacing::East,half:ChestHalf::Right}));
    chests.insert(left,ChestState::new());chests.insert(right,ChestState::new());
    chests.get_mut(&source).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,8));
    // B: ordinary standalone five-slot hopper; lever next to it.
    let b=IVec3::new(12,150,8);w.set_block_quiet(b,HOPPER);w.set_block_quiet(b+IVec3::new(1,0,0),LEVER_OFF);
    tech.ensure_kinetic(b);assert!(tech.kinetic.nodes.get_mut(&b).unwrap().claim_common_hopper(&items));
    // C: ordinary furnace with upper input, side fuel and lower output.
    let f=IVec3::new(21,151,8);w.set_block_quiet(f,FURNACE);
    let top=f+IVec3::new(0,1,0);let side=f+IVec3::new(-1,0,0);let bottom=f+IVec3::new(0,-1,0);
    for (p,face) in [(top,HopperFacing::Down),(side,HopperFacing::East),(bottom,HopperFacing::Down)]{
        w.set_block_quiet(p,oriented_hopper(face));tech.ensure_kinetic(p);assert!(tech.kinetic.nodes.get_mut(&p).unwrap().claim_common_hopper(&items));
    }
    for p in [top+IVec3::new(0,1,0),side+IVec3::new(0,1,0),bottom+IVec3::new(0,-1,0)]{
        w.set_block_quiet(p,single);chests.insert(p,ChestState::new());
    }
    for x in 0..2{for z in 0..2{w.relight_chunk(ChunkPos::new(x,z));}}
    let feet=Vec3::new(4.5,150.,4.5);let mut sv=SurvivalState::new();sv.mode=GameMode::Survival;
    for (i,(id,n)) in [(ITEM_HOPPER,8),(ITEM_SEEDS,32),(ITEM_RAW_IRON,3),(ITEM_COAL,6),(ITEM_LEVER,2),(ITEM_IRON_PICKAXE,1),(ITEM_STONE,32),(ITEM_CHEST,4)].into_iter().enumerate(){
        sv.inventory.slots[i]=Some(ItemStack::new(&items,id,n));
    }
    let player=PlayerSave::new(feet,0.,0.,feet,sv);
    let (furnaces,timers,enchant,anvils)=(Default::default(),Default::default(),Default::default(),Default::default());
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchant,anvils:&anvils,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let entry=create_world_entry(&root.join("mundos"),"Teste funis nativos",73,GameMode::Survival.name())?;
    let bytes=save::game_to_bytes_dimensions(73,&w,Some(&player),&extras,&[]);
    let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path)?;out.write_all(&bytes)?;out.sync_all()?;
    let loaded=save::load_game(&entry.save_path)?;
    assert_eq!(loaded.world.get_block(a),AIR);assert_eq!(loaded.world.get_block(side),oriented_hopper(HopperFacing::East));
    assert_eq!(loaded.chests[&source].slots[0].unwrap().count,8);
    assert_eq!(loaded.tech.kinetic.nodes.len(),4);assert!(loaded.tech.kinetic.nodes.values().all(|n|n.common_hopper_slots()==Some([None;5])));
    println!("GENERAL51_HOPPER_STAGE_OK seed=73 ordinary=1 stations=3 native_hoppers=4 user_placement=1 assets=0 reopen=1");
    Ok(())
}
