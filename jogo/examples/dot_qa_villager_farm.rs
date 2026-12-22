use jogo_voxel::{block::{self,AIR,STONE,FARMLAND,COMPOSTER,OAK_FENCE},building::place_bed,chunk::ChunkPos,
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_SEEDS,ITEM_CARROT,ITEM_POTATO},
    math::{IVec3,Vec3},mobs::{Mob,MobKind},drops::DroppedItem,save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},village::{VillagerData,Profession,VillageState},
    village_restock::DayStamp,villager_farm::{FarmState,PrivateInventory},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_villager_farm <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=80101;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 1..=14{for z in 1..=14{for y in 140..=146{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for x in 1..=14{for z in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    for z in 2..=13{for x in [1,14]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    let work=[IVec3::new(5,141,7),IVec3::new(11,141,7)];
    let beds=[IVec3::new(4,141,11),IVec3::new(11,141,11)];
    for p in work{w.set_block_quiet(p,COMPOSTER);}
    for p in beds{assert!(place_bed(&mut w,p,0));}
    let crop=[(IVec3::new(6,141,6),block::wheat_block(3)),
              (IVec3::new(7,141,7),block::crop_block(block::CARROT_0,3)),
              (IVec3::new(6,141,8),block::crop_block(block::POTATO_0,3)),
              (IVec3::new(10,141,6),AIR),(IVec3::new(9,141,7),AIR),(IVec3::new(10,141,8),AIR)];
    for(p,id)in crop{w.set_block_quiet(p+IVec3::new(0,-1,0),FARMLAND);w.set_block_quiet(p,id);}
    let mut rows=Vec::new();
    for (i,x) in [6.5,10.5].into_iter().enumerate(){
        let id=91+i as u64;let mut m=Mob::new(MobKind::Villager,Vec3::new(x,141.,7.5),id);m.id=id;
        m.villager=Some(VillagerData::new(Some(Profession::Farmer),beds[i],beds[i],work[i],beds[i]));
        rows.push(m);
    }
    let items=ItemRegistry::new();let mut farm=FarmState::default();let mut inv=PrivateInventory::default();
    inv.slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,1));
    inv.slots[1]=Some(ItemStack::new(&items,ITEM_CARROT,1));
    inv.slots[2]=Some(ItemStack::new(&items,ITEM_POTATO,1));farm.inventories.insert(92,inv);
    w.villager_farm=Some(farm);w.restock_clock=DayStamp::new(5,0.25);
    let mut drop=DroppedItem::new(ItemStack::new(&items,ITEM_SEEDS,1),rows[0].pos,Vec3::ZERO);drop.pickup_delay=0.;
    w.set_drop_records(&[drop],&items).map_err(|e|format!("drop: {e:?}"))?;
    w.relight_chunk(cp);
    let mut p=SurvivalState::new();p.mode=GameMode::Survival;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,4));
    let pos=Vec3::new(8.5,141.,13.5);
    let village=VillageState::default();
    let entry=create_world_entry(&out.join("mundos"),"QA lavoura da vila",seed,GameMode::Survival.name())?;
    let furnaces=HashMap::new();let chests=HashMap::new();let timers=HashMap::new();
    let enchanting=HashMap::new();let anvils=HashMap::new();
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,
        anvils:&anvils,brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&rows}),
        endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,p),&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.versao,80);assert_eq!(back.village_mobs.len(),2);
    assert_eq!(back.world.drop_records()[0].stack.count,1);
    let f=back.world.villager_farm.as_ref().unwrap();assert_eq!(f.inventories.len(),1);
    assert_eq!(f.inventories[&92].count(ITEM_SEEDS),1);assert_eq!(f.inventories[&92].count(ITEM_CARROT),1);
    assert_eq!(f.inventories[&92].count(ITEM_POTATO),1);
    println!("VILLAGER_FARM_PREPARE_OK villagers=2 mature=3 empty=3 held=3 ground=1 v80=1 reopened=1");
    Ok(())
}
