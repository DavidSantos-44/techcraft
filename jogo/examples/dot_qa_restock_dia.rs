use jogo_voxel::{block::{AIR,STONE,COMPOSTER,OAK_FENCE},chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_WHEAT,ITEM_EMERALD},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},village::{VillagerData,VillageState,Profession,trade_offers},
    village_restock::{DayStamp,DailyRestock},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_restock_dia <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=62101;let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 1..=14{for z in 1..=14{for y in 140..=146{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for x in 1..=14{for z in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    for z in 2..=13{for x in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    let mut rows=Vec::new();
    for (x,count) in [(5,1),(11,2)]{
        let p=IVec3::new(x,141,7);let work=IVec3::new(x,141,5);
        w.set_block_quiet(work,COMPOSTER);
        let mut m=Mob::new(MobKind::Villager,Vec3::new(x as f32+0.5,141.,7.5),seed+x as u64);
        let mut d=VillagerData::new(Some(Profession::Farmer),p,p,work,p);
        d.daily_restock=Some(DailyRestock{day:12,count});
        d.uses[0]=trade_offers(Profession::Farmer)[0].max_uses;
        d.xp=if count==1{32}else{250};d.level=if count==1{3}else{5};d.restock_timer=if count==1{5.0}else{0.};
        m.villager=Some(d);rows.push(m);
    }
    assert!(jogo_voxel::building::place_bed(&mut w,IVec3::new(8,141,12),0));
    w.restock_clock=DayStamp::new(12,0.43);
    w.relight_chunk(cp);
    let village=VillageState::default();let mut s=SurvivalState::new();s.mode=GameMode::Survival;
    let r=ItemRegistry::new();s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_WHEAT,64));
    s.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_EMERALD,3));
    let p=Vec3::new(8.5,141.,10.5);
    let e=create_world_entry(&out.join("mundos"),"QA reposição diária",seed,GameMode::Survival.name())?;
    let furnaces=HashMap::new();let chests=HashMap::new();let timers=HashMap::new();
    let enchanting=HashMap::new();let anvils=HashMap::new();
    let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,
        anvils:&anvils,brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&rows}),
        endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(p,0.,0.,p,s),&extra,&e.save_path)?;
    let back=load_game(&e.save_path)?;
    assert_eq!(back.world.restock_clock,w.restock_clock);
    assert_eq!(back.village_mobs.iter().filter_map(|m|m.villager.and_then(|v|v.daily_restock).map(|d|d.count)).collect::<Vec<_>>(),[1,2]);
    assert_eq!(back.village_mobs[1].villager.unwrap().level,5);
    assert_eq!(back.player.as_ref().unwrap().survival.inventory.count_item(ITEM_EMERALD),3);
    println!("MERCHANT_SCROLL_SCENE_OK master=1 emerald=3 reopens=1");
    println!("RESTOCK_PREPARE_OK villagers=2 counts=1,2 bed=1 reopened=1");
    Ok(())
}
