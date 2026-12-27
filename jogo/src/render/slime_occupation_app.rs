//! Actual new ordinary world/process probe for engine-active occupation.
use super::*;
pub fn occupation_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-occupation-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT OCCUPATION DISPOSABLE 1\n"){return Err("Disposable marker required".into());}
    let worlds=root.join("mundos");if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("occupation-audio.cfg"))));
    if !a.create_world_with_proof(&worlds,"Ordinary occupation",199,GameMode::Creative,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("World absent")?;
    assert!(a.world.engine_occupation.as_ref().is_some_and(|s|s.known()&&s.records().is_empty()));
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),0);
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;
    let p=a.player.pos.block_pos();let center=ChunkPos::from_world(p.x,p.z);
    assert!(a.streamer.is_active(center)&&a.world.chunk(center).is_some());
    a.update(0.02);assert_eq!(a.native_clock.unwrap().simulated_ticks(),0);
    assert!(a.world.engine_occupation.as_ref().unwrap().records().is_empty());
    a.update(0.03);assert_eq!(a.native_clock.unwrap().simulated_ticks(),1);
    let ledger=a.world.engine_occupation.as_ref().unwrap();
    assert_eq!(ledger.at(center,&a.world,&a.streamer),Some(1));let before=ledger.records();assert!(!before.is_empty());
    a.screen=ShellScreen::Paused;a.update(0.1);
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),1);assert_eq!(a.world.engine_occupation.as_ref().unwrap().records(),before);
    a.screen=ShellScreen::Playing;
    a.swap_to_dimension(Dimension::Infernal);a.reset_streaming_around_player();assert_eq!(a.world.dimension,Dimension::Infernal);assert!(a.world.engine_occupation.is_none());
    a.update(0.05);assert_eq!(a.native_clock.unwrap().simulated_ticks(),2);
    let ow=a.inactive.iter().find(|d|d.dimension==Dimension::Overworld).unwrap();
    let ledger=ow.world.engine_occupation.as_ref().unwrap();assert_eq!(ledger.records(),before);assert_eq!(ledger.sampled_ticks(),2);
    assert!(a.save_game(),"{}",a.error_message);
    let witness=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(crate::save::save_version_of(&witness),Some(u32::from_le_bytes(*b"OCC1")));
    let open=||->Result<Box<App>,String>{
        let mut b=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("occupation-audio.cfg"))));
        b.current_world=Some(entry.clone());b.load_save_from(&entry.save_path)?;b.eco=None;b.eco_texto=None;b.screen=ShellScreen::Playing;Ok(b)
    };
    drop(a);let mut a=open()?;assert_eq!(a.world.dimension,Dimension::Infernal);
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),2);
    let ledger=a.inactive.iter().find(|d|d.dimension==Dimension::Overworld).unwrap().world.engine_occupation.as_ref().unwrap();
    assert!(ledger.known());assert_eq!(ledger.records(),before);assert_eq!(ledger.sampled_ticks(),2);
    a.swap_to_dimension(Dimension::Overworld);a.reset_streaming_around_player();assert_eq!(a.world.engine_occupation.as_ref().unwrap().records(),before);
    let p=a.player.pos.block_pos();let new_center=ChunkPos::from_world(p.x,p.z);
    let previous=a.world.engine_occupation.as_ref().unwrap().at(new_center,&a.world,&a.streamer).unwrap();
    a.update(0.05);assert_eq!(a.native_clock.unwrap().simulated_ticks(),3);
    assert_eq!(a.world.engine_occupation.as_ref().unwrap().at(new_center,&a.world,&a.streamer),Some(previous+1));
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open()?;
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),3);assert!(a.world.engine_occupation.as_ref().unwrap().known());
    if let Some(path)=std::env::var_os("TECHCRAFT_OCCUPATION_WITNESS"){std::fs::write(path,witness).map_err(|e|e.to_string())?;}
    println!("OCC1_APP_OK normal_new=1 completed_ticks=3 split_frame=1 paused=1 other_dim_no_credit=1 cold_reopens=2 active_rows={} known=1",before.len());Ok(())
}

#[cfg(feature="qa-slime-census-carriers")]
#[path="slime_census_app.rs"] mod slime_census_app;
