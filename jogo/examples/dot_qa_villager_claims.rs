#[path="support/legacy_pot_claim.rs"]
mod legacy_pot_claim;
use jogo_voxel::{block::{AIR,STONE,COMPOSTER,OAK_FENCE},building::place_bed,chunk::ChunkPos,
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_COMPOSTER,ITEM_BED,ITEM_WHEAT},
    math::{IVec3,Vec3},mobs::{Mob,MobKind},save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},village::{VillagerData,Profession,VillageState,trade_offers},
    village_claims::{bed_head,Probe},village_restock::DayStamp,world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_villager_claims <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=7401;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);let generated=generate_chunk(seed,cp);let generated_clay=legacy_pot_claim::clay_cells(&generated);w.insert_chunk(generated);
    for x in 1..=14{for z in 1..=14{for y in 140..=146{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for x in 1..=14{for z in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    for z in 2..=13{for x in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    let work=IVec3::new(8,141,5);let bed=IVec3::new(8,141,10);
    w.set_block_quiet(work,COMPOSTER);assert!(place_bed(&mut w,bed,0));
    let Probe::Valid(head)=bed_head(&w,bed)else{return Err("cama ausente".into());};
    let mut mobs=Vec::new();
    for (id,x,xp,b) in [(91,6.5,6,bed),(92,10.5,2,head)]{
        let mut m=Mob::new(MobKind::Villager,Vec3::new(x,141.,7.5),id);m.id=id;
        let mut d=VillagerData::new(Some(Profession::Farmer),b,b,work,b);
        d.xp=xp;d.uses[0]=trade_offers(Profession::Farmer)[0].max_uses;d.restock_timer=0.;
        m.villager=Some(d);mobs.push(m);
    }
    let village=VillageState::default();w.restock_clock=DayStamp::new(5,0.25);
    w.relight_chunk(cp);
    let mut p=SurvivalState::new();p.mode=GameMode::Survival;let r=ItemRegistry::new();
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_COMPOSTER,1));
    p.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_BED,1));
    p.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_WHEAT,64));
    let pos=Vec3::new(8.5,141.,13.5);
    let entry=create_world_entry(&out.join("mundos"),"QA reivindicações da vila",seed,GameMode::Survival.name())?;
    let furnaces=HashMap::new();let chests=HashMap::new();let timers=HashMap::new();
    let enchanting=HashMap::new();let anvils=HashMap::new();
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,
        anvils:&anvils,brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&mobs}),
        endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,p),&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,jogo_voxel::save::SAVE_VERSION_CLAY_POTS);
    legacy_pot_claim::assert_pot1_legacy(&entry.save_path,62,cp,&generated_clay,&w,&back.world)?;
    assert_eq!(back.village_mobs.len(),2);
    assert_eq!(back.village_mobs.iter().map(|m|m.villager.unwrap().xp).collect::<Vec<_>>(),[6,2]);
    assert!(back.village_mobs.iter().all(|m|m.villager.unwrap().workstation==work));
    assert_eq!(back.player.unwrap().survival.inventory.count_item(ITEM_COMPOSTER),1);
    println!("VILLAGER_CLAIMS_PREPARE_OK villagers=2 xp=6,2 station=1 bed=1 items=2 reopened=1");
    Ok(())
}
