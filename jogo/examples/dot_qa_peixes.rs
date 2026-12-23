//! Prepared freshwater fish QA. Local atlas and gameplay tested separately.
use jogo_voxel::{
    block::{AIR,STONE,WATER},chunk::ChunkPos,cod::{CodRecord,FishSpecies,submerged},
    generation::generate_chunk,item::{ItemName,ItemRegistry,ItemStack,ITEM_WATER_BUCKET},
    math::{IVec3,Vec3},physics::Player,save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_peixes <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=54;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..15{for z in 3..14{
        w.set_block_quiet(IVec3::new(x,159,z),STONE);
        let pool=((4..=7).contains(&x)||(9..=12).contains(&x))&&(4..=7).contains(&z);
        for y in 160..=164{w.set_block_quiet(IVec3::new(x,y,z),if y==160{if pool{WATER}else{STONE}}else{AIR});}
    }}
    w.relight_positions(&[cp]);
    let cod=CodRecord{species:FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:1,pos:Vec3::new(5.5,160.3,5.5),yaw:0.,health:2,name:ItemName::new("Nemo")};
    let salmon=CodRecord{species:FishSpecies::Salmon,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:2,pos:Vec3::new(10.5,160.3,5.5),yaw:0.,health:1,name:ItemName::new("Rio")};
    assert!(submerged(&w,cod.pos)&&submerged(&w,salmon.pos));assert!(w.set_cod_records(&[cod,salmon]));
    let feet=Vec3::new(10.5,161.,8.5);let p=Player::new(feet);let d=salmon.pos+Vec3::new(0.,0.12,0.)-p.eye();
    let mut state=SurvivalState::new();state.mode=GameMode::Survival;let items=ItemRegistry::new();
    for i in 0..2{state.inventory.slots[i]=Some(ItemStack::new(&items,ITEM_WATER_BUCKET,1));}
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA salmao e bacalhau",seed,GameMode::Survival.name())?;
    assert_eq!(entry.slug,"qa-salmao-e-bacalhau");save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.versao,96);assert_eq!(loaded.world.cod_records(),&[cod,salmon]);
    assert_eq!(loaded.player.unwrap().survival.inventory.count_item(ITEM_WATER_BUCKET),2);
    assert_eq!(std::fs::read(&entry.save_path)?,original);
    println!("GENERAL_FISH_PREPARE_OK cod=1 salmon=1 named=2 buckets=2 version=96 source_unchanged=1");Ok(())
}
