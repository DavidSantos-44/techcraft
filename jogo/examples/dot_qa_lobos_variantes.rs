//! Disposable nine-wolf colour scene. Requires opt-in entity atlas App
//! to display variants; no normal natural spawning or player worlds.
use jogo_voxel::{block::{AIR,DIRT,GRASS,OAK_FENCE},chunk::{ChunkPos,WORLD_HEIGHT},generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BONE,ITEM_WOLF_ARMOR,ITEM_SHEARS},math::{IVec3,Vec3},physics::Player,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
    wolf::{self,WolfRecord},wolf_variant::WolfVariant,dye_palette::DyeColor};
use std::{collections::HashMap,path::PathBuf};
pub const NAME:&str="QA nove lobos e coleiras";
pub const SLUG:&str="qa-nove-lobos-e-coleiras";
pub const SEED:u64=20261228;
pub fn scene()->(World,PlayerSave){
    let cp=ChunkPos::from_world(8,8);let mut world=World::new(SEED);world.insert_chunk(generate_chunk(SEED,cp));
    let y=(1..=14).flat_map(|z|(1..=14).map(move|x|(x,z))).map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+6<WORLD_HEIGHT);
    for z in 1..=14{for x in 1..=14{
        let ground=world.surface_height(x,z);
        for h in ground+1..y{world.set_block_quiet(IVec3::new(x,h,z),DIRT);}
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=5{
            let b=if dy==1&&(x==1||x==14||z==1||z==14){OAK_FENCE}else{AIR};world.set_block_quiet(IVec3::new(x,y+dy,z),b);
        }
    }}
    world.relight_positions(&[cp]);
    let records=WolfVariant::ALL.into_iter().enumerate().map(|(i,variant)|WolfRecord{
        id:(1u64<<63)|(601+(i as u64)*2),rng:900+i as u64,pos:Vec3::new(3.5+(i%3)as f32*4.,(y+1)as f32,3.5+(i/3)as f32*4.),
        yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,collar:DyeColor::ALL[i],variant,armor:None}).collect::<Vec<_>>();
    assert!(world.set_wolf_records(&records));
    let feet=Vec3::new(7.5,(y+1)as f32,13.5);
    let d=records[7].pos+Vec3::new(0.,0.4,0.)-Player::new(feet).eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    state.inventory.slots[0]=Some(ItemStack::new(&items,DyeColor::Blue.dye(),9));
    state.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_BONE,12));
    for (i,c) in [DyeColor::Red,DyeColor::Green,DyeColor::Yellow,DyeColor::Purple].into_iter().enumerate(){
        state.inventory.slots[i+2]=Some(ItemStack::new(&items,c.dye(),9));
    }
    state.inventory.slots[6]=Some(ItemStack::new(&items,ITEM_WOLF_ARMOR,1));
    state.inventory.slots[7]=Some(ItemStack::new(&items,ITEM_SHEARS,1));
    (world,PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state))
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let target=PathBuf::from(args.next().ok_or("use dot_qa_lobos_variantes <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente pasta nova".into());}
    std::fs::create_dir(&target)?;
    let(world,player)=scene();let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;assert_eq!(entry.slug,SLUG);
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.versao,82);let mut mobs=vec![];assert!(wolf::restore(&mut mobs,loaded.world.wolf_records()));
    assert_eq!(mobs.len(),9);let kinds=mobs.iter().map(|m|m.wolf_variant()).collect::<std::collections::HashSet<_>>();
    assert_eq!(kinds.len(),9);assert!(mobs.iter().all(|m|m.wolf_tamed()&&m.wolf_sitting()));
    let inv=&loaded.player.as_ref().unwrap().survival.inventory;
    assert_eq!(inv.count_item(ITEM_WOLF_ARMOR),1);assert_eq!(inv.count_item(ITEM_SHEARS),1);
    assert_eq!(std::fs::read(entry.save_path)?,original);
    println!("GENERAL_WOLF_VARIANTS_PREPARE_OK variants=9 collars=9 seated=9 version=82 source_unchanged=1");
    Ok(())
}
