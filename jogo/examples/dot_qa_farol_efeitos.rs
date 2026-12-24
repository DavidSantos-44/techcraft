//! Disposable prepared scene for the Java pulse/effect overlap. This is not
//! an approval of the beacon screen: the selector is still QA transport.
use jogo_voxel::{
    alchemy::{EffectKind,PotionKind,PotionSpec,PotionVariant},beacon::{BeaconSelection,BeaconSecondary,BeaconState,beacon_level,covers_player},
    block::{AIR,BEACON,IRON_BLOCK,STONE,OAK_FENCE,GOLD_BLOCK},chunk::{ChunkPos,WORLD_HEIGHT},
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_MILK_BUCKET},
    math::{IVec3,Vec3},physics::Player,save::{save_game_extras,load_game,PlayerSave,SaveExtras},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World
};
use std::{collections::HashMap,path::PathBuf};
const SEED:u64=20261223;
const NAME:&str="QA farol e efeitos sobrepostos";
const SLUG:&str="qa-farol-e-efeitos-sobrepostos";
const POS:IVec3=IVec3::new(8,194,8);
const FLOOR:i32=190;
fn potion()->PotionSpec{PotionSpec{kind:PotionKind::Effect(EffectKind::Speed),variant:PotionVariant::Base,splash:false}}
pub fn scene()->(World,PlayerSave,HashMap<IVec3,BeaconState>){
    let mut world=World::new(SEED);
    let coords:Vec<_>=(0..=4).map(|cx|ChunkPos::from_world(cx*16+8,8)).collect();
    for cp in &coords{world.insert_chunk(generate_chunk(SEED,*cp));}
    // Flat, protected balcony: clear ordinary world blocks only in this
    // disposable scene. Gold floor at 61 marks the safe outside point.
    for x in 3..=72{for z in 5..=11{
        world.set_block_quiet(IVec3::new(x,FLOOR,z),if x==61{GOLD_BLOCK}else{STONE});
        for dy in 1..=6{let edge=x==3||x==72||z==5||z==11;
            world.set_block_quiet(IVec3::new(x,FLOOR+dy,z),if dy==1&&edge{OAK_FENCE}else{AIR});}
    }}
    for depth in 1..=4{for dx in -depth..=depth{for dz in -depth..=depth{
        world.set_block_quiet(POS+IVec3::new(dx,-depth,dz),IRON_BLOCK);
    }}}
    world.set_block_quiet(POS,BEACON);
    for y in POS.y+1..WORLD_HEIGHT{world.set_block_quiet(IVec3::new(POS.x,y,POS.z),AIR);}
    world.relight_positions(&coords);
    assert_eq!(beacon_level(&world,POS),4);
    let start=Vec3::new(14.5,(FLOOR+1)as f32,8.5);
    let outside=Vec3::new(61.5,(FLOOR+1)as f32,8.5);
    assert!(covers_player(4,POS,Player::new(start).aabb()));
    assert!(!covers_player(4,POS,Player::new(outside).aabb()));
    let items=ItemRegistry::new();let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
    survival.inventory.slots[0]=Some(ItemStack::new(&items,potion().item_id(),1));
    survival.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_MILK_BUCKET,1));
    let player=PlayerSave::new(start,-std::f32::consts::FRAC_PI_2,0.,start,survival);
    let state=BeaconState::selected(BeaconSelection{primary:EffectKind::Speed,secondary:BeaconSecondary::Upgrade});
    (world,player,HashMap::from([(POS,state)]))
}
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let target=PathBuf::from(args.next().ok_or("use dot_qa_farol_efeitos <pasta-nova>")?);
    if args.next().is_some(){return Err("somente pasta nova".into());}
    std::fs::create_dir(&target)?;
    let(world,player,beacons)=scene();
    let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,
        brewing:None,wither:None,beacons:Some(&beacons)};
    save_game_extras(&world,&player,&extras,&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;let got=load_game(&entry.save_path)?;
    prepared_save_identity::assert_legacy_or_persisted_seagrass(&original,83,&world,got.versao);assert_eq!(got.beacons,beacons);assert_eq!(beacon_level(&got.world,POS),4);
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.count_item(potion().item_id()),1);
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.count_item(ITEM_MILK_BUCKET),1);
    assert_eq!(std::fs::read(entry.save_path)?,original);
    println!("GENERAL_BEACON_EFFECTS_PREPARE_OK level=4 radius=50 walkway=1 potion=1 milk=1 version=83 source_unchanged=1");
    Ok(())
}
