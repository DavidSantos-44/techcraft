//! Tests only; preserve all current persistence and format decisions.
use super::*;
#[cfg(feature="qa-skeleton-egg-app")]
#[test]
fn normal_egg_architecture_farm_origin_scope_blockers(){
    use crate::{spawn_egg,spawn_egg_farm::{self,Site},mobs::{Mob,MobKind,update_mobs},math::{IVec3,Vec3},
        chunk::{Chunk,ChunkPos},block,slime_spawn::SchedulerRandom,survival::GameMode,dimension::Dimension};
    let reg=ItemRegistry::new();let seed=spawn_egg_profile::SEED+1;
    let mut w=World::new(seed);
    // Rabbit currently fails closed in unresolved Mountain source biome.
    let mut cp=None;
    for n in 0..64{let c=ChunkPos::new(n,0);let (x,z)=c.origin();
        if (4..9).all(|dx|crate::biome::biome_at(seed,x+dx,z+5)!=crate::biome::Biome::Mountains){cp=Some(c);break}
    }
    let cp=cp.unwrap();let(x,z)=cp.origin();w.insert_chunk(Chunk::new(cp));
    let egg_items=[spawn_egg::CHICKEN,spawn_egg::COW,spawn_egg::PIG,spawn_egg::RABBIT,spawn_egg::SHEEP];
    let mut mobs=Vec::new();
    let mut inv=crate::item::Inventory::new();
    for(i,item)in egg_items.into_iter().enumerate(){
        let at=IVec3::new(x+4+i as i32,219,z+5);w.set_block_quiet(at,block::STONE);
        inv.slots[0]=Some(ItemStack::new(&reg,item,1));let mut rng=SchedulerRandom::direct_reference_seed(73+i as u64);
        let r=spawn_egg_farm::use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:at,face:IVec3::new(0,1,0)},51+2*i as u64,0,256,&mut rng).unwrap();
        assert!(r.consumed&&!r.baby);assert!(inv.held().is_none());
        assert!(mobs.last().is_some_and(|m|m.egg_spawned()&&m.farm_kept));
    }
    let rows=crate::farm_save::snapshot(&mobs,0);assert_eq!(rows.len(),5);
    assert!(rows.iter().all(|r|matches!(r.extra,Some(crate::farm_save::FarmExtra::SpawnEgg|crate::farm_save::FarmExtra::SpawnEggRabbit{..}))));
    assert!(crate::farm_save::encode(&rows).unwrap().starts_with(b"FAR5"));
    let cow=*mobs.iter().find(|m|m.kind==MobKind::Cow).unwrap();
    let mut pair=vec![cow,Mob::new(MobKind::Cow,cow.pos,91)];
    let _=update_mobs(&mut pair,&w,cow.pos+Vec3::new(1000.,0.,0.),false,-1.,0.05);
    assert_eq!(pair.len(),1);assert_eq!(pair[0].id,cow.id); // farm retention, not source proof
    let p=PlayerSave::new(cow.pos,0.,0.,cow.pos,SurvivalState::new());
    assert!(w.set_farm_records(&rows).is_ok());
    // Kernel alone admits arbitrary seed, but ordinary persistence refuses
    // both body-only and stack-only selected claims, without a normal origin.
    assert!(game_to_bytes(&w,Some(&p),&HashMap::new()).is_empty());
    let empty=World::new(seed);let plain=game_to_bytes(&empty,Some(&p),&HashMap::new());assert!(!plain.is_empty());
    let mut p_item=p.clone();p_item.survival.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::COW,1));
    assert!(game_to_bytes(&empty,Some(&p_item),&HashMap::new()).is_empty());
    // Existing plain ordinary farm record still persists as before.
    let mut ordinary=World::new(seed);let mut m=Mob::new(MobKind::Cow,cow.pos,93);m.farm_kept=true;
    assert!(ordinary.set_farm_records(&crate::farm_save::snapshot(&[m],0)).is_ok());
    let old=game_to_bytes(&ordinary,Some(&p),&HashMap::new());assert!(!old.is_empty());
    assert_eq!(game_from_bytes(&old).unwrap().world.farm_records()[0].extra,None);
    // Current SEG1 validates exact canonical rows + room seed, NOT these
    // five body IDs against use_counter. This is intentional existing QA
    // compatibility, and proves why no automatic normal migration.
    let mut qa=World::new(spawn_egg_profile::SEED);assert!(qa.set_farm_records(&rows).is_ok());
    assert_eq!(p.survival.use_counter,0);
    let signed=game_to_bytes(&qa,Some(&p),&HashMap::new());assert_eq!(save_version_of(&signed),Some(spawn_egg_profile::VERSION));
    let cold=game_from_bytes(&signed).unwrap();assert_eq!(cold.world.farm_records(),rows);
    assert_eq!(cold.player.unwrap().survival.use_counter,0);
    assert!(rows.iter().all(|r|r.id<100)); // actual non-counter IDs, not source-issued origin tokens
    let mut restored=Vec::new();crate::farm_save::restore(&mut restored,&cold.world.farm_records(),0);
    assert_eq!(restored.len(),5);assert!(restored.iter().all(|m|m.farm_kept&&m.egg_spawned()));
    assert_eq!(qa.dimension,Dimension::Overworld);
    println!("NORMAL_EGG_ARCH_FARM_BLOCKER_OK kernel_arbitrary_seed=5 farm_retention=1 normal_row_refused=1 normal_stack_refused=1 ordinary_farm_unchanged=1 SEG1_counter_zero_low_ids=5");
}

#[cfg(feature="qa-skeleton-egg-app")]
#[test]
fn normal_egg_architecture_equine_carrier_provenance_blocker(){
    use crate::{horse::HorseFleet,math::{Vec3,IVec3},chunk::{Chunk,ChunkPos},block,spawn_egg,
        native_world_clock::Clock,save::equine_egg_profile as profile};
    let reg=ItemRegistry::new();let seed=profile::SEED;
    let mut w=World::new(seed);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let at=IVec3::new(8,219,8);w.set_block_quiet(at,block::STONE);
    assert!(crate::native_world_clock::prepare_ordinary_preview(&mut w,Clock::from_parts(6000,0,0,false).unwrap()));
    let pos=Vec3::new(8.5,220.,10.5);let mut p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    p.survival.use_counter=1;
    let mut f=HorseFleet::new(seed);
    let id=profile::minted_id(1).unwrap();
    assert!(f.admit_selected_skeleton_egg(&w,at,IVec3::new(0,1,0),id,||Some(0.25),||0.5).is_some());
    assert!(w.replace_equine_fleet_archives(f.records(),f.native_archive(),&f.equine_archive(&reg).unwrap(),&reg));
    // Last selected egg already consumed; no unrecognized item left over.
    assert!(p.survival.inventory.slots.iter().flatten().all(|s|s.item!=spawn_egg::SKELETON_HORSE));
    let actual={let _guard=profile::begin_room_write().unwrap();game_to_bytes(&w,Some(&p),&HashMap::new())};
    assert_eq!(save_version_of(&actual),Some(profile::VERSION));
    let cold=game_from_bytes(&actual).unwrap();assert!(profile::valid_scope(&cold));
    // Negative test against two synthetic scratch envelopes, not a
    // migration or conversion. Existing G81 rejects both missing scopes.
    fn scratch_inner(b:&[u8])->Vec<u8>{
        let f=b.len()-16;let n=u32::from_le_bytes(b[f..f+4].try_into().unwrap())as usize;
        let mut inner=b[..f-n].to_vec();inner[4..8].copy_from_slice(&b[f+4..f+8]);inner.extend(crc32(&inner).to_le_bytes());inner
    }
    let one=scratch_inner(&actual);assert_eq!(save_version_of(&one),Some(u32::from_le_bytes(*b"EQE1")));
    assert!(game_from_bytes(&one).is_err());
    let two=scratch_inner(&one);assert_eq!(save_version_of(&two),Some(u32::from_le_bytes(*b"EQC1")));
    assert!(game_from_bytes(&two).is_err()); // current G81 seed scope
    // Old EQC1 reader predates this outer authority, and the native body
    // itself has no origin marker. Separate historical-reader diagnostic.
    if let Some(root)=std::env::var_os("TECHCRAFT_NORMAL_EGG_ARCH_WITNESS"){
        let root=std::path::PathBuf::from(root);std::fs::create_dir_all(&root).unwrap();
        for (name,bytes)in [("positive.ege1",actual),("missing-outer.eqe1",one),("missing-both.eqc1",two)]{std::fs::write(root.join(name),bytes).unwrap();}
    }
    assert!(game_to_bytes(&w,Some(&p),&HashMap::new()).is_empty());
    println!("NORMAL_EGG_ARCH_EQUINE_BLOCKER_OK actual_signed_EGE1=1 last_egg_absent=1 current_one_two_missing_refused=2 unsigned_writer_refused=1 inner_EQC1_has_no_origin=1");
}

#[cfg(not(feature="qa-skeleton-egg-app"))]
#[test]
fn normal_egg_architecture_historical_eqc_reader_origin_gap(){
    let Some(root)=std::env::var_os("TECHCRAFT_NORMAL_EGG_ARCH_WITNESS")else{return;};
    let root=std::path::PathBuf::from(root);
    let actual=std::fs::read(root.join("positive.ege1")).unwrap();let one=std::fs::read(root.join("missing-outer.eqe1")).unwrap();
    assert!(game_from_bytes(&actual).is_err()&&game_from_bytes(&one).is_err());
    let two=std::fs::read(root.join("missing-both.eqc1")).unwrap();assert_eq!(save_version_of(&two),Some(u32::from_le_bytes(*b"EQC1")));
    let g=game_from_bytes(&two).expect("historical carrier lacks signed origin marker");
    assert_eq!(g.world.horse_records().len(),1);assert_eq!(g.world.equine_archive().len(),1);
    assert_eq!(g.world.equine_archive()[0].species,crate::equine_cargo::Species::Skeleton);
    assert_eq!(g.world.horse_records()[0].id,0xe1510001);
    println!("NORMAL_EGG_ARCH_OLD_READER_GAP_OK outer_versions_refused=2 unmarked_inner_accepted=1 historical_EQC1_needs_carrier_marker=1");
}
