//! Actual signed App group admission on an unedited generated Savanna.
//! The fixture explicitly owns candidate positions, draw stream and
//! budget. No production creature scheduler is promoted.
use super::*;
use crate::{armadillo_natural::{self as natural,Choice,SourceBiome},
    biome::{self,Biome},slime_spawn::SchedulerRandom};

pub fn armadillo_natural_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let mark=root.join("qa-armadillo-natural-proof.txt");
    if !mark.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&mark).ok().as_deref()!=Some(b"TECHCRAFT ARMADILLO NATURAL DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arm-natural-audio.cfg"))));
    let mut a=build();let seed=73;
    if !a.create_world_with_proof(&worlds,"Ordinary Savanna candidate proof",seed,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;
    let mut selected=None;
    for z in -64..=64{for x in -64..=64{
        let cp=ChunkPos::new(x,z);let(bx,bz)=cp.origin();
        if biome::biome_at(seed,bx+8,bz+8)==Biome::Savanna{selected=Some(cp);break;}
    }if selected.is_some(){break;}}
    let cp=selected.ok_or("no actual Savanna in seed fixture")?;let(x,z)=cp.origin();
    a.world.generate_area(cp,2);
    let player_cell=IVec3::new(x+40,a.world.surface_height(x+40,z+8)+1,z+8);
    a.player=Player::new(Vec3::new(player_cell.x as f32+0.5,player_cell.y as f32,player_cell.z as f32+0.5));a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();a.drops.clear();a.orbs.clear();
    assert!(a.streamer.is_active(cp));
    let mut sites=Vec::new();
    for xx in x..x+16{for zz in z..z+16{
        let at=IVec3::new(xx,a.world.surface_height(xx,zz)+1,zz);let id=901+2*sites.len()as u64;
        if natural::candidate_at(&a.world,&[],at,id).is_some(){
            sites.push((at,id));if sites.len()>=6{break;}
        }
    }if sites.len()>=6{break;}}
    assert!(sites.len()>=3,"need three actual naturally generated sites");
    let choice=(0..256).find_map(|tick|{
        let mut rng=SchedulerRandom::for_chunk(seed,tick,cp);
        let result=natural::choose(SourceBiome::Savanna,&mut rng)?;
        (result==(Choice::Armadillo{requested:3})).then_some(result)
    }).ok_or("weighted ticket fixture absent")?;
    let plan=natural::plan_group(&a.world,&a.mobs,choice,3,&sites,|p|a.streamer.is_active(p)).ok_or("actual group absent")?;
    assert_eq!(plan.requested,3);assert_eq!(plan.len(),3);
    let initial_chunks=a.world.chunk_count();let replay=plan.clone();
    // A changed active admission never publishes a partial group.
    assert!(plan.clone().commit(&a.world,&mut a.mobs,|_|false).is_none());assert!(a.mobs.is_empty());
    let ids=plan.commit(&a.world,&mut a.mobs,|p|a.streamer.is_active(p)).ok_or("commit refused")?;
    assert_eq!(ids.len(),3);assert_eq!(a.mobs.len(),3);assert_eq!(a.world.chunk_count(),initial_chunks);
    assert!(replay.commit(&a.world,&mut a.mobs,|p|a.streamer.is_active(p)).is_none());assert_eq!(a.mobs.len(),3);
    assert!(a.mobs.iter().all(|m|m.kind==MobKind::Armadillo&&!m.armadillo_source_threat_selected()));
    assert!(a.drops.is_empty());
    let before=crate::armadillo::snapshot(&a.mobs,a.farm_clock);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
    let after=crate::armadillo::snapshot(&a.mobs,a.farm_clock);
    assert_eq!(after,before);assert_eq!(a.mobs.iter().filter(|m|ids.contains(&m.id)).count(),3);
    println!("ARMADILLO_NATURAL_APP_OK actual_generated_savanna=1 weighted_group=3 real_insertion=3 inactive_commit_atomic=1 replay_refused=1 cold_three=1 unmarked=1 no_normal_scheduler=1");
    Ok(())
}
