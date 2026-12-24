//! Disposable first wolf domesticaton scene: no original player world is read.
use jogo_voxel::{
    block::{AIR,DIRT,GRASS,OAK_FENCE},chunk::{ChunkPos,WORLD_HEIGHT},
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_BONE},
    math::{IVec3,Vec3},mobs::nearest_mob_hit,physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,wolf::{self,WolfRecord},
};
use std::{collections::HashMap,path::PathBuf};
pub const NAME:&str="QA lobo e domesticação";
pub const SLUG:&str="qa-lobo-e-domesticacao";
pub const SEED:u64=20261224;
pub const WOLF_ID:u64=(1<<63)|401;

pub fn scene()->(World,PlayerSave){
    let cp=ChunkPos::from_world(8,8);let mut world=World::new(SEED);world.insert_chunk(generate_chunk(SEED,cp));
    let y=(1..=14).flat_map(|z|(1..=14).map(move|x|(x,z))).map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+6<WORLD_HEIGHT);
    for z in 1..=14{for x in 1..=14{
        let ground=world.surface_height(x,z);
        for h in ground+1..y{world.set_block_quiet(IVec3::new(x,h,z),DIRT);}
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=5{
            let b=if dy==1&&(x==1||x==14||z==1||z==14){OAK_FENCE}else{AIR};
            world.set_block_quiet(IVec3::new(x,y+dy,z),b);
        }
    }}
    world.relight_positions(&[cp]);
    let wolf=WolfRecord{id:WOLF_ID,rng:9,pos:Vec3::new(8.5,(y+1)as f32,8.5),yaw:0.,health:wolf::WILD_HEALTH,anger:0.,tamed:false,sitting:false,collar:jogo_voxel::dye_palette::DyeColor::Red,variant:jogo_voxel::wolf_variant::WolfVariant::Pale,armor:None};
    assert!(world.set_wolf_records(&[wolf]));
    let feet=wolf.pos+Vec3::new(0.,0.,2.5);
    let d=wolf.pos+Vec3::new(0.,0.4,0.)-Player::new(feet).eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    state.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_BONE,12));
    (world,PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state))
}

#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let target=PathBuf::from(args.next().ok_or("use dot_qa_lobo <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&target)?;
    let (world,player)=scene();
    let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;let loaded=load_game(&entry.save_path)?;
    prepared_save_identity::assert_legacy_or_persisted_seagrass(&original,76,&world,loaded.versao);let saved=loaded.player.unwrap();
    assert_eq!(saved.survival.inventory.count_item(ITEM_BONE),12);
    let mut mobs=Vec::new();assert!(wolf::restore(&mut mobs,loaded.world.wolf_records()));
    assert_eq!(mobs.len(),1);assert!(mobs[0].wolf_can_tame());
    let mut camera=Player::new(saved.pos);camera.yaw=saved.yaw;camera.pitch=saved.pitch;
    let (i,d)=nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).ok_or("lobo fora da mira")?;
    assert_eq!(mobs[i].id,WOLF_ID);assert!(raycast(&loaded.world,camera.eye(),camera.look_dir(),6.).is_none_or(|h|h.distance>=d));
    assert_eq!(std::fs::read(entry.save_path)?,original);
    println!("GENERAL_WOLF_PREPARE_OK adult=1 bones=12 reach=1 version=76 reopened=1 source_unchanged=1");
    Ok(())
}
