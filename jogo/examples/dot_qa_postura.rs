//! Cena original do curral, sem abrir saves pessoais.
use jogo_voxel::{
    block::{AIR,GLASS,GRASS},chunk::ChunkPos,farm_save::{restore,snapshot,FarmRecord},
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_SEEDS},
    math::{IVec3,Vec3},mobs::{update_mobs,MobKind},save::{game_from_bytes,load_game,save_game,world_to_bytes,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut a=std::env::args_os().skip(1);
    let out=PathBuf::from(a.next().ok_or("use dot_qa_postura <pasta-nova>")?);
    if a.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    let y=(3..=12).flat_map(|z|(3..=12).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 3..=12 {for x in 3..=12 {
        let edge = x==3||x==12||z==3||z==12 || ((x==6||x==9)&&(6..=9).contains(&z)) || ((z==6||z==9)&&(6..=9).contains(&x));
        w.set_block_quiet(IVec3::new(x,y,z),GRASS);
        w.set_block_quiet(IVec3::new(x,y+1,z),if edge{GLASS}else{AIR});
        w.set_block_quiet(IVec3::new(x,y+2,z),if edge{GLASS}else{AIR});
        w.set_block_quiet(IVec3::new(x,y+3,z),AIR);
    }}
    w.relight_positions(&[cp]);
    let row=FarmRecord{id:(1<<63)|13,kind:MobKind::Chicken,pos:Vec3::new(7.8,(y+1) as f32,7.75),yaw:0.,health:4.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:jogo_voxel::dye_palette::DyeColor::White,egg_seconds_left:Some(15.0), extra:None,};
    w.set_farm_records(&[row]).map_err(|e|format!("{e:?}"))?;
    let mut survival=SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_SEEDS,8));
    let pos=Vec3::new(7.8,row.pos.y,10.7);
    let entry=create_world_entry(&out.join("mundos"),"QA relógio da galinha",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,-0.16,pos,survival),&HashMap::new(),&entry.save_path)?;
    let mut loaded=load_game(&entry.save_path)?;
    let mut hens=vec![];
    restore(&mut hens,&loaded.world.farm_records(),0);
    for _ in 0..100 {assert!(update_mobs(&mut hens,&loaded.world,pos,false,0.4,0.05).eggs_laid.is_empty());}
    let rec=snapshot(&hens,100);
    assert!((rec[0].egg_seconds_left.unwrap()-10.).abs()<0.000001);
    loaded.world.set_farm_records(&rec).map_err(|e|format!("{e:?}"))?;
    let reloaded=game_from_bytes(&world_to_bytes(&loaded.world))?;
    hens.clear();
    restore(&mut hens,&reloaded.world.farm_records(),0);
    let first=(1..=201).find(|_|!update_mobs(&mut hens,&reloaded.world,pos,false,0.4,0.05).eggs_laid.is_empty()).ok_or("galinha perdeu o relógio")?;
    assert_eq!(first,200);
    assert!(update_mobs(&mut hens,&reloaded.world,pos,false,0.4,0.05).eggs_laid.is_empty());
    println!("QA relógio da galinha: 15 s iniciais, salvos após 5 s; ovo após 10 s de mundo ativo ao reabrir, sem duplicar.");
    Ok(())
}
