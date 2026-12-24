use super::*;
use crate::regional_clock_qa::app as clock;
struct Scratch(std::path::PathBuf);
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn root(label:&str)->Scratch{
    let p=std::env::temp_dir().join(format!("tc-regional-app-{label}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&p).unwrap();std::fs::write(p.join(clock::ROOT_MARKER),clock::ROOT_MAGIC).unwrap();Scratch(p)
}
fn arena(app:&mut App)->IVec3{
    let base=app.player.pos.block_pos();let center=IVec3::new(base.x, (base.y+10).min(220),base.z);
    for x in -3..=3{for z in -3..=3{
        app.world.set_block_quiet(center+IVec3::new(x,-1,z),STONE);
        for y in 0..=4{app.world.set_block_quiet(center+IVec3::new(x,y,z),crate::block::AIR);}
    }}
    app.player=Player::new(Vec3::new(center.x as f32+0.5,center.y as f32,center.z as f32+0.5));
    app.mobs.clear();app.settings.difficulty=crate::shell::Difficulty::Peaceful;app.eco=None;app.loading=None;app.screen=ShellScreen::Playing;
    assert!(app.regional_clock_frame_ready());center
}
fn make(root:&Path)->App{
    let mut app=App::build(AudioEngine::silent_for_test);app.regional_clock_test_root=Some(root.to_owned());
    assert!(app.create_world_from_menu(&root.join("mundos"),"QA relogio regional app",clock::SEED,GameMode::Survival,None,None,false).unwrap(),"{}",app.error_message);
    assert_eq!(app.current_world.as_ref().unwrap().slug,clock::SLUG);
    assert_eq!(stats(&app),(0,0,0,0,1.0,0));arena(&mut app);app
}
fn stats(app:&App)->(u64,u64,u32,u8,f32,usize){app.regional_clock_session.as_ref().expect("clock session").stats()}
#[test]
fn regional_clock_app_partitions_sleep_dimensions_and_reopen(){
    let ra=root("a");let rb=root("b");let mut a=make(&ra.0);let mut b=make(&rb.0);
    for _ in 0..20{a.update(0.05);}for _ in 0..60{b.update(1.0/60.0);}
    assert_eq!(stats(&a),(20,20,0,0,1.0,3));assert_eq!(stats(&a),stats(&b));
    let before=stats(&a);
    // Actual update entry must not publish clock ticks in paused/menu/loading.
    for screen in [ShellScreen::Paused,ShellScreen::Title,ShellScreen::Loading]{a.screen=screen;a.update(0.05);assert_eq!(stats(&a),before);}
    a.screen=ShellScreen::Playing;let old=a.player.pos;
    a.player.pos=Vec3::new(800_000.,150.,800_000.);assert!(!a.regional_clock_frame_ready());a.update(0.05);assert_eq!(stats(&a),before);a.player=Player::new(old);
    let center=arena(&mut a);let bed=center+IVec3::new(1,0,1);assert!(place_bed(&mut a.world,bed,0));
    a.day.time_of_day=0.25;a.try_sleep_in_bed(bed);assert_eq!(stats(&a),before);
    a.day.time_of_day=0.75;a.mobs.push(Mob::new(MobKind::Zombie,a.player.pos,88));a.try_sleep_in_bed(bed);assert_eq!(stats(&a),before);
    a.mobs.clear();a.try_sleep_in_bed(bed);assert_eq!(stats(&a),(24_000,20,0,1,0.75,3));
    // Real dimension state swap, not copying/resetting a second clock.
    for (i,dim) in [Dimension::Infernal,Dimension::Final,Dimension::Overworld].into_iter().enumerate(){
        a.swap_to_dimension(dim);assert_eq!(a.world.dimension,dim);assert_eq!(stats(&a).1,20+i as u64);
        arena(&mut a);a.update(0.05);assert_eq!(stats(&a),(24_001+i as u64,21+i as u64,0,1,0.75,3));
    }
    // Partial logical tick persists, not rounded from the solar phase.
    a.update(0.025);let partial=stats(&a);assert_eq!(partial,(24_003,23,500000007,1,0.75,3));
    let entry=a.current_world.clone().unwrap();assert!(a.save_game(),"{}",a.error_message);
    let cap=entry.dir.join("regional-app.rtc");let native=std::fs::read(&entry.save_path).unwrap();let capsule=std::fs::read(&cap).unwrap();
    assert!(save::game_from_bytes(&native).is_ok()); // ordinary native reader, no new version
    let mut reopen=App::build(AudioEngine::silent_for_test);reopen.regional_clock_test_root=Some(ra.0.clone());reopen.current_world=Some(entry.clone());
    reopen.load_save_in_preview_scope(&entry.save_path,None).unwrap();assert_eq!(stats(&reopen),partial);
    reopen.screen=ShellScreen::Playing;reopen.loading=None;reopen.eco=None;reopen.settings.difficulty=crate::shell::Difficulty::Peaceful;
    assert!(reopen.regional_clock_frame_ready());reopen.update(0.025);assert_eq!(stats(&reopen),(24_004,24,0,1,0.75,3));
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),native);assert_eq!(std::fs::read(&cap).unwrap(),capsule); // load only, byte exact
    // A native world with same seed from the other fresh scene is not this checkpoint.
    let foreign=std::fs::read(&b.current_world.as_ref().unwrap().save_path).unwrap();assert_ne!(foreign,native);
    std::fs::write(&entry.save_path,&foreign).unwrap();let mut denied=App::build(AudioEngine::silent_for_test);denied.regional_clock_test_root=Some(ra.0.clone());
    assert!(denied.load_save_in_preview_scope(&entry.save_path,None).is_err());assert!(denied.regional_clock_session.is_none());assert_eq!(std::fs::read(&entry.save_path).unwrap(),foreign);
    std::fs::write(&entry.save_path,&native).unwrap();std::fs::remove_file(&cap).unwrap();
    assert!(denied.load_save_in_preview_scope(&entry.save_path,None).is_err());assert!(denied.regional_clock_session.is_none());
    std::fs::write(&cap,&capsule).unwrap();denied.load_save_in_preview_scope(&entry.save_path,None).unwrap();assert_eq!(stats(&denied),partial);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),native);assert_eq!(std::fs::read(&cap).unwrap(),capsule);
    // Outside the authorized root the same native save is just ordinary;
    // no clock is reconstructed from its DayCycle or capsule path.
    let mut normal=App::build(AudioEngine::silent_for_test);normal.load_save_in_preview_scope(&entry.save_path,None).unwrap();assert!(normal.regional_clock_session.is_none());
    println!("REGIONAL_APP_BRIDGE_OK frame20=20 frame60=20 pause_menu_loading=3 unloaded=1 sleep_refused=2 sleep_day_only=1 dimension_swaps=3 moon_phase=1 fractional_reopens=2 native_same=1 foreign_refused=1 missing_refused=1 normal_off=1 unknown_dimensions=3");
}

#[test]
fn regional_clock_app_dead_frame_never_publishes_tick(){
    let root=root("dead");let mut app=make(&root.0);app.update(0.05);let before=stats(&app);
    app.survival.health=0.;assert!(!app.regional_clock_frame_ready());app.update(0.05);
    assert_eq!(stats(&app),before);assert_eq!(app.screen,ShellScreen::Death);
    println!("REGIONAL_APP_DEAD_FRAME_OK dead_refused=1 prior_tick_retained=1 death_screen=1");
}
