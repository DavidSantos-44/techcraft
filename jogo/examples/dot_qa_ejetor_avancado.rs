//! Three extra machine stations in a disposable, signed armor-stand QA arena.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{armor_stand::{self,QA_SEED},block::{AIR,STONE,LEVER_OFF},chunk::ChunkPos,
    dispenser::{self as d,Kind,State},dye_palette::DyeColor,item::{ItemRegistry,ItemStack,ItemName,ITEM_SHIELD,ITEM_ARMOR_STAND},
    math::{IVec3,Vec3},physics::Player,save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_ejetor_avancado <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}std::fs::create_dir(&out)?;
    let mut w=World::new(QA_SEED);
    for x in 1..=15{for z in 1..=15{for y in 149..=155{
        w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});
    }}}
    armor_stand::mark_arena(&mut w);
    let items=ItemRegistry::new();let mut shield=ItemStack::new(&items,ITEM_SHIELD,1);
    shield.name=ItemName::new("Escudo da estação");
    let supplies=[shield,ItemStack::new(&items,ITEM_ARMOR_STAND,1),ItemStack::new(&items,DyeColor::Red.dye(),2)];
    for (i,stack) in supplies.into_iter().enumerate(){
        let p=IVec3::new(4+i as i32*4,150,4);
        w.set_block_quiet(p,d::block(State{kind:Kind::Dispenser,facing:2,triggered:false}));
        w.set_block_quiet(p+IVec3::new(0,0,-1),LEVER_OFF);
        assert!(d::prepare_inventory_slot_qa(&mut w,p,0,stack,&items));
    }
    w.relight_positions(&[ChunkPos::new(0,0)]);
    let feet=Vec3::new(5.5,150.,4.5);let p=Player::new(feet);let aim=Vec3::new(4.5,150.5,3.5)-p.eye();
    let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    let entry=create_world_entry(&out.join("mundos"),"QA ejetor escudo e suporte",QA_SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,"qa-ejetor-escudo-e-suporte");
    save_game(&w,&PlayerSave::new(feet,(-aim.x).atan2(-aim.z),aim.y.atan2(aim.x.hypot(aim.z)),feet,state),&HashMap::new(),&entry.save_path)?;
    let source=std::fs::read(&entry.save_path)?;let back=load_game(&entry.save_path)?;
    assert!(armor_stand::qa_scope(&back.world));assert!(back.world.armor_stands().is_empty());
    for(i,stack)in supplies.into_iter().enumerate(){assert_eq!(d::inventory_slot_qa(&back.world,IVec3::new(4+i as i32*4,150,4),0),Some(stack));}
    assert_eq!(std::fs::read(&entry.save_path)?,source);
    println!("GENERAL_ADV_MACHINE_PREPARE_OK shield=1 stand=1 dye=2 stations=3 reopened=1 source_unchanged=1");Ok(())
}
