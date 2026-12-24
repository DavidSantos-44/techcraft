//! Disposable signed QA: three visible groups and one pufferfish control.
//! No natural spawning, no original assets, no personal-world writes.
use jogo_voxel::{block::{AIR,STONE,GLASS,WATER},chunk::ChunkPos,cod::{self,CodRecord,FishSpecies},
    item::{ItemRegistry,ItemStack,ItemName,ITEM_WATER_BUCKET},math::{IVec3,Vec3},physics::Player,
    pufferfish::PuffState,save::{save_game,load_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},tropical_fish::TropicalVariant,world::World};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let root=PathBuf::from(args.next().ok_or("use dot_qa_cardume <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}std::fs::create_dir(&root)?;
    let mut w=World::new(62);
    for x in 1..=33{for z in 2..=15{for y in 159..=166{
        w.set_block_quiet(IVec3::new(x,y,z),if y==159{STONE}else{AIR});
    }}}
    let mut records=Vec::new();
    for (g,species) in [FishSpecies::Salmon,FishSpecies::Cod,FishSpecies::Tropical].into_iter().enumerate(){
        let base=2+10*g as i32;
        for x in base..=base+8{for z in 4..=12{for y in 160..=163{
            let edge=x==base||x==base+8||z==4||z==12;
            w.set_block_quiet(IVec3::new(x,y,z),if edge{GLASS}else if y<=162{WATER}else{AIR});
        }}}
        for i in 0..3{
            let id=(g*3+i+1)as u32;
            records.push(CodRecord{species,puff:PuffState::Small,tropical:if species==FishSpecies::Tropical{TropicalVariant::from_index(i as u16)}else{None},
                id,pos:Vec3::new(base as f32+2.5+2.*i as f32,160.4,8.5),yaw:0.,health:3,name:ItemName::new(&format!("Peixe {id}"))});
        }
    }
    // Pufferfish shares the first tank but cannot be selected as a school member.
    records.push(CodRecord{species:FishSpecies::Pufferfish,puff:PuffState::Small,tropical:None,id:10,pos:Vec3::new(5.5,160.4,10.5),yaw:0.,health:3,name:ItemName::new("Baiacu")});
    assert!(w.set_cod_records(&records));
    w.relight_positions(&[ChunkPos::new(0,0),ChunkPos::new(1,0),ChunkPos::new(2,0)]);
    let feet=Vec3::new(6.5,164.,13.5);let aim=Vec3::new(6.5,161.,8.5)-Player::new(feet).eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Creative;
    for i in 0..3{state.inventory.slots[i]=Some(ItemStack::new(&items,ITEM_WATER_BUCKET,1));}
    let entry=create_world_entry(&root.join("mundos"),"QA cardume de peixes",62,GameMode::Creative.name())?;
    assert_eq!(entry.slug,cod::SCHOOL_QA_SLUG);
    save_game(&w,&PlayerSave::new(feet,(-aim.x).atan2(-aim.z),aim.y.atan2(aim.x.hypot(aim.z)),feet,state),&HashMap::new(),&entry.save_path)?;
    let bytes=std::fs::read(&entry.save_path)?;
    assert!(!cod::school_qa_is_save(&root,&entry.save_path));
    cod::school_qa_sign_new(&root,&entry.save_path)?;
    assert!(cod::school_qa_is_save(&root,&entry.save_path));
    let back=load_game(&entry.save_path)?;assert_eq!(back.world.cod_records(),records);
    assert_eq!(std::fs::read(&entry.save_path)?,bytes);
    println!("GENERAL_SCHOOL_PREPARE_OK species=4 fish=10 tanks=3 buckets=3 signed=1 reopened=1 source_unchanged=1");Ok(())
}
