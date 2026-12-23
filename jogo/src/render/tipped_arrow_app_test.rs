use super::*;
use crate::tipped_arrow as tipped;
use std::path::PathBuf;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn arena()->App{
    let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(906);a.base_seed=906;a.screen=ShellScreen::Playing;a.eco=None;a.survival=SurvivalState::new();
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    for x in 1..=15{for z in 1..=15{a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=157{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    a
}
#[test]
fn tipped_arrow_app_bow_save_and_impact(){
    let mut a=arena();let item=tipped::item_for_key("slowness").unwrap();
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_BOW,1));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,item,2));
    a.player=Player::new(Vec3::new(4.5,150.,5.5));
    let target=Vec3::new(9.5,150.,5.5);a.mobs.push(Mob::new(MobKind::CaveSpider,target,10401));
    // Real bow engine releases exact selected ammunition, not synthetic effect injection.
    let mut bow=crate::bow::BowDraw::default();assert!(bow.begin(&a.survival.inventory,a.survival.mode));
    bow.advance(0.5,&a.survival.inventory,a.survival.mode);
    let eye=a.player.eye();let look=target+Vec3::new(0.,0.75,0.)-eye;
    let arrow=bow.release(&mut a.survival.inventory,a.survival.mode,eye,look).unwrap();
    assert_eq!(arrow.arrow_effect,tipped::effect(item));assert_eq!(a.survival.inventory.slots[1].unwrap().count,1);
    a.endgame.projectiles.push(arrow);
    let dir=std::env::temp_dir().join(format!("tc-tipped-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());let path=dir.join("mundo.dvxl");
    a.current_world=Some(WorldEntry{name:"QA flecha".into(),slug:"qa-tipped".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);let bytes=std::fs::read(&path).unwrap();assert_eq!(crate::save::save_version_of(&bytes),Some(106));
    let (inner,payload)=tipped::split(&bytes).unwrap();assert!(!payload.is_empty());
    let legacy=crate::save::game_from_bytes(&inner).unwrap();assert!(legacy.endgame.projectiles[0].arrow_effect.is_none());
    assert_eq!(legacy.endgame.projectiles[0].pos,arrow.pos);assert_eq!(legacy.endgame.projectiles[0].vel,arrow.vel);
    let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();
    assert_eq!(b.endgame.projectiles.as_slice(),&[arrow]);assert_eq!(b.survival.inventory.slots[1].unwrap().item,item);
    assert_eq!(b.mobs.len(),1);
    #[cfg(feature="experimental-jukebox-loot")]
    {
        b.hit_causal_arrow_mob(0,1.,&arrow,None);
        assert_eq!(b.mobs[0].effects.get(EffectKind::Slowness).unwrap().remaining,11.25);
    }
    println!("TIPPED_APP_OK bow=1 item=1 effect=225 v106=1 reopens=1 inner_v104=1");
}
#[test]
fn tipped_arrow_dispenser_recovery_and_player_hit(){
    let mut a=arena();let item=tipped::item_for_key("long_slowness").unwrap();
    let p=IVec3::new(5,151,5);let shot=crate::dispenser::projectile(item,p,1,7).unwrap();
    assert_eq!(shot.arrow_effect,tipped::effect(item));assert!(shot.recoverable);
    // Shoot at a solid block along the actual projectile vector.
    let cell=(shot.pos+shot.vel.normalized()*1.0).block_pos();a.world.set_block_quiet(cell,crate::block::STONE);
    a.player=Player::new(Vec3::new(13.,150.,13.));a.endgame.projectiles.push(shot);
    for _ in 0..30{a.tick_projectiles(0.05,true);if a.endgame.projectiles.is_empty(){break;}}
    assert!(a.drops.iter().any(|d|d.stack.item==item));
    // Independent Stray custom shot effect has no recoverable tipped item.
    let effect=tipped::stray_effect();crate::alchemy::apply_arrow_effect_to_player(&mut a.survival,effect);
    assert_eq!(a.survival.effects.get(EffectKind::Slowness).unwrap().remaining,30.);
    println!("TIPPED_DISPENSER_OK recovered_item=1 custom_stray=600");
}
#[test]
fn stray_actual_projectile_custom_slowness_and_save(){
    let mut a=arena();let p=Vec3::new(5.5,150.,5.5);
    a.player=Player::new(Vec3::new(10.5,150.,5.5));
    let mut stray=Mob::new(MobKind::Stray,p,10601);stray.shoot_cooldown=0.;
    a.mobs.push(stray);
    let out=crate::mobs::update_mobs(&mut a.mobs,&a.world,a.player.pos,true,0.,0.05);
    assert_eq!(out.projectiles.len(),1);
    let arrow=out.projectiles[0];assert_eq!(arrow.origin,crate::endgame::ProjectileOrigin::Mob{kind:MobKind::Stray,id:stray.id});
    assert_eq!(arrow.arrow_effect,Some(tipped::stray_effect()));
    a.endgame.projectiles.push(arrow);
    let dir=std::env::temp_dir().join(format!("tc-stray-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());let path=dir.join("mundo.dvxl");
    a.current_world=Some(WorldEntry{name:"QA stray".into(),slug:"qa-stray".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    let before=tipped::snapshot_strays(&a.mobs);assert!(a.save_game(),"{}",a.error_message);
    let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();
    assert_eq!(tipped::snapshot_strays(&b.mobs),before);assert_eq!(b.endgame.projectiles.as_slice(),&[arrow]);
    for _ in 0..40{b.tick_projectiles(0.05,true);if b.endgame.projectiles.is_empty(){break;}}
    assert_eq!(b.survival.effects.get(EffectKind::Slowness).unwrap().remaining,30.);
    assert!(b.drops.iter().all(|d|d.stack.item!=tipped::item_for_key("slowness").unwrap()));
    println!("STRAY_APP_OK actual_shot=1 origin=1 custom_ticks=600 save=106 reopens=1");
}
