//! Cena original para duas ovelhas inicialmente separadas.
use jogo_voxel::{
    block::{AIR,GLASS,GRASS},
    anim::{HeartBurst,ParticleSystem},
    breeding::{advance_with_births,feed_with_hearts},
    chunk::ChunkPos,
    farm_save::{restore,FarmRecord},
    generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_CARROT,ITEM_WHEAT},
    math::{IVec3,Vec3},
    mobs::{update_mobs_weather,MobKind},
    save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,
    survival::{GameMode,SurvivalState},
    world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut a=std::env::args_os().skip(1);
    let out=PathBuf::from(a.next().ok_or("use dot_qa_coracoes <pasta-nova>")?);
    if a.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 2..=13 {for x in 2..=13 {
        let edge=x==2||x==13||z==2||z==13;
        w.set_block_quiet(IVec3::new(x,y,z),GRASS);
        w.set_block_quiet(IVec3::new(x,y+1,z),if edge{GLASS}else{AIR});
        w.set_block_quiet(IVec3::new(x,y+2,z),if edge{GLASS}else{AIR});
        w.set_block_quiet(IVec3::new(x,y+3,z),AIR);
    }}
    w.relight_positions(&[cp]);
    let left=FarmRecord{id:(1<<63)|3,kind:MobKind::Sheep,pos:Vec3::new(5.25,(y+1) as f32,7.5),yaw:0.,health:8.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:jogo_voxel::dye_palette::DyeColor::White,egg_seconds_left:None, extra:None,};
    let right=FarmRecord{id:left.id+2,pos:Vec3::new(10.75,left.pos.y,7.5),..left};
    w.set_farm_records(&[left,right]).map_err(|e|format!("{e:?}"))?;
    let pos=Vec3::new(8.,left.pos.y,8.50);
    let mut player=SurvivalState::new();
    player.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_WHEAT,8));
    let entry=create_world_entry(&out.join("mundos"),"QA corações no curral",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,1.10,-0.18,pos,player),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let mut adults=Vec::new();
    restore(&mut adults,&back.world.farm_records(),0);
    assert_eq!(adults.len(),2);
    let start=(adults[0].pos-adults[1].pos).length();
    assert!(start>5.0);
    let mut particles=ParticleSystem::new(128,seed);
    assert!(!feed_with_hearts(&mut adults[0],ITEM_CARROT,0,&mut particles));
    assert!(particles.particles().is_empty());
    assert!(feed_with_hearts(&mut adults[0],ITEM_WHEAT,0,&mut particles));
    assert!(feed_with_hearts(&mut adults[1],ITEM_WHEAT,0,&mut particles));
    let fed=particles.particles().iter().filter(|p|p.tile==jogo_voxel::texture::TILE_HEART_PARTICLE).count();
    assert!(fed>0);
    let mut births=0;
    let mut birth=0;
    for t in 1..=240 {
        advance_with_births(&mut adults,&back.world,t,true,|center| {
            births+=1;
            particles.burst_hearts(center,HeartBurst::Birth);
        });
        update_mobs_weather(&mut adults,&back.world,pos,true,0.5,0.05,false);
        if adults.len()>2 && birth==0 { birth=t; }
    }
    assert!(birth>0);
    assert_eq!(adults.len(),3);
    assert_eq!(births,1);
    let hearts=particles.particles().iter().filter(|p|p.tile==jogo_voxel::texture::TILE_HEART_PARTICLE).count();
    assert!(hearts>fed && hearts<=32);
    for _ in 0..30 {particles.update(0.05);}
    assert!(particles.particles().is_empty());
    println!("QA corações no curral: {fed} corações na alimentação, {hearts} após a cria única no tick {birth}, 0 depois de expirar.");
    Ok(())
}
