use jogo_voxel::{block::{AIR,STONE,OAK_FENCE},building::place_bed,chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BREAD,ITEM_BED},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},village::{VillagerData,VillageState},villager_farm::{FarmState,PrivateInventory},
    villager_breed::BreedState,village_restock::DayStamp,world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_villager_breed <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=84101;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 1..=14{for z in 1..=14{for y in 140..=146{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for x in 1..=14{for z in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    for z in 2..=13{for x in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    let beds=[IVec3::new(4,141,10),IVec3::new(6,141,10),IVec3::new(11,141,8)];
    for b in beds{assert!(place_bed(&mut w,b,0));}
    let mut rows=Vec::new();let items=ItemRegistry::new();let mut farm=FarmState::default();
    for(i,x)in [5.5,6.5].into_iter().enumerate(){
        let id=91+i as u64;let mut m=Mob::new(MobKind::Villager,Vec3::new(x,141.,5.5),id);m.id=id;
        m.villager=Some(VillagerData::new(None,beds[i],beds[i],beds[i],beds[i]));
        rows.push(m);
        let mut inv=PrivateInventory::default();inv.slots[0]=Some(ItemStack::new(&items,ITEM_BREAD,3));farm.inventories.insert(id,inv);
    }
    w.villager_farm=Some(farm);w.villager_breed=Some(BreedState::default());
    w.restock_clock=DayStamp::new(5,0.25);w.relight_chunk(cp);
    let mut p=SurvivalState::new();p.mode=GameMode::Survival;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_BREAD,6));
    p.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_BED,1));
    let pos=Vec3::new(8.5,141.,13.5);
    let village=VillageState::default();
    let entry=create_world_entry(&out.join("mundos"),"QA reprodução da vila",seed,GameMode::Survival.name())?;
    let furnaces=HashMap::new();let chests=HashMap::new();let timers=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,
        anvils:&anvils,brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&rows}),
        endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,p),&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,84);assert_eq!(back.village_mobs.len(),2);
    assert!(back.village_mobs.iter().all(|m|!m.is_juvenile()));
    let f=back.world.villager_farm.as_ref().unwrap();assert_eq!(f.inventories[&91].count(ITEM_BREAD),3);assert_eq!(f.inventories[&92].count(ITEM_BREAD),3);
    assert!(back.world.villager_breed.is_some());
    println!("VILLAGER_BREED_PREPARE_OK adults=2 beds=3 private_bread=6 player_bread=6 v84=1 reopened=1");
    Ok(())
}
