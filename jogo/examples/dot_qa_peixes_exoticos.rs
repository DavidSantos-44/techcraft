//! Disposable tropical fish and pufferfish scene; no personal worlds or art.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,STONE,WATER},chunk::ChunkPos,cod::{CodRecord,FishSpecies,submerged},
    generation::generate_chunk,item::{ItemName,ItemRegistry,ItemStack,ITEM_WATER_BUCKET},
    math::{IVec3,Vec3},physics::Player,pufferfish::PuffState,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},tropical_fish::TropicalVariant,world::World};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_peixes_exoticos <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=57;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..15{for z in 3..14{
        w.set_block_quiet(IVec3::new(x,159,z),STONE);
        let pool=((3..=5).contains(&x)||(7..=9).contains(&x)||(11..=13).contains(&x))&&(4..=7).contains(&z);
        for y in 160..=164{w.set_block_quiet(IVec3::new(x,y,z),if y==160{if pool{WATER}else{STONE}}else{AIR});}
    }}
    w.relight_positions(&[cp]);
    let fish=[
        CodRecord{species:FishSpecies::Pufferfish,puff:PuffState::Small,tropical:None,id:1,pos:Vec3::new(4.5,160.3,5.5),yaw:0.,health:2,name:ItemName::new("Bola")},
        CodRecord{species:FishSpecies::Tropical,puff:PuffState::Small,tropical:TropicalVariant::from_index(731),id:2,pos:Vec3::new(8.5,160.3,5.5),yaw:0.,health:1,name:ItemName::new("Coral")},
        CodRecord{species:FishSpecies::Tropical,puff:PuffState::Small,tropical:TropicalVariant::from_index(2718),id:3,pos:Vec3::new(12.5,160.3,5.5),yaw:0.,health:3,name:ItemName::new("Recife")},
    ];
    assert!(fish.iter().all(|f|submerged(&w,f.pos)));assert!(w.set_cod_records(&fish));
    let feet=Vec3::new(4.5,161.,8.5);let p=Player::new(feet);let d=fish[0].pos+Vec3::new(0.,0.12,0.)-p.eye();
    let mut state=SurvivalState::new();state.mode=GameMode::Survival;let items=ItemRegistry::new();
    for i in 0..3{state.inventory.slots[i]=Some(ItemStack::new(&items,ITEM_WATER_BUCKET,1));}
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA baiacu e peixes tropicais",seed,GameMode::Survival.name())?;
    assert_eq!(entry.slug,"qa-baiacu-e-peixes-tropicais");save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.versao,102);assert_eq!(loaded.world.cod_records(),&fish);
    assert_eq!(loaded.player.unwrap().survival.inventory.count_item(ITEM_WATER_BUCKET),3);
    assert_eq!(std::fs::read(&entry.save_path)?,original);
    println!("GENERAL_EXOTIC_FISH_PREPARE_OK puffer=1 tropical=2 patterns=2 names=3 buckets=3 version=102 source_unchanged=1");Ok(())
}
