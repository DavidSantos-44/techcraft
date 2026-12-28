//! Real owner lifecycle proof only, no persisted owner index or admission.
use super::*;
use super::tests::{normal_fixture_with_seed,current,scope,limits};
use crate::{chunk::ChunkPos,ecossistema::{EcoWorld,ClienteEco,ECO_MOB_ID_BASE}};
fn re_open(a:&App)->Box<App>{
    let e=a.current_world.clone().unwrap();let mut next=Box::new(App::build(AudioEngine::silent_for_test));
    next.current_world=Some(e.clone());next.load_save_from(&e.save_path).unwrap();
    next.screen=ShellScreen::Playing;next.loading=None;
    assert!(next.eco.is_none(),"CI must run with ECO development key off on cold open");
    next
}
fn export(a:&App,name:&str){
    if let Some(path)=std::env::var_os("TC_OWNER_LIFECYCLE_EXPORT"){
        let root=std::path::PathBuf::from(path);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::copy(&a.current_world.as_ref().unwrap().save_path,root.join(name)).unwrap();
    }
}
fn exact(a:&App)->Survey{
    let r=a.normal_egg_owner_survey();
    assert!(r.blockers.is_empty(),"unexpected owner blockers {:?}",r.blockers);r
}
#[test]
fn normal_egg_lifecycle_real_checkpoint_swap_residency_and_death(){
    let (_scratch,mut a)=normal_fixture_with_seed(197);
    let initial=exact(&a);let s=scope();
    let authority=Authority::fresh(s,limits(),&initial.census(s,1).unwrap(),&a.items,Coverage::AllOwners,[]).unwrap();
    let original_authority=authority.clone();
    assert_eq!(initial.mirror_count,2);
    let id=81;let cow=a.mobs.iter().position(|m|m.id==id).unwrap();
    a.mobs[cow].health=7.;a.mobs[cow].pos.x+=1.;
    let pig=a.inactive.iter_mut().find(|d|d.dimension==Dimension::Infernal).unwrap().mobs.iter_mut().find(|m|m.id==83).unwrap();pig.health=6.;
    let stale=a.normal_egg_owner_survey();
    for id in [81,83]{assert!(stale.blockers.iter().any(|b|b.key==Some(Key::Mob(id))&&b.why==Why::StaleMirror));}
    assert_eq!(stale.preflight(s,2,&authority,spawn_egg::COW,Key::Mob(313),Dimension::Overworld),Err(core::Rejected::Incomplete));
    // Actual swap carries both native vector and its archive with owner.
    a.swap_to_dimension(Dimension::Infernal);assert_eq!(a.world.dimension,Dimension::Infernal);
    assert!(a.mobs.iter().any(|m|m.id==83&&m.health==6.));
    let parked=a.normal_egg_owner_survey();
    assert!(parked.blockers.iter().any(|b|b.dim==Dimension::Overworld&&b.key==Some(Key::Mob(81))&&b.why==Why::StaleMirror));
    assert!(parked.blockers.iter().any(|b|b.dim==Dimension::Infernal&&b.key==Some(Key::Mob(83))&&b.why==Why::StaleMirror));
    // Normal existing checkpoint refreshes both projections, no special
    // save invoked by any survey; prior mutable mismatch was real.
    assert!(a.save_game(),"{}",a.error_message);
    let refreshed=exact(&a);assert!(refreshed.mirror_count>=2);
    assert_eq!(refreshed.bodies.get(&Key::Mob(81)).unwrap().dimension,Dimension::Overworld);
    assert_eq!(refreshed.bodies.get(&Key::Mob(83)).unwrap().dimension,Dimension::Infernal);
    export(&a,"ordinary.dvxl");
    let mut a=re_open(&a);
    assert_eq!(a.world.dimension,Dimension::Infernal);
    let cold=exact(&a);
    assert!(a.mobs.iter().any(|m|m.id==83&&m.health==6.));
    assert_eq!(cold.bodies.get(&Key::Mob(81)).unwrap().dimension,Dimension::Overworld);
    a.swap_to_dimension(Dimension::Overworld);
    assert_eq!(a.mobs.iter().filter(|m|m.id==81&&m.health==7.).count(),1);
    let cp=ChunkPos::from_world(8,8);
    // Cold inactive dimension has no resident chunk yet; its retained
    // body owner is nevertheless already visible in the census.
    assert!(!a.world.is_resident(crate::math::IVec3::new(8,220,8)));
    assert!(exact(&a).bodies.contains_key(&Key::Mob(81)));
    // Explicit disposable fixture residency transition, not a generation
    // or load requested by the read-only census.
    a.world.insert_chunk(crate::chunk::Chunk::new(cp));
    let resident=a.world.remove_chunk(cp).expect("real resident fixture chunk");
    let before=current(&a);let unloaded=exact(&a);
    assert!(unloaded.bodies.contains_key(&Key::Mob(81)));
    assert_eq!(before,current(&a));assert!(!a.world.is_resident(crate::math::IVec3::new(8,220,8)));
    a.world.insert_chunk(resident);
    assert!(a.world.is_resident(crate::math::IVec3::new(8,220,8)));
    let dupe=*a.mobs.iter().find(|m|m.id==81).unwrap();
    a.inactive.iter_mut().find(|d|d.dimension==Dimension::Final).unwrap().mobs.push(dupe);
    assert!(a.normal_egg_owner_survey().blockers.iter().any(|b|b.why==Why::DuplicateBody&&b.key==Some(Key::Mob(81))));
    a.inactive.iter_mut().find(|d|d.dimension==Dimension::Final).unwrap().mobs.pop();
    a.mobs.iter_mut().find(|m|m.id==81).unwrap().health=0.;
    let dead=a.normal_egg_owner_survey();assert!(!dead.bodies[&Key::Mob(81)].alive);
    assert!(dead.blockers.iter().any(|b|b.why==Why::StaleMirror&&b.key==Some(Key::Mob(81))));
    assert!(a.save_game(),"{}",a.error_message);
    let dead_checkpoint=exact(&a);
    assert!(!dead_checkpoint.bodies[&Key::Mob(81)].alive); // retained dead vector then real cold removes
    assert!(!a.world.farm_records().iter().any(|r|r.id==81));
    let a=re_open(&a);let cold=exact(&a);
    assert!(!cold.bodies.contains_key(&Key::Mob(81)));
    assert_eq!(cold.bodies.get(&Key::Mob(83)).unwrap().dimension,Dimension::Infernal);
    assert_eq!(authority,original_authority);
    println!("NORMAL_EGG_LIFECYCLE_OWNER_OK real_save2=1 real_cold2=1 active_inactive_swap2=1 stale_both_dimensions=1 checkpoint_exact=1 unloaded_owner_reserved=1 duplicate_refused=1 death_no_resurrection=1 authority_unchanged=1");
}
#[test]
fn normal_egg_lifecycle_worker_cached_save_and_dormant_cold(){
    let (_scratch,mut a)=normal_fixture_with_seed(197);
    let mut model=EcoWorld::new(a.base_seed);
    for x in 0..8{model.garantir_regiao((x,0));if model.animals().iter().any(|a|a.id&1==0){break}}
    let id=model.animals().iter().find(|a|a.id&1==0).unwrap().id;let text=model.save_text();
    a.eco=Some(ClienteEco::novo(a.base_seed,Some(&text)));
    let cached=a.normal_egg_owner_survey();
    assert!(cached.blockers.iter().any(|b|b.why==Why::EcoAsync));
    assert!(cached.reserved.contains(&Key::Mob(ECO_MOB_ID_BASE|id)));
    assert!(a.save_game(),"{}",a.error_message);
    let live=a.normal_egg_owner_survey();assert!(live.blockers.iter().any(|b|b.why==Why::EcoAsync));
    export(&a,"eco.dvxl");
    let path=a.current_world.as_ref().unwrap().save_path.clone();
    let saved=crate::save::game_from_bytes(&std::fs::read(path).unwrap()).unwrap();
    assert!(saved.ecossistema.is_some());
    let a=re_open(&a);
    let dormant=a.normal_egg_owner_survey();
    assert!(dormant.blockers.iter().any(|b|b.why==Why::EcoDormant));
    assert!(dormant.reserved.contains(&Key::Mob(ECO_MOB_ID_BASE|id)));
    assert_eq!(a.eco_texto,saved.ecossistema);
    println!("NORMAL_EGG_LIFECYCLE_ECO_OK actual_worker=1 cached_reserved=1 actual_save_poll_not_barrier=1 worker_still_refused=1 real_cold_dormant=1 dormant_reserved=1 no_auto_enrollment=1");
}
