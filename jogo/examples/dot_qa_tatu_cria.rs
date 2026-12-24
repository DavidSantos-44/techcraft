//! Disposable prepared armadillo world. Never opens the player's worlds.
use jogo_voxel::{armadillo::{self,ArmadilloRecord},block::{AIR,DIRT,GRASS,OAK_FENCE},
    chunk::{ChunkPos,WORLD_HEIGHT},generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_BRUSH,ITEM_SPIDER_EYE},
    math::{IVec3,Vec3},mobs::nearest_mob_hit,physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
pub const ID:u64=(1<<63)|501;
pub const NAME:&str="QA tatu e filhote";
pub const SLUG:&str="qa-tatu-e-filhote";
pub const SEED:u64=20261229;

pub fn scene()->(World,PlayerSave){
    let cp=ChunkPos::from_world(8,8);let mut world=World::new(SEED);world.insert_chunk(generate_chunk(SEED,cp));
    let y=(1..=14).flat_map(|z|(1..=14).map(move|x|(x,z))).map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+6<WORLD_HEIGHT);
    for z in 1..=14{for x in 1..=14{
        let ground=world.surface_height(x,z);
        for h in ground+1..y{world.set_block_quiet(IVec3::new(x,h,z),DIRT);}
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=5{let b=if dy==1&&(x==1||x==14||z==1||z==14){OAK_FENCE}else{AIR};
            world.set_block_quiet(IVec3::new(x,y+dy,z),b);}
    }}
    world.relight_positions(&[cp]);
    let r=ArmadilloRecord{id:ID,rng:901,pos:Vec3::new(7.5,(y+1)as f32,8.5),yaw:0.,health:armadillo::HEALTH,roll_left:0.,juvenile_ticks:0,cooldown_ticks:0};
    let r2=ArmadilloRecord{id:ID+2,rng:903,pos:Vec3::new(9.2,(y+1)as f32,8.5),..r};
    assert!(world.set_armadillo_records(&[r,r2]));
    let feet=r.pos+Vec3::new(0.,0.,2.5);let d=r.pos+Vec3::new(0.,0.35,0.)-Player::new(feet).eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();
    state.mode=GameMode::Survival;
    state.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_SPIDER_EYE,8));
    state.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_BRUSH,1));
    state.inventory.slots[2]=Some(ItemStack::new(&items,ITEM_BRUSH,1));
    (world,PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state))
}
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let target=PathBuf::from(args.next().ok_or("use dot_qa_tatu_cria <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas pasta nova".into());}
    std::fs::create_dir(&target)?;
    let (world,player)=scene();let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;let loaded=load_game(&entry.save_path)?;
    prepared_save_identity::assert_legacy_or_persisted_seagrass(&original,81,&world,loaded.versao);let saved=loaded.player.unwrap();
    assert_eq!(saved.survival.inventory.count_item(ITEM_BRUSH),2);assert_eq!(saved.survival.inventory.count_item(ITEM_SPIDER_EYE),8);
    let mut mobs=Vec::new();assert!(armadillo::restore(&mut mobs,loaded.world.armadillo_records(),0));
    assert_eq!(mobs.len(),2);assert!(mobs.iter().all(|m|!m.armadillo_rolled()&&!m.is_juvenile()));
    let mut camera=Player::new(saved.pos);camera.yaw=saved.yaw;camera.pitch=saved.pitch;
    let(i,d)=nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).ok_or("tatu fora da mira")?;
    assert_eq!(mobs[i].id,ID);assert!(raycast(&loaded.world,camera.eye(),camera.look_dir(),6.).is_none_or(|h|h.distance>=d));
    assert_eq!(std::fs::read(entry.save_path)?,original);
    println!("GENERAL_ARMADILLO_BREED_PREPARE_OK adults=2 brushes=2 eyes=8 reach=1 version=81 reopened=1 source_unchanged=1");Ok(())
}
