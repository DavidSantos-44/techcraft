//! Arena de transporte: pasta nova, ninho com ocupantes, machado Toque Suave.
use jogo_voxel::{bee::{HivePose,HONEY_MAX},hive_bundle::{QA_SEED,mark_arena},block::{AIR,STONE,DIRT,CHEST,FLOWER},
 chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_IRON_AXE},
 item_frame::ItemFrame,enchant::Enchantment,save::{save_game,load_game,PlayerSave,SAVE_VERSION_BEES},shell::create_world_entry,
 survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_colmeia_toque_suave <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(QA_SEED);w.insert_chunk(generate_chunk(QA_SEED,cp));mark_arena(&mut w);
    for x in 2..=13{for z in 2..=13{for y in 148..=155{
        w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else if y==148{DIRT}else{AIR});
    }}}
    let nest=IVec3::new(6,152,5);w.set_block_quiet(nest,HivePose{nest:true,facing:1,full:true}.id());
    for _ in 0..3{w.bees.add_inside_qa(nest);}
    for b in &mut w.bees.bees{b.nectar=true;b.timer=0;}
    assert_eq!(w.bees.hives[&nest].honey,HONEY_MAX);
    w.set_block_quiet(IVec3::new(10,150,7),CHEST);
    let support=IVec3::new(11,152,5);w.set_block_quiet(support,STONE);
    assert!(w.place_item_frame(ItemFrame::placed(support+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap()));
    w.set_block_quiet(IVec3::new(6,150,9),FLOWER);w.relight_chunk(cp);
    let items=ItemRegistry::new();let mut st=SurvivalState::new();
    let mut silk=ItemStack::new(&items,ITEM_IRON_AXE,1);silk.enchants.set(Enchantment::SilkTouch,1);
    st.inventory.slots[0]=Some(silk);st.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_IRON_AXE,1));
    let pos=Vec3::new(6.5,150.,9.5);
    let entry=create_world_entry(&out.join("mundos"),"QA colmeia Toque Suave",QA_SEED,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    // O ícone moldura vazia pode usar v51 interno; v56 continua a versão externa antes de empacotar.
    prepared_save_identity::assert_legacy_or_persisted_seagrass(&std::fs::read(&entry.save_path)?,SAVE_VERSION_BEES,&w,back.versao);assert_eq!(back.world.bees,w.bees);
    println!("HIVE_BUNDLE_PREPARE_OK nest=1 honey=5 bees=3 silk=1 legacy=56 reopened=1");
    Ok(())
}
