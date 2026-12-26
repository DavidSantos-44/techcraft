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
    #[cfg(feature="qa-creature-cadence-app")]
    {
        // Only this signed test primes additional genuine resident chunks.
        a.streamer.prime(&mut a.world,cp,3);
        a.slime_scheduler=None;
    }
    let mut sites=Vec::new();
    for xx in x..x+16{for zz in z..z+16{
        let at=IVec3::new(xx,a.world.surface_height(xx,zz)+1,zz);let id=901+2*sites.len()as u64;
        if natural::candidate_at(&a.world,&[],at,id).is_some(){
            sites.push((at,id));if sites.len()>=6{break;}
        }
    }if sites.len()>=6{break;}}
    assert!(sites.len()>=3,"need three actual naturally generated sites");
    #[cfg(not(feature="qa-creature-cadence-app"))]
    let choice=(0..256).find_map(|tick|{
        let mut rng=SchedulerRandom::for_chunk(seed,tick,cp);
        let result=natural::choose(SourceBiome::Savanna,&mut rng)?;
        (result==(Choice::Armadillo{requested:3})).then_some(result)
    }).ok_or("weighted ticket fixture absent")?;
    #[cfg(feature="qa-creature-cadence-app")]
    let (due,choice)=(1..=256u64).find_map(|n|{
        let t=n*400;let mut rng=SchedulerRandom::for_chunk(seed,t,cp);
        let c=natural::choose(SourceBiome::Savanna,&mut rng)?;
        (c==(Choice::Armadillo{requested:3})).then_some((t,c))
    }).ok_or("weighted due ticket fixture absent")?;
    #[cfg(feature="qa-creature-shared-distance-app")]
    let witness=natural::SharedOrigin{player:a.player.pos,spawn:a.world_spawn.block_pos(),origin:cp};
    #[cfg(feature="qa-creature-shared-distance-app")]
    let plan=natural::plan_distance_group(&a.world,&a.mobs,choice,3,&sites,witness,|p|a.streamer.is_active(p),|p|a.streamer.is_active(p)).ok_or("actual distance group absent")?;
    #[cfg(not(feature="qa-creature-shared-distance-app"))]
    let plan=natural::plan_group(&a.world,&a.mobs,choice,3,&sites,|p|a.streamer.is_active(p)).ok_or("actual group absent")?;
    assert_eq!(plan.requested,3);assert_eq!(plan.len(),3);
    let initial_chunks=a.world.chunk_count();let replay=plan.clone();
    // A changed active admission never publishes a partial group.
    assert!(plan.clone().commit(&a.world,&mut a.mobs,|_|false).is_none());assert!(a.mobs.is_empty());
    #[cfg(not(feature="qa-creature-cadence-app"))]
    let ids=plan.commit(&a.world,&mut a.mobs,|p|a.streamer.is_active(p)).ok_or("commit refused")?;
    #[cfg(feature="qa-creature-cadence-app")]
    let ids={
        use crate::{native_world_clock::Clock,slime_population::{Eligibility,Population,EngineOccupation}};
        let eligible=Eligibility::checked(&a.world,cp,(-3..=3).flat_map(|z|(-3..=3).map(move|x|cp.offset(x,z))))
            .ok_or("actual eligible chunks absent")?;
        assert_eq!(eligible.count(),49);
        assert!((-3..=3).flat_map(|z|(-3..=3).map(move|x|cp.offset(x,z))).all(|p|a.streamer.is_active(p)));
        // The signed room supplies an explicitly empty Mob census.
        // This is not a global creature census of unrelated carriers.
        assert!(a.mobs.is_empty());
        let mut population=Population::new(eligible,natural::CREATURE_LIMIT,0,0).ok_or("cap absent")?;
        assert_eq!(population.cap(),1);
        let initial=Clock::from_parts(6000,due-1,0,false).map_err(|_|"fixture clock")?;
        a.native_clock=Some(initial);initial.project(&mut a.day);
        // The fixture starts near an explicitly chosen due tick. Its prior
        // occupation history is unknown, never fabricated as zero.
        a.world.engine_occupation=EngineOccupation::restore(initial,false,due-1,&[]);
        assert!(a.world.engine_occupation.as_ref().is_some_and(|o|!o.known()&&o.sampled_ticks()==due-1));
        let mut gate=natural::CreatureCadence::cold(initial);
        a.screen=ShellScreen::Paused;
        a.advance_native_world_clock(0.1);assert_eq!(a.native_clock,Some(initial));
        assert_eq!(gate.complete(due-1,a.native_clock.unwrap()),Some(None));
        a.screen=ShellScreen::Playing;
        a.advance_native_world_clock(0.1);
        let completed=a.native_clock.ok_or("actual clock absent")?;
        assert_eq!(completed.simulated_ticks(),due+1);assert_eq!(completed.day_ticks(),6000);
        assert_eq!(gate.complete(due-1,completed),Some(Some(due)));
        assert_eq!(gate.complete(due-1,completed),None);
        let mut permit=population.begin(cp,3).ok_or("actual group permit refused")?;
        assert!(permit.try_armadillo_group(&a.world,&mut a.mobs,plan.clone(),|_|false).is_none());
        assert!(a.mobs.is_empty());
        #[cfg(not(feature="qa-creature-shared-distance-app"))]
        let ids=permit.try_armadillo_group(&a.world,&mut a.mobs,plan,|p|a.streamer.is_active(p)).ok_or("actual group commit refused")?;
        #[cfg(feature="qa-creature-shared-distance-app")]
        let ids={
            let p=sites[0].0;
            let stale=natural::SharedOrigin{player:Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5),..witness};
            assert!(permit.try_armadillo_group_with_distance(&a.world,&mut a.mobs,plan.clone(),stale,|p|a.streamer.is_active(p),|p|a.streamer.is_active(p)).is_none());
            assert!(a.mobs.is_empty());
            let ids=permit.try_armadillo_group_with_distance(&a.world,&mut a.mobs,plan,witness,|p|a.streamer.is_active(p),|p|a.streamer.is_active(p)).ok_or("actual shared distance commit refused")?;
            println!("CREATURE_DISTANCE_APP_OK actual_shared_world_spawn=1 actual_player=1 stale_refused=1 cap_group3=1 normal_off=1");ids
        };
        drop(permit);assert_eq!(population.counts(),(3,3));assert!(population.begin(cp,3).is_none());
        ids
    };
    assert_eq!(ids.len(),3);assert_eq!(a.mobs.len(),3);assert_eq!(a.world.chunk_count(),initial_chunks);
    assert!(replay.commit(&a.world,&mut a.mobs,|p|a.streamer.is_active(p)).is_none());assert_eq!(a.mobs.len(),3);
    assert!(a.mobs.iter().all(|m|m.kind==MobKind::Armadillo&&!m.armadillo_source_threat_selected()));
    assert!(a.drops.is_empty());
    let before=crate::armadillo::snapshot(&a.mobs,a.farm_clock);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
    let after=crate::armadillo::snapshot(&a.mobs,a.farm_clock);
    assert_eq!(after,before);assert_eq!(a.mobs.iter().filter(|m|ids.contains(&m.id)).count(),3);
    #[cfg(feature="qa-creature-cadence-app")]
    {
        use crate::slime_population::{Eligibility,Population};
        assert_eq!(a.native_clock.unwrap().simulated_ticks(),due+1);
        a.slime_scheduler=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;
        a.streamer.prime(&mut a.world,cp,3);
        let eligible=Eligibility::checked(&a.world,cp,(-3..=3).flat_map(|z|(-3..=3).map(move|x|cp.offset(x,z))))
            .ok_or("cold actual eligible chunks absent")?;
        assert_eq!(eligible.count(),49);
        assert_eq!(a.mobs.len(),3);assert!(a.mobs.iter().all(|m|m.kind==MobKind::Armadillo));
        assert!(a.mobs.iter().all(|m|a.streamer.is_active(ChunkPos::from_world(m.pos.x.floor() as i32,m.pos.z.floor() as i32))));
        // Explicit fixture census after the cold load, not retained
        // counters or general Java persistence classification.
        let mut population=Population::new(eligible,natural::CREATURE_LIMIT,3,3).ok_or("cold cap absent")?;
        let mut gate=natural::CreatureCadence::cold(a.native_clock.unwrap());
        assert_eq!(gate.complete(due+1,a.native_clock.unwrap()),Some(None));
        let mut due_events=Vec::new();
        for _ in 0..399{
            let old=a.native_clock.unwrap().simulated_ticks();
            a.advance_native_world_clock(0.05);
            if let Some(t)=gate.complete(old,a.native_clock.unwrap()).ok_or("clock continuity refused")?{due_events.push(t);}
        }
        assert_eq!(due_events,[due+400]);assert!(population.begin(cp,3).is_none());
        assert_eq!(a.mobs.len(),3);assert_eq!(crate::armadillo::snapshot(&a.mobs,a.farm_clock),before);
        println!("CREATURE_CADENCE_APP_OK actual_completed_frame=1 pause_refused=1 two_tick_due=1 daytime_frozen=1 real_active49=1 cap1_group3=1 inactive_atomic=1 cold_clock=1 cold_census3=1 next_due_cap_refused=1 normal_scheduler_off=1");
    }
    println!("ARMADILLO_NATURAL_APP_OK actual_generated_savanna=1 weighted_group=3 real_insertion=3 inactive_commit_atomic=1 replay_refused=1 cold_three=1 unmarked=1 no_normal_scheduler=1");
    Ok(())
}
