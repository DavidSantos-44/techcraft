//! Candidate only: ZombieHorse native body prerequisite. No registered
//! item, App use, egg debit, natural spawn, or new origin/save schema.
use super::*;
use crate::{spawn_egg::{self,source_catalog},save::{self,PlayerSave,equine_egg_profile as profile},
    survival::{SurvivalState,GameMode},spawn_egg_farm::{ray_site,Site},native_world_clock::Clock};
const KEY:&str="zombie_horse_spawn_egg";
const TINT:[u32;2]=[3232308,9945732];
const ORDER:u8=75;

fn new_world(seed:u64)->World{
    let mut w=World::new(seed);w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    w.set_block_quiet(IVec3::new(8,219,8),GRASS);
    w.set_block_quiet(IVec3::new(12,219,8),GRASS);
    w
}
#[test]
fn zombie_horse_egg_preflight_native_body_and_cold_eqc1(){
    let reg=ItemRegistry::new();
    let fact=source_catalog::find(KEY).unwrap();
    assert_eq!(fact.tint,TINT);assert_eq!(fact.creative,Some(ORDER));
    assert!(!spawn_egg::catalog().any(|e|e.key.strip_prefix("item.minecraft.")==Some(KEY)));
    let mut w=new_world(98765);let at=IVec3::new(8,219,8);let up=IVec3::new(0,1,0);
    assert_eq!(ray_site(&w,&[],GameMode::Survival,Vec3::new(8.5,222.5,8.5),Vec3::new(0.,-1.,0.)),Ok(Site::Block{clicked:at,face:up}));
    let mut f=HorseFleet::new(w.seed);
    let before_chunks=w.chunk_count();
    let mut draws=[0.25,0.5,0.75].into_iter();let mut yaw_count=0;
    let body=f.admit_selected_undead_egg(&w,at,up,101,Species::Zombie,||{yaw_count+=1;Some(0.25)},||draws.next().unwrap()).unwrap();
    assert_eq!(yaw_count,1);assert!(draws.next().is_none());
    assert_eq!(body.id,101);assert_eq!(body.pos,Vec3::new(8.5,220.,8.5));assert_eq!(body.health,15.);
    assert!(!body.tamed&&!body.saddled&&body.armor.is_none());assert_eq!(body.temper,0);
    assert_eq!(f.equine(101).unwrap().species(),Species::Zombie);
    let native=f.native_record(101).unwrap();assert_eq!(native.life,Life::default());
    assert_eq!(native.attributes.health,15.);assert_eq!(native.attributes.movement_speed,SPEED);
    let mut ds=[0.25,0.5,0.75].into_iter();assert_eq!(native.attributes.jump_strength,source::generate_jump(||ds.next().unwrap()).unwrap());
    assert_eq!(f.body_for(&body),vehicle::body(body.pos,HALF_WIDTH,BODY_HEIGHT));
    assert_eq!(w.chunk_count(),before_chunks);
    let original=f.records().to_vec();let before=f.native_archive();let variants=f.equine_archive(&reg).unwrap();
    // No source RNG on unsupported geometry, duplicate identity, species.
    assert!(f.admit_selected_undead_egg(&w,at,up,101,Species::Zombie,||panic!("duplicate"),||panic!("duplicate")).is_none());
    assert!(f.admit_selected_undead_egg(&w,at,up,102,Species::Donkey,||panic!("species"),||panic!("species")).is_none());
    assert!(f.admit_selected_undead_egg(&w,at,IVec3::new(1,0,0),102,Species::Zombie,||panic!("side"),||panic!("side")).is_none());
    assert!(f.admit_selected_undead_egg(&w,IVec3::new(16,219,8),up,102,Species::Zombie,||panic!("unknown"),||panic!("unknown")).is_none());
    assert!(f.admit_selected_undead_egg(&w,at,up,102,Species::Zombie,||Some(1.),||panic!("bad yaw")).is_none());
    w.set_block_quiet(IVec3::new(9,220,8),crate::block::STONE);
    assert!(f.admit_selected_undead_egg(&w,at,up,102,Species::Zombie,||panic!("sweep obstruction"),||panic!("obstruction")).is_none());
    w.set_block_quiet(IVec3::new(9,220,8),crate::block::AIR);
    assert!(f.admit_selected_undead_egg(&w,at,up,102,Species::Zombie,||Some(0.25),||f64::NAN).is_none());
    assert_eq!(f.records(),original);assert_eq!(f.native_archive(),before);assert_eq!(f.equine_archive(&reg).unwrap(),variants);
    #[cfg(feature="qa-skeleton-trap-links")] assert!(f.trap_mounts.is_empty());
    #[cfg(feature="qa-skeleton-trap-profile")] assert!(f.trap_motion.is_empty());
    assert!(w.replace_equine_fleet_archives(f.records(),f.native_archive(),&variants,&reg));
    let bytes=save::game_to_bytes(&w,None,&std::collections::HashMap::new());
    assert_eq!(save::save_version_of(&bytes),Some(u32::from_le_bytes(*b"EQC1")));
    let cold=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(cold.world.horse_records(),original);assert_eq!(cold.world.equine_archive(),variants);
    let mut loaded=HorseFleet::new(w.seed);
    assert!(loaded.restore(cold.world.horse_records()));assert!(loaded.restore_native(cold.world.horse_life_archive().cloned()));
    assert!(loaded.restore_equine_archive(cold.world.equine_archive(),&reg));
    assert_eq!(loaded.records(),original);assert_eq!(loaded.native_archive(),before);assert_eq!(loaded.equine_archive(&reg).unwrap(),variants);
    assert_eq!(loaded.equine(101).unwrap().species(),Species::Zombie);
    if let Some(path)=std::env::var_os("TECHCRAFT_EQC_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("ZOMBIE_HORSE_EGG_PREFLIGHT_OK source75=1 native_variant=1 actual_ray=1 exact_adult_attributes=1 yaw_draw=1 jump_draws=3 refusals=7 no_trap=1 exact_EQC1_cold=1 no_registration=1");
}
#[test]
fn zombie_horse_egg_preflight_signed_origin_mixed_refused(){
    let reg=ItemRegistry::new();let mut w=new_world(profile::SEED);
    let clock=Clock::from_parts(6000,0,0,false).unwrap();
    assert!(crate::native_world_clock::prepare_ordinary_preview(&mut w,clock));
    let pos=Vec3::new(8.5,220.,11.5);let mut p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    let mut f=HorseFleet::new(w.seed);
    let a=profile::minted_id(1).unwrap();let b=profile::minted_id(2).unwrap();
    let up=IVec3::new(0,1,0);let at=IVec3::new(8,219,8);
    assert!(f.admit_selected_skeleton_egg(&w,at,up,a,||Some(0.25),||0.5).is_some());
    assert!(w.replace_equine_fleet_archives(f.records(),f.native_archive(),&f.equine_archive(&reg).unwrap(),&reg));
    p.survival.use_counter=1;p.survival.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::SKELETON_HORSE,2));
    let prior={let _scope=profile::begin_room_write().unwrap();save::game_to_bytes(&w,Some(&p),&std::collections::HashMap::new())};
    assert_eq!(save::save_version_of(&prior),Some(profile::VERSION));
    assert!(profile::valid_scope(&save::game_from_bytes(&prior).unwrap()));
    // Actual native zombie horse row, minted second ID but no matching
    // positive signed origin type. Existing skeleton room must reject.
    assert!(f.admit_selected_undead_egg(&w,IVec3::new(12,219,8),up,b,Species::Zombie,||Some(0.5),||0.5).is_some());
    assert!(w.replace_equine_fleet_archives(f.records(),f.native_archive(),&f.equine_archive(&reg).unwrap(),&reg));
    p.survival.use_counter=2;
    let failed={let _scope=profile::begin_room_write().unwrap();save::game_to_bytes(&w,Some(&p),&std::collections::HashMap::new())};
    assert!(failed.is_empty());
    assert!(save::game_to_bytes(&w,Some(&p),&std::collections::HashMap::new()).is_empty());
    let old=save::game_from_bytes(&prior).unwrap();assert_eq!(old.world.horse_records().len(),1);
    assert_eq!(old.world.equine_archive()[0].species,Species::Skeleton);
    assert_eq!(old.player.unwrap().survival.use_counter,1);
    println!("ZOMBIE_HORSE_EGG_ORIGIN_BLOCKER_OK existing_EGE1=1 actual_mixed_zombie_refused=1 unsigned_refused=1 prior_unchanged=1 no_new_schema=1");
}
