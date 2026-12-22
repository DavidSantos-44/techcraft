use jogo_voxel::{block::{AIR,STONE,COMPOSTER,OAK_FENCE},chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_WHEAT,ITEM_EMERALD,ITEM_BOOK},math::{IVec3,Vec3},
    mobs::{Mob,MobKind},save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},village::{VillagerData,VillageState,Profession},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_comercio <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let seed=61101;
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=146{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for x in 2..=13{for z in [2,13]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    for z in 3..=12{for x in [2,13]{w.set_block_quiet(IVec3::new(x,141,z),OAK_FENCE);}}
    let at=IVec3::new(8,141,8);let work=IVec3::new(7,141,8);
    w.set_block_quiet(work,COMPOSTER);w.relight_chunk(cp);
    let mut m=Mob::new(MobKind::Villager,Vec3::new(8.5,141.,8.5),seed);
    m.villager=Some(VillagerData::new(Some(Profession::Farmer),at,at,work,at));
    let rows=[m];let village=VillageState::default();
    let mut survival=SurvivalState::new();let r=ItemRegistry::new();
    survival.mode=GameMode::Survival;
    survival.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_WHEAT,64));
    survival.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_EMERALD,8));
    survival.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_BOOK,1));
    let p=Vec3::new(8.5,141.,11.5);
    let e=create_world_entry(&out.join("mundos"),"QA comércio de aldeão",seed,GameMode::Survival.name())?;
    let furnaces=HashMap::new();let chests=HashMap::new();let timers=HashMap::new();
    let enchanting=HashMap::new();let anvils=HashMap::new();
    let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,
        anvils:&anvils,brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&rows}),
        endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(p,0.,0.,p,survival),&extra,&e.save_path)?;
    let loaded=load_game(&e.save_path)?;
    assert_eq!(loaded.village_mobs.len(),1);
    assert_eq!(loaded.village_mobs[0].villager.unwrap().profession,Some(Profession::Farmer));
    assert_eq!(loaded.player.unwrap().survival.inventory.count_item(ITEM_WHEAT),64);
    println!("MERCHANT_PREPARE_OK farmer=1 wheat=64 emerald=8 reopened=1");
    Ok(())
}
