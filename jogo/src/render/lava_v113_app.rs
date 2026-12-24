//! Headless real App input and save/reopen probe, only on authenticated T.
//! No GPU/window or audio device. Synthetic binding fixture has no Java resources;
//! regular App data loader may fall back to built-in rules.
use super::*;
use crate::{block::{self,FluidKind,BlockId,STONE,LAVA,WATER},item::{ITEM_BUCKET,ITEM_LAVA_BUCKET,ITEM_WATER_BUCKET},lava_runtime,
    save::PlayerSave,world::World};
use std::{path::Path,fs,io::Write};
const SOURCE:IVec3=lava_runtime::SOURCE;
fn aim(app:&mut App,target:Vec3){
    let d=target-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
}
fn click_pour(app:&mut App,id:BlockId){
    aim(app,Vec3::new(8.5,99.95,8.5));app.use_right(true);
    assert_eq!(app.world.get_block(SOURCE),id);
    assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
}
fn click_collect(app:&mut App,bucket:crate::item::ItemId){
    aim(app,Vec3::new(8.5,100.3,8.5));app.use_right(true);
    assert!(app.world.get_block(SOURCE).is_air());
    assert_eq!(app.survival.inventory.held().unwrap().item,bucket);
}
fn solve(app:&mut App,ticks:usize){for _ in 0..ticks{app.fluids.tick(&mut app.world,0.05);}}
fn cadence(app:&mut App,kind:FluidKind,delay:usize,n:i32){
    let first=SOURCE+IVec3::new(1,0,0);let second=SOURCE+IVec3::new(2,0,0);
    solve(app,1);
    assert!(matches!(block::fluid_info(app.world.get_block(first)),Some((k,1,_))if k==kind));
    assert!(app.world.get_block(second).is_air());
    for _ in 1..delay{solve(app,1);assert!(app.world.get_block(second).is_air(),"early second {kind:?} delay={delay}");}
    solve(app,1);assert!(matches!(block::fluid_info(app.world.get_block(second)),Some((k,2,_))if k==kind));
    solve(app,240);
    for i in 1..=n{let p=SOURCE+IVec3::new(i,0,0);assert_eq!(block::fluid_info(app.world.get_block(p)),Some((kind,i as u8,false)));}
    assert!(app.world.get_block(SOURCE+IVec3::new(n+1,0,0)).is_air());
}
fn dry(app:&mut App){
    solve(app,650);for i in 0..=8{assert!(app.world.get_block(SOURCE+IVec3::new(i,0,0)).is_air(),"residue {i}");}
}
fn ready(app:&mut App){
    app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.mobs.clear();
    // A fixed fixture exercises the App's real right-click dispatch and
    // its real fluid queue. Ignore natural streaming queues outside the
    // arena; those are covered by the unchanged river/core tests.
    app.fluids=FluidSystem::new();
}
fn control(root:&Path)->Result<crate::shell::WorldEntry,Box<dyn std::error::Error>>{
    let seed=113975982;let mut w=World::new(seed);
    for x in -1..=17{for z in 0..=16{w.set_block_quiet(IVec3::new(x,99,z),STONE);}}
    for x in 6..=10{for z in 11..=12{w.set_block_quiet(IVec3::new(x,100,z),STONE);}}
    let mut state=SurvivalState::new();
    let reg=crate::item::ItemRegistry::new();
    state.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_WATER_BUCKET,1));
    state.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_LAVA_BUCKET,1));
    let pos=Vec3::new(8.5,101.,11.5);
    let player=PlayerSave::new(pos,0.,-0.24,pos,state);
    let dir=root.join("mundos").join("qa-controle-agua-v113");
    if dir.exists(){return Err("controle já existe".into());}
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA controle agua V113",seed,GameMode::Survival.name())?;
    if entry.dir!=dir{return Err("slug do controle divergiu".into());}
    crate::save::save_game(&w,&player,&Default::default(),&entry.save_path)?;
    Ok(entry)
}
pub fn probe()->Result<(),Box<dyn std::error::Error>>{
    let path=lava_runtime::signed_scene_path().ok_or("bancada T V113 ausente")?;
    let root=crate::launch_root::authenticated_general_root("T").ok_or("binding T ausente")?;
    // This helper is selected before diag, config or window startup.
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|w|w.save_path==path).ok_or("entrada QA ausente")?;
    println!("LAVA_APP_PHASE begin=build");
    let mut app=App::build(||AudioEngine::without_output_for_qa(root.join("qa-lava-v113-probe-audio.json")));
    println!("LAVA_APP_PHASE_OK phase=build");
    app.current_world=Some(entry.clone());app.load_save_from(&path)?;ready(&mut app);
    println!("LAVA_APP_PHASE_OK phase=first_load");
    assert!(app.lava_session.is_some()&&app.world.nether_lava_qa());
    assert!(app.advancement_session.is_none());
    assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_LAVA_BUCKET);
    click_pour(&mut app,LAVA);cadence(&mut app,FluidKind::Lava,10,7);
    assert_eq!(app.world.get_block(SOURCE+IVec3::new(7,0,0)),BlockId(981));
    assert!(app.save_game());
    assert_eq!(crate::save::save_version_of(&fs::read(&path)?),Some(113));
    app.load_save_from(&path)?;ready(&mut app);
    assert!(app.lava_session.is_some()&&app.world.nether_lava_qa());
    assert_eq!(app.world.get_block(SOURCE+IVec3::new(7,0,0)),BlockId(981));
    click_collect(&mut app,ITEM_LAVA_BUCKET);dry(&mut app);
    assert!(app.save_game());app.load_save_from(&path)?;ready(&mut app);
    assert!(app.lava_session.is_some()&&app.world.nether_lava_qa());
    assert!(app.world.get_block(SOURCE).is_air());
    assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_LAVA_BUCKET);
    // Raw copy with no dedicated world marker cannot swap App state.
    let unsigned=root.join("mundos").join("qa-lava-unsigned-copy");
    fs::create_dir(&unsigned)?;
    let wrong=unsigned.join(crate::shell::WORLD_SAVE_FILE);
    let prior=fs::read(&path)?;
    fs::OpenOptions::new().write(true).create_new(true).open(&wrong)?.write_all(&prior)?;
    assert!(app.load_save_from(&wrong).is_err());
    assert_eq!(app.base_seed,lava_runtime::SEED);assert!(app.lava_session.is_some());
    assert_eq!(fs::read(&wrong)?,prior);assert_eq!(fs::read(&path)?,prior);
    if crate::block::qa_redstone_block_enabled(){
        let r=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-bloco-redstone").ok_or("V111 scene missing")?;
        let red=fs::read(&r.save_path)?;assert_eq!(crate::save::save_version_of(&red),Some(111));
        app.current_world=Some(r.clone());app.load_save_from(&r.save_path)?;
        assert!(app.lava_session.is_none()&&!app.world.nether_lava_qa());
        assert_eq!(app.world.get_block(IVec3::new(8,150,8)),crate::block::REDSTONE_BLOCK);
        assert_eq!(app.world.get_block(IVec3::new(9,150,8)),crate::block::REDSTONE_LAMP_ON);
        assert_eq!(fs::read(&r.save_path)?,red);
        app.current_world=Some(entry.clone());app.load_save_from(&path)?;
        assert!(app.lava_session.is_some()&&app.world.nether_lava_qa());
        assert_eq!(fs::read(&path)?,prior);assert_eq!(fs::read(&r.save_path)?,red);
        println!("LAVA_G25_APP_SWITCH_OK V113=1 V111=1 switch=2 source_unchanged=2");
    }
    let control=control(root)?;
    app.current_world=Some(control.clone());app.load_save_from(&control.save_path)?;ready(&mut app);
    assert!(app.lava_session.is_none()&&!app.world.nether_lava_qa());
    click_pour(&mut app,WATER);cadence(&mut app,FluidKind::Water,5,7);
    assert!(app.save_game());
    assert_ne!(crate::save::save_version_of(&fs::read(&control.save_path)?),Some(113));
    app.load_save_from(&control.save_path)?;ready(&mut app);
    assert_eq!(block::fluid_info(app.world.get_block(SOURCE+IVec3::new(7,0,0))),Some((FluidKind::Water,7,false)));
    click_collect(&mut app,ITEM_WATER_BUCKET);dry(&mut app);
    app.survival.inventory.selected=1;
    click_pour(&mut app,LAVA);cadence(&mut app,FluidKind::Lava,30,3);
    click_collect(&mut app,ITEM_LAVA_BUCKET);dry(&mut app);
    assert!(app.save_game());
    assert_eq!(fs::read(&path)?,prior);
    println!("LAVA_APP_T_OK input=6 nether_levels=7 nether_delay=10 water_levels=7 water_delay=5 overworld_lava_levels=3 overworld_lava_delay=30 reopens=3 marker=1 unsigned_refused=1 control_native=1 source_unchanged_after_control=1");
    Ok(())
}
