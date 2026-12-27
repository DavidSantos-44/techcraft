//! Disposable ordinary-world visual check for actual recovery compass.
//! The supplied shards are test materials, not a demonstration of loot rates.
use jogo_voxel::{
    block::{AIR,STONE,LAVA,CRAFTING_TABLE},
    chunk::ChunkPos,generation::{find_dry_spawn,terrain_height},
    item::{ItemRegistry,ItemStack,ITEM_COMPASS},math::{IVec3,Vec3},
    native_world_clock::{self,Clock},recovery_native as recovery,
    save::{self,PlayerSave,SaveExtras},shell::create_world_entry,
    storage::{ChestState,ChestPose,ChestFacing,ChestHalf,chest_block},
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::{HashMap,BTreeSet},io::Write,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=PathBuf::from(std::env::args_os().nth(1).ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||std::env::args_os().count()!=2{return Err("raiz nova absoluta".into());}
    std::fs::create_dir(&root)?;
    let seed=199;let(x,_,z)=find_dry_spawn(seed).ok_or("spawn")?;
    let mut w=World::new(seed);w.generate_area(ChunkPos::from_world(x,z),2);
    let mut high=0;for dx in -8..=8{for dz in -5..=5{high=high.max(terrain_height(seed,x+dx,z+dz));}}
    let floor=high+2;
    let at=|dx,y,dz|IVec3::new(x+dx,floor+y,z+dz);
    let mut touched=BTreeSet::new();
    for dx in -8..=8{for dz in -5..=5{
        let p=at(dx,0,dz);touched.insert(ChunkPos::from_world(p.x,p.z));
        for y in -1..=5{w.set_block_quiet(at(dx,y,dz),if y<=0{STONE}else{AIR});}
    }}
    // Low basin east of the chest; lava below the surrounding floor.
    for dx in 5..=7{for dz in -1..=1{w.set_block_quiet(at(dx,0,dz),LAVA);}}
    let chest_at=at(-2,1,-2);let craft_at=at(0,1,-2);
    w.set_block_quiet(chest_at,chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Single}));
    w.set_block_quiet(craft_at,CRAFTING_TABLE);
    for p in touched{w.relight_chunk(p);}
    assert!(native_world_clock::prepare_ordinary_preview(&mut w,Clock::fresh()));
    let items=ItemRegistry::new();
    let mut chest=ChestState::new();
    chest.slots[0]=Some(ItemStack::new(&items,recovery::COMPASS,1));
    chest.slots[1]=Some(ItemStack::new(&items,recovery::ECHO,8));
    chest.slots[2]=Some(ItemStack::new(&items,ITEM_COMPASS,1));
    let mut chests=HashMap::new();chests.insert(chest_at,chest);
    let (furnaces,timers,enchant,anvils)=(Default::default(),Default::default(),Default::default(),Default::default());
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchant,anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let mut sv=SurvivalState::new();sv.mode=GameMode::Survival;
    let feet=Vec3::new(x as f32+0.5,(floor+1)as f32,z as f32+2.5);
    let entry=create_world_entry(&root.join("mundos"),"Bussola de recuperacao",seed,GameMode::Survival.name())?;
    let player=PlayerSave::new(feet,0.,0.,feet,sv);
    let raw=save::game_to_bytes_extras(&w,Some(&player),&extras);
    assert!(!raw.windows(4).any(|b|b==b"RCD1"));
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path)?;
    f.write_all(&raw)?;f.sync_all()?;
    let loaded=save::load_game(&entry.save_path)?;
    assert_eq!(loaded.world.get_block(at(6,0,0)),LAVA);
    assert_eq!(loaded.world.get_block(craft_at),CRAFTING_TABLE);
    assert_eq!(loaded.chests[&chest_at].slots[0].unwrap().item,recovery::COMPASS);
    assert_eq!(loaded.chests[&chest_at].slots[1].unwrap().count,8);
    assert!(loaded.player.unwrap().survival.last_death.is_none());
    std::fs::write(root.join("COORDENADAS.txt"),format!("Bau: x={} z={}\nBancada: x={} z={}\nLava: x={} z={}\n",chest_at.x,chest_at.z,craft_at.x,craft_at.z,x+6,z))?;
    println!("GENERAL55_STAGE_OK ordinary=1 native_chest=1 predeath=1 lava=1 craft=1 save_reopen=1");
    Ok(())
}
