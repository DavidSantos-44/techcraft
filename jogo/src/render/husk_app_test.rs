use super::*;
use crate::husk;
use std::path::PathBuf;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn arena()->App{
    let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(903);a.base_seed=903;
    a.screen=ShellScreen::Playing;a.eco=None;a.survival=SurvivalState::new();
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    for x in 1..=15{for z in 1..=15{a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=157{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    a
}
#[test]
fn husk_conversion_real_mob_app_save_reopen(){
    let mut a=arena();let p=Vec3::new(7.5,150.,7.5);
    a.player=Player::new(Vec3::new(12.5,150.,12.5));
    let mut m=Mob::new(MobKind::Husk,p,10301);m.health=4.;m.husk.wet=599;
    for x in 5..=9{for z in 5..=9{if x==5||x==9||z==5||z==9{for y in 150..=155{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::STONE);}}}}
    // Actual eye in water, enclosed basin, enough depth to cover the eye.
    for x in 6..=8 {for z in 6..=8 {for y in 150..=153{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::WATER);}}}
    assert!(crate::fluid::water_contains_point(&a.world,p+Vec3::new(0.,1.74,0.)));
    a.mobs.push(m);
    let _=crate::mobs::update_mobs(&mut a.mobs,&a.world,a.player.pos,false,1.,0.05);
    assert_eq!(a.mobs[0].kind,MobKind::Husk);assert_eq!(a.mobs[0].husk.converting,Some(300));
    assert!(!a.mobs[0].def().burns_in_day);
    let rows=husk::snapshot(&a.mobs);
    let dir=std::env::temp_dir().join(format!("tc-husk-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());let path=dir.join("mundo.dvxl");
    a.current_world=Some(WorldEntry{name:"QA husk".into(),slug:"qa-husk".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);
    let bytes=std::fs::read(&path).unwrap();assert_eq!(crate::save::save_version_of(&bytes),Some(103));
    let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();b.eco=None;
    assert_eq!(husk::snapshot(&b.mobs),rows);
    // Dry after starting should not stop conversion.
    for x in 6..=8 {for z in 6..=8 {for y in 150..=153{b.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    for _ in 0..300{
        let out=crate::mobs::update_mobs(&mut b.mobs,&b.world,b.player.pos,false,0.,0.05);
        assert_eq!(b.mobs[0].kind,MobKind::Husk);assert!(out.husk_converted.is_empty());
    }
    let out=crate::mobs::update_mobs(&mut b.mobs,&b.world,b.player.pos,false,0.,0.05);
    assert_eq!(b.mobs[0].kind,MobKind::Zombie);assert!(b.mobs[0].husk.converted);
    assert_ne!(b.mobs[0].id,m.id);assert_eq!(b.mobs[0].health,20.);assert!(b.mobs[0].def().burns_in_day);
    assert_eq!(out.husk_converted.len(),1);assert!(out.deaths.is_empty());
    let rows=husk::snapshot(&b.mobs);
    b.current_world=Some(WorldEntry{name:"QA husk".into(),slug:"qa-husk".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(b.save_game(),"{}",b.error_message);
    let mut c=App::build(AudioEngine::silent_for_test);c.load_save_in_preview_scope(&path,None).unwrap();assert_eq!(husk::snapshot(&c.mobs),rows);
    println!("HUSK_APP_OK water=1 dry_conversion=1 new_id=1 health=20 sound_event=1 save=103 reopens=2");
}
#[test]
fn husk_real_contact_carries_unarmed_source(){
    let a=arena();let p=Vec3::new(7.5,150.,7.5);
    let mut mobs=vec![Mob::new(MobKind::Husk,p,10301)];
    let out=crate::mobs::update_mobs(&mut mobs,&a.world,p,true,1.,0.05);
    assert!(out.player_damage>0.);assert_eq!(out.player_strikes.len(),1);assert!(out.player_strikes[0].husk_unarmed);
    assert_eq!(husk::hunger_ticks(true,true,Some(crate::phantom_attempt::java_regional_difficulty_at(crate::shell::Difficulty::Normal,0,Some(0)))),140);
    let mut shielded=out;shielded.filter_player_strikes(|_|true);
    assert!(shielded.player_strikes.is_empty());assert_eq!(shielded.player_damage,0.);
    println!("HUSK_CONTACT_OK unarmed=1 shield=0 normal_hunger_ticks=140");
}

#[test]
fn husk_app_effect_regional_clock_overrides_difficulty_fallback(){
    let mut a=arena();let p=Vec3::new(7.5,150.,7.5);
    let mut mobs=vec![Mob::new(MobKind::Husk,p,10301)];
    let out=crate::mobs::update_mobs(&mut mobs,&a.world,p,true,1.,0.05);
    assert!(out.player_damage>0.);
    // Sem relogio regional (jogo normal): fallback Normal = 14s.
    a.apply_husk_hunger(&out,3.);
    let e=a.survival.effects.iter().find(|e|e.kind==EffectKind::Hunger).unwrap();
    assert_eq!(e.amplifier,0);assert_eq!(e.remaining,14.);
    // Com relogio regional verificado (dia 0, Normal): 140 ticks = 7s.
    a.survival.effects=crate::alchemy::EffectSet::new();
    a.phantom_timing=Some(phantom_qa::TimingTrial::new(std::path::Path::new("husk-test-no-write"),
        Some((crate::phantom_attempt::JavaWorldClock::from_ticks(0,0),crate::phantom_attempt::JavaChunkOccupation::default()))));
    a.apply_husk_hunger(&out,0.);
    assert!(!a.survival.effects.has(EffectKind::Hunger));
    a.apply_husk_hunger(&out,3.);
    let e=a.survival.effects.iter().find(|e|e.kind==EffectKind::Hunger).unwrap();
    assert_eq!(e.amplifier,0);assert_eq!(e.remaining,7.);
    println!("HUSK_HUNGER_APP_OK fallback_normal=14 blocked=0 verified_ticks=140");
}

#[test]
fn husk_hunger_applies_in_normal_play_without_qa_clock(){
    // Jogo normal do David: phantom_timing e None (so existe na bancada
    // QA de relogio). O golpe desarmado do husk tem de aplicar Fome
    // mesmo assim: facil 7s, normal 14s, dificil 21s; pacifico nada.
    let p=Vec3::new(7.5,150.,7.5);
    for (difficulty,secs) in [(crate::shell::Difficulty::Easy,7.),
        (crate::shell::Difficulty::Normal,14.),(crate::shell::Difficulty::Hard,21.)]{
        let mut a=arena();a.settings.difficulty=difficulty;
        assert!(a.phantom_timing.is_none());
        let mut mobs=vec![Mob::new(MobKind::Husk,p,10301)];
        let out=crate::mobs::update_mobs(&mut mobs,&a.world,p,true,1.,0.05);
        assert!(out.player_damage>0.&&out.player_strikes[0].husk_unarmed);
        a.apply_husk_hunger(&out,3.);
        let e=a.survival.effects.iter().find(|e|e.kind==EffectKind::Hunger)
            .unwrap_or_else(||panic!("sem Fome em {difficulty:?} no jogo normal"));
        assert_eq!(e.amplifier,0);assert_eq!(e.remaining,secs,"{difficulty:?}");
    }
    // Pacifico: sem efeito. Escudo bloqueando (golpe filtrado) e dano
    // nao aplicado: sem efeito, mesmo no dificil.
    let mut a=arena();a.settings.difficulty=crate::shell::Difficulty::Peaceful;
    let mut mobs=vec![Mob::new(MobKind::Husk,p,10301)];
    let out=crate::mobs::update_mobs(&mut mobs,&a.world,p,true,1.,0.05);
    a.apply_husk_hunger(&out,3.);
    assert!(!a.survival.effects.has(EffectKind::Hunger));
    let mut a=arena();a.settings.difficulty=crate::shell::Difficulty::Hard;
    let mut shielded=out.clone();shielded.filter_player_strikes(|_|true);
    a.apply_husk_hunger(&shielded,3.);
    assert!(!a.survival.effects.has(EffectKind::Hunger));
    a.apply_husk_hunger(&out,0.);
    assert!(!a.survival.effects.has(EffectKind::Hunger));
    println!("HUSK_HUNGER_NORMAL_PLAY_OK easy=7 normal=14 hard=21 peaceful=0 shield=0 blocked=0");
}

#[cfg(feature="qa-husk-fresh-evidence")]
#[test]
fn husk_fresh_bound_app_creation_contact_and_reopen_unknown(){
    let root=std::env::temp_dir().join(format!("tc-husk-fresh-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let _clean=Scratch(root.clone());
    std::fs::write(root.join("qa-husk-fresh-root.txt"),b"TECHCRAFT QA HUSK FRESH ROOT 1\n").unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.husk_fresh_test_root=Some(root.clone());
    assert!(app.create_world_from_menu(&root.join("mundos"),"QA husk regional fresco",husk_fresh_qa::SEED,GameMode::Survival,None,None,false).unwrap());
    app.screen=ShellScreen::Playing;app.eco=None;
    let entry=app.current_world.clone().unwrap();assert!(app.phantom_timing.is_none());
    assert_eq!(app.husk_fresh_trial.as_ref().unwrap().duration(crate::shell::Difficulty::Normal,app.day.day_index,app.day.time_of_day),Some(140));
    assert_eq!(app.husk_fresh_trial.as_ref().unwrap().clock_observation(),None);
    let center=app.player.pos.block_pos()+IVec3::new(0,10,0);
    for x in -3..=3{for z in -3..=3{
        app.world.set_block_quiet(center+IVec3::new(x,-1,z),crate::block::STONE);
        for y in 0..=4{app.world.set_block_quiet(center+IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let p=Vec3::new(center.x as f32+0.5,center.y as f32,center.z as f32+0.5);
    app.player=Player::new(p);let mut mobs=vec![Mob::new(MobKind::Husk,p,10322)];
    let out=crate::mobs::update_mobs(&mut mobs,&app.world,p,true,1.,0.05);
    assert!(out.player_damage>0.&&out.player_strikes[0].husk_unarmed);
    for (difficulty,seconds)in [(crate::shell::Difficulty::Easy,0.),(crate::shell::Difficulty::Normal,7.),(crate::shell::Difficulty::Hard,14.)]{
        app.settings.difficulty=difficulty;app.survival.effects=crate::alchemy::EffectSet::new();
        app.apply_husk_hunger(&out,3.);
        let got=app.survival.effects.iter().find(|e|e.kind==EffectKind::Hunger).map_or(0.,|e|e.remaining);
        assert_eq!(got,seconds);
    }
    app.survival.effects=crate::alchemy::EffectSet::new();let mut shielded=out.clone();shielded.filter_player_strikes(|_|true);
    app.apply_husk_hunger(&shielded,3.);assert!(!app.survival.effects.has(EffectKind::Hunger));
    app.apply_husk_hunger(&out,0.);assert!(!app.survival.effects.has(EffectKind::Hunger));
    app.day.day_index=3;app.day.time_of_day=0.;app.apply_husk_hunger(&out,3.);assert!(!app.survival.effects.has(EffectKind::Hunger));
    assert!(app.save_game(),"{}",app.error_message);let bytes=std::fs::read(&entry.save_path).unwrap();
    let mut reopen=App::build(AudioEngine::silent_for_test);reopen.husk_fresh_test_root=Some(root.clone());reopen.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert!(reopen.husk_fresh_trial.is_some());assert!(reopen.phantom_timing.is_none());reopen.settings.difficulty=crate::shell::Difficulty::Hard;
    reopen.apply_husk_hunger(&out,3.);assert!(!reopen.survival.effects.has(EffectKind::Hunger));assert_eq!(std::fs::read(&entry.save_path).unwrap(),bytes);
    println!("HUSK_FRESH_BOUND_APP_OK created=1 contact=1 easy0_normal7_hard14=1 shield=0 no_damage=0 expiry=none reopened_unknown=1 source_unchanged=1");
}


#[cfg(feature="qa-husk-fresh-evidence")]
#[test]
fn husk_clock_observation_app_slices_pause_sleep_reopen_unknown(){
    let root=std::env::temp_dir().join(format!("tc-husk-clock-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let _clean=Scratch(root.clone());
    std::fs::write(root.join("qa-husk-fresh-root.txt"),b"TECHCRAFT QA HUSK FRESH ROOT 1\n").unwrap();
    std::fs::write(root.join("qa-husk-clock-root.txt"),b"TECHCRAFT QA HUSK CLOCK ROOT 1\n").unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.husk_fresh_test_root=Some(root.clone());
    assert!(app.create_world_from_menu(&root.join("mundos"),"QA husk regional fresco",husk_fresh_qa::SEED,GameMode::Survival,None,None,false).unwrap());
    app.screen=ShellScreen::Playing;app.eco=None;
    let entry=app.current_world.clone().unwrap();
    let observed=|a:&App|a.husk_fresh_trial.as_ref().unwrap().clock_observation();
    app.day.paused=false;
    assert_eq!(observed(&app),Some((0,0)));
    assert!(app.update_playing_frame(0.05));
    assert_eq!(observed(&app),Some((1,1)));
    app.screen=ShellScreen::Paused;
    assert!(!app.update_playing_frame(10.0));
    assert_eq!(observed(&app),Some((1,1)));
    app.screen=ShellScreen::Playing;
    app.day.paused=true;
    assert!(app.update_playing_frame(0.05));
    assert_eq!(observed(&app),Some((1,2)));
    app.day.paused=false;
    let bed=app.player.pos.block_pos()+IVec3::new(0,5,0);
    for x in -2..=2{for z in -2..=2{
        app.world.set_block_quiet(bed+IVec3::new(x,-1,z),crate::block::STONE);
        app.world.set_block_quiet(bed+IVec3::new(x,0,z),crate::block::AIR);
        app.world.set_block_quiet(bed+IVec3::new(x,1,z),crate::block::AIR);
        app.world.set_block_quiet(bed+IVec3::new(x,2,z),crate::block::AIR);
    }}
    assert!(crate::building::place_bed(&mut app.world,bed,0));
    app.day.time_of_day=0.25;app.mobs.clear();
    app.try_sleep_in_bed(bed);
    assert_eq!(observed(&app),Some((1,2)));
    app.day.time_of_day=0.75;
    app.try_sleep_in_bed(bed);
    assert_eq!(observed(&app),Some((24_000,2)));
    assert!(app.update_playing_frame(0.05));
    assert_eq!(observed(&app),Some((24_001,3)));
    // A duplicate callback must destroy, not silently restart, evidence.
    app.observe_husk_completed_slice();
    assert_eq!(observed(&app),None);
    // No invented history: do not serialize the diagnostic clock.
    assert!(app.save_game(),"{}",app.error_message);
    let bytes=std::fs::read(&entry.save_path).unwrap();
    let mut re=App::build(AudioEngine::silent_for_test);re.husk_fresh_test_root=Some(root.clone());
    re.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert!(re.husk_fresh_trial.is_some());
    assert_eq!(observed(&re),None);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),bytes);
    re.screen=ShellScreen::Playing;re.eco=None;
    assert!(re.update_playing_frame(0.05));
    assert_eq!(observed(&re),None);
    println!("HUSK_CLOCK_APP_OBSERVATION_OK slices=3 paused=1 daylight_off=1 denied_sleep=1 sleep=1 duplicate_refused=1 reopened_unknown=1 no_save_history=1");
}
