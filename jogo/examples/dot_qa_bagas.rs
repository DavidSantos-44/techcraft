//! Uma cena de flora descartável para futura prévia geral; nunca usa
//! instalação nem saves pessoais.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,DIRT,STONE},chunk::ChunkPos,generation::generate_chunk,cave_vine::{self,State},sweet_berry,
    item::{ItemRegistry,ItemStack,ITEM_SWEET_BERRIES,ITEM_GLOW_BERRIES,ITEM_BONE_MEAL,ITEM_SHEARS},
    math::{IVec3,Vec3},save::{load_game,save_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_bagas <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=79201;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 148..=157{
        w.set_block_quiet(IVec3::new(x,y,z),if y==148{DIRT}else{AIR});
    }}}
    for (x,a) in [(4,0),(6,2),(8,3)]{w.set_block_quiet(IVec3::new(x,149,7),sweet_berry::id(a));}
    // Teto pequeno e aberto, cabeças e corpo: um lugar vazio para
    // plantar, duas idades e uma ponta acesa sem tapar a luz local.
    for x in 4..=10{for z in 3..=5{w.set_block_quiet(IVec3::new(x,154,z),STONE);}}
    w.set_block_quiet(IVec3::new(4,153,4),State{age:None,berries:true}.id());
    w.set_block_quiet(IVec3::new(4,152,4),State{age:Some(4),berries:true}.id());
    w.set_block_quiet(IVec3::new(6,153,4),State{age:Some(0),berries:false}.id());
    w.relight_chunk(cp);
    let r=ItemRegistry::new();let mut s=SurvivalState::new();s.mode=GameMode::Survival;s.hunger=8.;s.saturation=0.;
    for (slot,id,count) in [(0,ITEM_SWEET_BERRIES,4),(1,ITEM_GLOW_BERRIES,4),(2,ITEM_BONE_MEAL,8),(3,ITEM_SHEARS,1)]{
        s.inventory.slots[slot]=Some(ItemStack::new(&r,id,count));
    }
    let feet=Vec3::new(8.5,149.,10.5);
    let entry=create_world_entry(&out.join("mundos"),"QA bagas doces e luminosas",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(feet,0.,0.,feet,s),&HashMap::new(),&entry.save_path)?;
    let bytes=std::fs::read(&entry.save_path)?;let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.world.get_block(IVec3::new(8,149,7)),sweet_berry::id(3));
    let tip=IVec3::new(4,152,4);assert!(cave_vine::State::from_id(reopened.world.get_block(tip)).unwrap().berries);
    assert_eq!(reopened.world.get_light(tip).1,14);
    let player=reopened.player.unwrap();assert_eq!(player.survival.inventory.count_item(ITEM_GLOW_BERRIES),4);
    assert_eq!(player.survival.inventory.count_item(ITEM_SWEET_BERRIES),4);assert_eq!(player.survival.hunger,8.);
    assert_eq!(std::fs::read(&entry.save_path)?,bytes);
    println!("GLOW_VINE_PREPARE_OK worlds=1 bushes=3 vines=3 glowing=2 supplies=4 reopened=1 source_unchanged=1");Ok(())
}
