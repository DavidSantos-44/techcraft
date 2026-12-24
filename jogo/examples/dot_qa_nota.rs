//! Bancada musical descartável. Não lê nem sobrescreve mundos pessoais.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,STONE,GOLD_BLOCK,IRON_BLOCK,GLASS,LEVER_OFF,CRAFTING_TABLE},
    chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},note_block::{self,State,Instrument},
    item::{ItemRegistry,ItemStack,ITEM_NOTE_BLOCK,ITEM_IRON_AXE,ITEM_WITHER_SKULL,ITEM_PLANKS,ITEM_REDSTONE},
    physics::Player,raycast::raycast,save::{save_game,load_game,PlayerSave,SAVE_VERSION_NOTE_BLOCK},
    shell::create_world_entry,survival::{SurvivalState,GameMode},world::World};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_nota <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=note_block::QA_SEED;let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 3..=13{for z in 3..=13{for y in 149..=157{
        w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});
    }}}
    note_block::mark_arena(&mut w);
    let gold=IVec3::new(8,150,8);let iron=IVec3::new(6,150,8);let muted=IVec3::new(11,150,8);
    let down=IVec3::new(0,-1,0);let up=IVec3::new(0,1,0);
    for (p,base,n) in [(gold,GOLD_BLOCK,0),(iron,IRON_BLOCK,12),(muted,STONE,24)]{
        w.set_block_quiet(p+down,base);w.set_block_quiet(p,note_block::block(State{note:n,powered:false}));
    }
    let lever=gold+IVec3::new(1,0,0);
    w.set_block_quiet(lever,LEVER_OFF);w.set_block_quiet(muted+up,GLASS);
    w.set_block_quiet(IVec3::new(11,150,11),CRAFTING_TABLE);
    w.relight_chunk(cp);
    let reg=ItemRegistry::new();let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
    for (slot,item,n) in [(0,ITEM_NOTE_BLOCK,2),(1,ITEM_IRON_AXE,1),(2,ITEM_WITHER_SKULL,1),(3,ITEM_PLANKS,8),(4,ITEM_REDSTONE,1)]{
        survival.inventory.slots[slot]=Some(ItemStack::new(&reg,item,n));
    }
    let feet=Vec3::new(8.5,150.,11.5);let mut p=Player::new(feet);
    let d=Vec3::new(8.5,150.5,8.5)-p.eye();p.yaw=(-d.x).atan2(-d.z);p.pitch=d.y.atan2(d.x.hypot(d.z));
    assert_eq!(raycast(&w,p.eye(),p.look_dir(),4.5).unwrap().block,gold);
    let entry=create_world_entry(&out.join("mundos"),"QA bloco musical",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(feet,p.yaw,p.pitch,feet,survival),&HashMap::new(),&entry.save_path)?;
    let before=std::fs::read(&entry.save_path)?;let back=load_game(&entry.save_path)?;
    prepared_save_identity::assert_legacy_or_persisted_seagrass(&before,SAVE_VERSION_NOTE_BLOCK,&w,back.versao);assert!(note_block::qa_scope(&back.world));
    assert_eq!(note_block::event(&back.world,gold).unwrap().instrument,Instrument::Bell);
    assert_eq!(note_block::event(&back.world,iron).unwrap().instrument,Instrument::IronXylophone);
    assert!(note_block::event(&back.world,muted).is_none());
    assert_eq!(note_block::state(back.world.get_block(muted)).unwrap().note,24);
    assert_eq!(back.world.get_block(lever),LEVER_OFF);assert_eq!(back.world.get_block(muted+up),GLASS);
    let p=back.player.unwrap();assert_eq!(p.survival.inventory.count_item(ITEM_NOTE_BLOCK),2);
    assert_eq!(p.survival.inventory.count_item(ITEM_WITHER_SKULL),1);
    assert_eq!(std::fs::read(&entry.save_path)?,before);
    println!("NOTE_GERAL_PREPARE_OK notes=3 gold=1 iron=1 muted=1 lever=1 version=93 reopened=1 source_unchanged=1");
    Ok(())
}
