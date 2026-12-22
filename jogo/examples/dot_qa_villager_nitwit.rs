use jogo_voxel::{block::{AIR,STONE,OAK_FENCE,COMPOSTER},building::place_bed,chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_WHEAT},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},village::{VillagerData,VillageState},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_villager_nitwit <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=89101;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 1..=14{for z in 1..=14{for y in 140..=146{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for x in 1..=14{for z in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    for z in 2..=13{for x in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    let beds=[IVec3::new(4,141,10),IVec3::new(6,141,10)];
    for b in beds{assert!(place_bed(&mut w,b,0));}
    w.set_block_quiet(IVec3::new(5,141,5),COMPOSTER);
    let mut rows=Vec::new();let items=ItemRegistry::new();
    for(i,x)in [5.5,7.5].into_iter().enumerate(){
        let id=91+i as u64;let mut m=Mob::new(MobKind::Villager,Vec3::new(x,141.,6.5),id);m.id=id;
        m.villager=Some(if i==0{VillagerData::qa_nitwit(beds[i],beds[i],beds[i])}
            else{VillagerData::new(None,beds[i],beds[i],beds[i],beds[i])});rows.push(m);
    }
    w.relight_chunk(cp);let mut p=SurvivalState::new();p.mode=GameMode::Survival;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_WHEAT,64));
    let pos=Vec3::new(8.5,141.,13.5);let village=VillageState::default();
    let entry=create_world_entry(&out.join("mundos"),"QA aldeão nitwit",seed,GameMode::Survival.name())?;
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
        brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&rows}),endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,p),&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,89);assert_eq!(back.village_mobs.len(),2);
    assert_eq!(back.village_mobs.iter().filter(|m|m.villager.unwrap().nitwit).count(),1);
    println!("VILLAGER_NITWIT_PREPARE_OK villagers=2 nitwit=1 beds=2 workstation=1 v89=1 reopened=1");
    Ok(())
}
