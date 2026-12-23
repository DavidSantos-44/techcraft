//! Uma cozinha descartável para testar a alimentação cumulativa.
//! Dados e texturas externos são resolvidos pelo jogo em runtime.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,STONE,CRAFTING_TABLE},chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_BOWL,
          ITEM_BEETROOT,ITEM_HONEY_BOTTLE,ITEM_ENCHANTED_GOLDEN_APPLE,ITEM_SPIDER_EYE,ITEM_MILK_BUCKET},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_cozinha <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=79721;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=14{for z in 2..=14{for y in 150..=157{
        w.set_block_quiet(IVec3::new(x,y,z),if y==150{STONE}else{AIR});
    }}}
    let table=IVec3::new(8,151,7);w.set_block_quiet(table,CRAFTING_TABLE);w.relight_positions(&[cp]);
    let reg=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    state.health=12.;state.hunger=7.;state.saturation=0.;
    let supplies=[(ITEM_BROWN_MUSHROOM,2),(ITEM_RED_MUSHROOM,2),(ITEM_BOWL,4),(ITEM_BEETROOT,12),
        (ITEM_SPIDER_EYE,2),(ITEM_HONEY_BOTTLE,2),(ITEM_ENCHANTED_GOLDEN_APPLE,2),(ITEM_MILK_BUCKET,1)];
    for (slot,(item,n)) in supplies.into_iter().enumerate(){state.inventory.slots[slot]=Some(ItemStack::new(&reg,item,n));}
    let feet=Vec3::new(8.5,151.,10.5);let p=Player::new(feet);
    let d=Vec3::new(8.5,151.5,7.5)-p.eye();let yaw=(-d.x).atan2(-d.z);let pitch=d.y.atan2(d.x.hypot(d.z));
    let mut camera=Player::new(feet);camera.yaw=yaw;camera.pitch=pitch;
    assert_eq!(raycast(&w,camera.eye(),camera.look_dir(),4.5).unwrap().block,table);
    let entry=create_world_entry(&out.join("mundos"),"QA cozinha e efeitos",seed,GameMode::Survival.name())?;
    assert_eq!(entry.slug,"qa-cozinha-e-efeitos");
    save_game(&w,&PlayerSave::new(feet,yaw,pitch,feet,state),&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.world.get_block(table),CRAFTING_TABLE);let s=loaded.player.unwrap().survival;
    assert_eq!((s.health,s.hunger),(12.,7.));
    for (item,n) in supplies{assert_eq!(s.inventory.count_item(item),u32::from(n));}
    assert_eq!(std::fs::read(&entry.save_path)?,original);
    println!("GENERAL_FOOD_KITCHEN_PREPARE_OK supplies=8 table=1 hunger=7 health=12 reopened=1 source_unchanged=1");Ok(())
}
