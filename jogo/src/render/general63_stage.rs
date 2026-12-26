//! Two disposable previews: selected adult shell/scute clock and an
//! authored group admission on unedited generated Savanna terrain.
use super::*;
use crate::{armadillo_natural::{self as natural,Choice,SourceBiome},biome::{self,Biome},
    native_world_clock::{self,Clock},slime_spawn::SchedulerRandom,
    slime_population::EngineOccupation,shell::create_world_entry,save::PlayerSave};
use std::io::Write;
const NATURAL:&str="Tatus - grupo na savana";
const DELAY:u16=600;
const SEED:u64=73;
fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("serialização vazia".into());}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
fn natural_room(root:&Path)->Result<(),String>{
    let cp=(-64..=64).find_map(|z|(-64..=64).find_map(|x|{
        let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();
        (biome::biome_at(SEED,bx+8,bz+8)==Biome::Savanna).then_some(p)
    })).ok_or("Savanna ausente")?;
    let(x,z)=cp.origin();let mut w=World::new(SEED);w.generate_area(cp,3);
    let mut sites=Vec::new();
    for xx in x..x+16{for zz in z..z+16{
        let at=IVec3::new(xx,w.surface_height(xx,zz)+1,zz);let id=901+2*sites.len()as u64;
        if natural::candidate_at(&w,&[],at,id).is_some(){
            sites.push((at,id));if sites.len()>=6{break;}
        }
    }if sites.len()>=6{break;}}
    let choice=(0..256).find_map(|tick|{
        let mut rng=SchedulerRandom::for_chunk(SEED,tick,cp);
        let c=natural::choose(SourceBiome::Savanna,&mut rng)?;
        (c==(Choice::Armadillo{requested:3})).then_some(c)
    }).ok_or("grupo de 3 ausente no sorteio")?;
    let mut bodies=Vec::new();
    let plan=natural::plan_group(&w,&bodies,choice,3,&sites,|p|p==cp).ok_or("grupo ausente")?;
    assert_eq!(plan.len(),3);
    let chunks=w.chunk_count();
    let ids=plan.commit(&w,&mut bodies,|p|p==cp).ok_or("grupo recusado")?;
    assert_eq!(ids.len(),3);assert_eq!(chunks,w.chunk_count());
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    if !w.set_armadillo_records(&crate::armadillo::snapshot(&bodies,0)){return Err("arquivo de grupo recusado".into());}
    let p=Vec3::new((x+12)as f32+0.5,(w.surface_height(x+12,z+8)+1)as f32,(z+8)as f32+0.5);
    let d=bodies[0].pos-p;let yaw=(-d.x).atan2(-d.z);
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    let player=PlayerSave::new(p,yaw,-0.15,p,st);
    let entry=create_world_entry(&root.join("mundos"),NATURAL,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes(&w,Some(&player),&HashMap::new()))?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(loaded.world.armadillo_records().len(),3);
    Ok(())
}
pub fn prepare_general63_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    armadillo_scute_app::prepare_stage(root,DELAY)?;
    natural_room(root)?;
    println!("GENERAL63_STAGE_OK worlds=2 scute_near_due=600 authored_weighted_savanna_group=3 no_assets=1");Ok(())
}
pub fn general63_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if std::fs::read(root.join("qa-general63-open-proof.txt")).ok().as_deref()!=Some(b"TECHCRAFT GENERAL63 DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));
    if worlds.len()!=2{return Err("unexpected worlds".into());}
    let scute=worlds.iter().find(|e|e.name==armadillo_scute_app::NAME).ok_or("scute absent")?.clone();
    let natural=worlds.iter().find(|e|e.name==NATURAL).ok_or("natural absent")?.clone();
    let open=|entry:&crate::shell::WorldEntry|->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g63-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.reset_streaming_around_player();Ok(a)
    };
    let mut a=open(&scute)?;
    assert_eq!(a.armadillo_scute_remaining(),Some(DELAY));
    let p=armadillo_scute_app::AT;
    a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=p+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);
    assert!(a.mobs[0].armadillo_rolled());let hp=a.mobs[0].health;
    a.survival.inventory.selected=8;assert!(a.attack_tick());assert_eq!(a.mobs[0].health,hp);
    a.attack_cooldown=0.;a.survival.inventory.selected=0;
    let dur=a.held_stack().unwrap().durability.unwrap();
    assert!(a.attack_tick());assert_eq!(a.mobs[0].health,hp-2.);assert_eq!(a.held_stack().unwrap().durability,Some(dur-1));
    for _ in 0..DELAY-1{a.advance_native_world_clock(0.05);}
    assert_eq!(a.armadillo_scute_remaining(),Some(1));assert!(a.drops.is_empty());
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open(&scute)?;
    assert_eq!(a.armadillo_scute_remaining(),Some(1));a.advance_native_world_clock(0.05);
    assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack.item,crate::item::ITEM_ARMADILLO_SCUTE);
    let remaining=a.armadillo_scute_remaining().unwrap();assert!((6000..=11999).contains(&remaining));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open(&scute)?;assert_eq!(a.armadillo_scute_remaining(),Some(remaining));assert_eq!(a.drops.len(),1);drop(a);
    let mut a=open(&natural)?;assert!(a.armadillo_scute_room.is_none());
    let records=crate::armadillo::snapshot(&a.mobs,a.farm_clock);assert_eq!(records.len(),3);
    assert!(a.mobs.iter().filter(|m|m.kind==MobKind::Armadillo).all(|m|biome::biome_at(SEED,m.pos.x.floor()as i32,m.pos.z.floor()as i32)==Biome::Savanna&&!m.armadillo_source_threat_selected()));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open(&natural)?;assert_eq!(crate::armadillo::snapshot(&a.mobs,a.farm_clock),records);
    println!("GENERAL63_OPEN_OK worlds=2 real_shell_hand=1 real_shell_sword=1 scute_pending_cold=1 scute_once=1 reset_cold=1 actual_savanna=3 cold_group=3 normal_scheduler_off=1");Ok(())
}
