use jogo_voxel::{bell,block::{AIR,STONE,OAK_FENCE,LEVER_OFF},building::place_bed,chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BELL,ITEM_WOODEN_PICKAXE},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    save::{save_game_extras,load_game,PlayerSave,SaveExtras,VillageSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},village::{VillagerData,VillageState},world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_village_bell <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=91101;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    let mut base=140;
    for x in 1..=14{for z in 1..=14{base=base.max(w.surface_height(x,z)+2);}}
    if base+6>=jogo_voxel::chunk::WORLD_HEIGHT{return Err("terreno sem altura livre para bancada".into());}
    let y=base+1;
    for x in 1..=14{for z in 1..=14{for yy in base..=base+6{
        w.set_block_quiet(IVec3::new(x,yy,z),if yy==base{STONE}else{AIR});
    }}}
    for x in 1..=14{for z in [1,14]{w.set_block_quiet(IVec3::new(x,y,z),OAK_FENCE);}}
    for z in 2..=13{for x in [1,14]{w.set_block_quiet(IVec3::new(x,y,z),OAK_FENCE);}}
    let beds=[IVec3::new(4,y,10),IVec3::new(12,y,10)];
    for b in beds{assert!(place_bed(&mut w,b,0));}
    let at=IVec3::new(8,y,7);w.set_block_quiet(at,bell::block(0));
    w.set_block_quiet(at+IVec3::new(1,0,0),LEVER_OFF);
    let mut rows=Vec::new();let items=ItemRegistry::new();
    for(i,x)in [4.5,12.5].into_iter().enumerate(){
        let id=91+i as u64;let mut m=Mob::new(MobKind::Villager,Vec3::new(x,y as f32,4.5),id);m.id=id;
        m.villager=Some(VillagerData::new(None,beds[i],beds[i],beds[i],beds[i]));rows.push(m);
    }
    w.relight_chunk(cp);let mut p=SurvivalState::new();p.mode=GameMode::Survival;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_BELL,2));
    p.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_WOODEN_PICKAXE,1));
    let pos=Vec3::new(8.5,y as f32,12.5);let village=VillageState::default();
    let entry=create_world_entry(&out.join("mundos"),"QA sino da vila",seed,GameMode::Survival.name())?;
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
        brewing:None,tech:None,village:Some(VillageSave{state:&village,mobs:&rows}),endgame:None,structures:None,wither:None,beacons:None};
    save_game_extras(&w,&PlayerSave::new(pos,0.,0.,pos,p),&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.village_mobs.len(),2);assert_eq!(back.world.get_block(at),bell::block(0));
    assert_eq!(back.world.bells.positions().count(),1);assert!(back.world.bells.ring_state(at).is_none());
    println!("VILLAGE_BELL_SCENE_Y={y}");
    println!("VILLAGE_BELL_PREPARE_OK villagers=2 bells=1 lever=1 beds=2 held_bells=2 reopened=1");
    Ok(())
}
