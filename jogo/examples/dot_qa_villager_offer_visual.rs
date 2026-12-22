use jogo_voxel::{block::{AIR,STONE,OAK_FENCE,COMPOSTER},building::place_bed,chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_EMERALD,ITEM_WHEAT},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},village::{VillagerData,VillageState,Profession},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_villager_offer_visual <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=92101;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    let mut base=140;
    for x in 1..=14{for z in 1..=14{base=base.max(w.surface_height(x,z)+2);}}
    if base+6>=jogo_voxel::chunk::WORLD_HEIGHT{return Err("terreno sem altura livre para bancada".into());}
    let y=base+1;
    for x in 1..=14{for z in 1..=14{for yy in base..=base+6{
        w.set_block_quiet(IVec3::new(x,yy,z),if yy==base{STONE}else{AIR});
    }}}
    for x in 1..=14{for z in [1,14]{w.set_block_quiet(IVec3::new(x,y,z),OAK_FENCE);}}
    for z in 2..=13{for x in [1,14]{w.set_block_quiet(IVec3::new(x,y,z),OAK_FENCE);}}
    let bed=IVec3::new(4,y,10);
    assert!(place_bed(&mut w,bed,0));
    let at=IVec3::new(10,y,7);w.set_block_quiet(at,COMPOSTER);
    let id=91;let mut m=Mob::new(MobKind::Villager,Vec3::new(8.5,y as f32,7.5),id);m.id=id;m.yaw=std::f32::consts::PI;
    let mut d=VillagerData::new(Some(Profession::Farmer),bed,bed,at,bed);d.level=2;d.xp=10;
    m.villager=Some(d);let rows=vec![m];
    w.relight_chunk(cp);let mut p=SurvivalState::new();p.mode=GameMode::Survival;
    let items=ItemRegistry::new();p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_EMERALD,5));
    p.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_WHEAT,1));
    let pos=Vec3::new(8.5,y as f32,10.5);let village=VillageState::default();
    let entry=create_world_entry(&out.join("mundos"),"QA comercio visual",seed,GameMode::Survival.name())?;
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
        brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&rows}),endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,p),&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.village_mobs.len(),1);assert_eq!(back.world.get_block(at),COMPOSTER);
    let d=back.village_mobs[0].villager.as_ref().unwrap();assert_eq!(d.level,2);assert_eq!(d.xp,10);assert_eq!(d.uses,[0;10]);
    println!("VILLAGER_OFFER_VISUAL_SCENE_Y={y}");
    println!("VILLAGER_OFFER_VISUAL_PREPARE_OK villagers=1 level=2 emeralds=5 wheat=1 offers=2 reopened=1");
    Ok(())
}
