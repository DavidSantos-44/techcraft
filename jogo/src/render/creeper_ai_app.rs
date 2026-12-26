//! Signed actual native entity clock, target selection and independent
//! Float/JUMP receipt. No ordinary gameplay activation or physics claim.
use super::*;
use crate::{block::{AIR,STONE,WATER,LAVA_FLOWING},creeper_entity_native::AiReceipt};
use super::creeper_tick_app::{Probe,AiProbe};
fn body(a:&App)->&Mob{a.mobs.iter().find(|m|m.id==931).unwrap()}
fn last(a:&App)->AiReceipt{a.creeper_tick_probe.as_ref().unwrap().ai.as_ref().unwrap().records.last().unwrap().1}
pub fn creeper_ai_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-creeper-ai-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER AI DISPOSABLE 1\n"){return Err("Disposable marker required".into());}
    let worlds=root.join("mundos");if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("creeper-ai-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary Creeper AI control",199,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("No ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.settings.difficulty=crate::shell::Difficulty::Normal;
    let player=Vec3::new(2.5,250.,4.5);a.player=Player::new(player);a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    for x in -6..10{for z in 1..10{
        a.world.set_block_quiet(IVec3::new(x,249,z),STONE);
        for y in 250..254{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    let at=Vec3::new(5.,250.,4.5);let water=[IVec3::new(4,250,4),IVec3::new(5,250,4)];
    for p in water{a.world.set_block_quiet(p,WATER);}
    let mut m=Mob::new(MobKind::Creeper,at,931);let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(199,11,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut m,&mut rng));m.positive_ordinary_spawn();a.mobs.push(m);
    let mut p=Probe::default();p.ai=Some(AiProbe::default());a.creeper_tick_probe=Some(p);
    // Actual deterministic draws lead to acquisition; on every full or
    // alternate pass Float owns JUMP independently from Swell MOVE.
    let mut acquired=false;let mut jump_count=0u32;
    for _ in 0..100{
        let before=body(&a).vel.y;a.advance_native_world_clock(0.05);let row=last(&a);
        assert!(row.float.owns_jump);
        if row.liquid_jump{
            jump_count+=1;
            let expected=((f64::from(before)/20.+f64::from(0.04f32))*20.)as f32;
            assert_eq!(body(&a).vel.y,expected);
        }else{assert_eq!(body(&a).vel.y,before);}
        if row.target.started{
            assert_eq!(row.target.target,Some(1));assert!(row.base.goal.started&&row.base.goal.halt_navigation);
            assert!(body(&a).native_creeper_entity_snapshot().unwrap().3);acquired=true;break;
        }
    }
    assert!(acquired);
    // A draw may acquire on first tick and not jump then, so allow a
    // bounded few subsequent ticks before asserting a real liquid jump.
    for _ in 0..8{
        if jump_count>0{break;}
        let before=body(&a).vel.y;a.advance_native_world_clock(0.05);let row=last(&a);
        if row.liquid_jump{jump_count+=1;assert_eq!(body(&a).vel.y,((f64::from(before)/20.+f64::from(0.04f32))*20.)as f32);}
    }
    assert!(jump_count>0);
    let before=body(&a).native_creeper_entity_snapshot();let vel=body(&a).vel;
    a.world.set_block_quiet(water[0],LAVA_FLOWING); // compressed amount unproved
    a.advance_native_world_clock(0.05);
    assert_eq!(body(&a).native_creeper_entity_snapshot(),before);assert_eq!(body(&a).vel,vel);
    assert_eq!(a.creeper_tick_probe.as_ref().unwrap().ai.as_ref().unwrap().unknown,1);
    a.world.set_block_quiet(water[0],WATER);
    // Actual blocked sight at distance>7 but inside follow range; Swell
    // cools while TARGET retention counts only full-selector passes.
    let wall=IVec3::new(3,251,4);a.world.set_block_quiet(wall,STONE);
    a.player.pos.x=-3.5;
    let mut max_unseen=0u8;let mut released=false;
    for _ in 0..70{
        a.advance_native_world_clock(0.05);let r=last(&a);
        assert!(r.float.owns_jump);
        max_unseen=max_unseen.max(r.target.unseen_passes);
        if r.target.stopped{assert_eq!(r.target.target,None);released=true;break;}
        assert_eq!(r.target.target,Some(1));
    }
    assert!(released&&max_unseen==30);assert_eq!(body(&a).native_creeper_entity_snapshot().unwrap().2,0);
    // Remove water and obstruction. Float eventually releases while
    // nearest-player acquisition again uses the real draw/visibility.
    for p in water{a.world.set_block_quiet(p,AIR);}a.world.set_block_quiet(wall,AIR);a.player.pos=player;
    let mut float_stopped=false;let mut reacquired=false;
    for _ in 0..100{
        a.advance_native_world_clock(0.05);let r=last(&a);
        float_stopped|=r.float.stopped;
        if r.target.started{reacquired=true;break;}
    }
    assert!(float_stopped&&reacquired);assert!(!last(&a).float.owns_jump);
    let old=body(&a).native_creeper_entity_snapshot();let clock=a.native_clock;
    a.screen=ShellScreen::Paused;a.advance_native_world_clock(0.1);assert_eq!(body(&a).native_creeper_entity_snapshot(),old);assert_eq!(a.native_clock,clock);
    a.screen=ShellScreen::Playing;
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert!(crate::creeper_native_archive::confirmed(body(&cold)));
    assert_eq!(body(&cold).native_creeper_entity_snapshot(),None);assert!(cold.creeper_tick_probe.is_none());
    println!("CREEPER_AI_APP_OK actual_target_acquire=1 actual_blocked_retention30=1 release31=1 actual_reacquire=1 actual_wet_move_jump_coexist=1 liquid_velocity_intent=1 unknown_fluid_no_entity_mutation=1 dry_release=1 pause=1 cold_transient=1");
    Ok(())
}
