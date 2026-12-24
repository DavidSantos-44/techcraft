//! Disposable native V88 room for the combined wolf repair/healing proof.
//! Nothing is written into an existing root or a user's world.
use jogo_voxel::{
    block::{AIR,STONE},dye_palette::DyeColor,item::{ItemName,ItemRegistry,ItemStack,
        ITEM_ARMADILLO_SCUTE,ITEM_COD,ITEM_COOKED_BEEF,ITEM_COOKED_PORK,ITEM_WOLF_ARMOR},
    math::{IVec3,Vec3},physics::Player,save::{self,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},wolf::WolfRecord,wolf_variant::WolfVariant,world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn prepare(root:PathBuf)->Result<(),Box<dyn std::error::Error>>{
    std::fs::create_dir(&root)?;
    const SEED:u64=910124;
    std::fs::write(root.join("qa-wolf-repair-root.txt"),b"TECHCRAFT QA WOLF REPAIR ROOT 1\n")?;
    let entry=create_world_entry(&root.join("mundos"),"QA reparo armadura lobo",SEED,GameMode::Survival.name())?;
    if entry.slug!="qa-reparo-armadura-lobo"{return Err("slug invalido".into());}
    std::fs::write(entry.dir.join("qa-wolf-repair-world.txt"),b"TECHCRAFT QA WOLF REPAIR WORLD 1\n")?;
    let mut world=World::new(SEED);let pos=Vec3::new(8.5,150.,8.5);let feet=Vec3::new(8.5,150.,11.);
    for x in 5..=11{for z in 5..=12{
        world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=153{world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    let r=ItemRegistry::new();let mut armor=ItemStack::new(&r,ITEM_WOLF_ARMOR,1);
    armor.durability=Some(46);armor.name=ItemName::new("Guardiao QA");
    let record=WolfRecord{id:91012401,rng:9,pos,yaw:0.,health:10.,anger:0.,tamed:true,sitting:false,
        collar:DyeColor::Blue,variant:WolfVariant::Woods,armor:Some(armor)};
    assert!(world.set_wolf_records(&[record]));
    let mut state=SurvivalState::new();let mut steak=ItemStack::new(&r,ITEM_COOKED_BEEF,2);
    steak.name=ItemName::new("Carne QA");state.inventory.slots[0]=Some(steak);
    state.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_COOKED_PORK,1));
    state.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_COD,1));
    state.inventory.slots[3]=Some(ItemStack::new(&r,ITEM_ARMADILLO_SCUTE,4));
    let d=pos+Vec3::new(0.,0.4,0.)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state);
    save::save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let loaded=save::load_game(&entry.save_path)?;
    assert_eq!(loaded.versao,save::SAVE_VERSION_WOLF_ARMOR);
    assert_eq!(loaded.world.wolf_records(),&[record]);
    assert_eq!(loaded.player.unwrap().survival.inventory,player.survival.inventory);
    println!("WOLF_CARE_STAGE_OK seed=910124 native_v88=1 health10=1 armor46=1 food2_1=1 scutes4=1 files=4 new_room=1");
    Ok(())
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let root=PathBuf::from(args.next().ok_or("informe pasta nova descartavel")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    // Keep the same bounded QA preparer stack as the native mansion scene.
    std::thread::Builder::new().name("wolf-care-preparer".into()).stack_size(8*1024*1024)
        .spawn(move||prepare(root).map_err(|e|e.to_string()))?.join().map_err(|_|"preparador interrompido")??;
    Ok(())
}
