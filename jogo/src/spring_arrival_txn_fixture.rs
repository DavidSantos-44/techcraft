//! S15/S16 fixtures after extracting the same test-only lane for App QA.
use super::*;
use crate::{block::{AIR,GLOWSTONE,STONE},streaming::{ChunkStreamer,StreamConfig},spring_arrival_txn_qa::{Lane,Stage,same_raw,CommitProfile}};
fn sample(world:&World)->Vec<(ChunkPos,Vec<u8>)>{
    let mut out:Vec<_>=world.chunks().map(|c|(c.pos,c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b).collect())).collect();
    out.sort_by_key(|e|e.0);out
}
fn active(world:&World,stream:&ChunkStreamer,p:ChunkPos)->bool{world.contains_chunk(p)&&stream.is_active(p)}
fn detached_stage(world:&World,stream:&ChunkStreamer,identity:Identity,epoch:u64,target:Chunk,ms:&mut Vec<f64>)->Stage{
    let p=target.pos;let mut lane=Lane::Idle;assert!(lane.submit(identity,epoch,world,stream,target.clone()));
    assert!(!lane.submit(identity,epoch,world,stream,target));
    let start=Instant::now();
    loop{
        assert!(!active(world,stream,p));assert!(!world.contains_chunk(p));assert!(stream.is_loading(p));
        let capturing=lane.capturing();let t=Instant::now();lane.advance(world);if capturing{ms.push(t.elapsed().as_secs_f64()*1000.);}
        if let Some(s)=lane.take(){return s;}
        assert!(start.elapsed()<Duration::from_secs(25));std::thread::sleep(Duration::from_micros(250));
    }
}
fn setup()->(World,ChunkStreamer,Chunk){
    let pos=ChunkPos::new(0,0);let mut world=World::new(0);
    for dz in -2i32..=2{for dx in -2i32..=2{if dx.abs()+dz.abs()<=2&&(dx!=0||dz!=0){world.insert_chunk(Chunk::new(pos.offset(dx,dz)));}}}
    world.set_block(IVec3::new(16,90,8),STONE);
    let all:Vec<_>=world.chunks().map(|c|c.pos).collect();world.relight_positions(&all);
    let mut streamer=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:2,load_budget:9});
    streamer.prime_resident_only(&world,pos,2);assert!(streamer.plan(&mut world,pos,9).load_requests.contains(&pos));
    let mut target=Chunk::new(pos);target.set(0,79,8,GLOWSTONE);(world,streamer,target)
}
#[test]
fn canonical_arrival_transaction_pending_stale_abort_exact(){
    let identity=Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
    let pos=ChunkPos::new(0,0);let left=pos.offset(-1,0);
    let edit=IVec3::new(16,90,8);let glow=IVec3::new(0,79,8);let watched=IVec3::new(-1,79,8);
    let (mut world,mut streamer,target)=setup();
    let old=sample(&world);let mut frame_ms=Vec::new();let mut commits=Vec::new();let mut workers=Vec::new();let mut profiles=Vec::new();
    let mut lane=Lane::Idle;assert!(lane.submit(identity,1,&world,&streamer,target.clone()));
    for _ in 0..12{lane.advance(&world);}assert!(matches!(lane,Lane::Computing{..}));
    lane.cancel();assert!(!lane.submit(identity,1,&world,&streamer,target.clone()));
    let start=Instant::now();while !matches!(lane,Lane::Idle){
        assert!(lane.take().is_none());lane.advance(&world);assert!(start.elapsed()<Duration::from_secs(25));std::thread::yield_now();
    }
    assert!(!world.contains_chunk(pos)&&!streamer.is_active(pos)&&streamer.is_loading(pos));
    assert_eq!(world.get_block(glow),AIR);assert!(old==sample(&world));
    // Same seed distinct identity; epoch stale; quiet edit stale despite equal revision.
    let foreign=detached_stage(&world,&streamer,identity,1,target.clone(),&mut frame_ms);
    assert!(!foreign.commit(Identity{world:92,..identity},1,&mut world,&mut streamer));
    assert!(old==sample(&world));assert!(!world.contains_chunk(pos));
    let epoch=detached_stage(&world,&streamer,identity,1,target.clone(),&mut frame_ms);
    assert!(!epoch.commit(identity,2,&mut world,&mut streamer));assert!(old==sample(&world));
    let stale=detached_stage(&world,&streamer,identity,1,target.clone(),&mut frame_ms);
    let revision=world.external_light_revision(left);let p=IVec3::new(-1,91,8);world.set_block_quiet(p,STONE);
    assert_eq!(world.external_light_revision(left),revision);let edited=sample(&world);
    assert!(!stale.commit(identity,1,&mut world,&mut streamer));assert!(edited==sample(&world));assert_eq!(world.get_block(p),STONE);
    assert!(!active(&world,&streamer,pos));
    // Termina o relight da própria edição quiet antes de novo snapshot.
    let all:Vec<_>=world.chunks().map(|c|c.pos).collect();world.relight_positions(&all);
    let ready=detached_stage(&world,&streamer,identity,1,target.clone(),&mut frame_ms);workers.push(ready.worker_ms);
    let (ok,profile)=ready.commit_profiled(identity,1,&mut world,&mut streamer);assert!(ok);commits.push(profile.total_ms);profiles.push(profile);
    assert!(active(&world,&streamer,pos));assert_eq!(world.get_block(glow),GLOWSTONE);assert_eq!(world.get_light(watched).1,14);
    assert_eq!(world.get_block(edit),STONE);assert_eq!(world.get_block(p),STONE);
    let before=sample(&world);let all:Vec<_>=world.chunks().map(|c|c.pos).collect();world.relight_positions(&all);assert!(before==sample(&world),"luz total difere");
    // Edit in place wins, no provisional arrival or overwrite.
    let (mut next,mut stream,target)=setup();
    let in_flight=detached_stage(&next,&stream,identity,1,target,&mut frame_ms);next.set_block(glow,STONE);
    let exact=sample(&next);assert!(!in_flight.commit(identity,1,&mut next,&mut stream));assert!(exact==sample(&next));assert_eq!(next.get_block(glow),STONE);
    assert!(!stream.is_active(pos));
    // Natural chunk arrival, real terrain at seed0, 10 independent commits.
    let natural=ChunkPos::new(10,2);
    for _ in 0..10{
        let mut w=World::new(0);
        for dz in -2i32..=2{for dx in -2i32..=2{if dx.abs()+dz.abs()<=2&&(dx!=0||dz!=0){
            w.insert_chunk(generate_chunk(0,natural.offset(dx,dz)));
        }}}
        let all:Vec<_>=w.chunks().map(|c|c.pos).collect();w.relight_positions(&all);
        let mut s=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:2,load_budget:9});
        s.prime_resident_only(&w,natural,2);assert!(s.plan(&mut w,natural,9).load_requests.contains(&natural));
        let incoming=generate_chunk(0,natural);let expect=incoming.clone();
        let prepared=detached_stage(&w,&s,identity,1,incoming,&mut frame_ms);workers.push(prepared.worker_ms);
        let (ok,profile)=prepared.commit_profiled(identity,1,&mut w,&mut s);assert!(ok);commits.push(profile.total_ms);profiles.push(profile);
        assert!(active(&w,&s,natural));assert!(same_raw(w.chunk(natural).unwrap(),&expect));
        let before=sample(&w);let all:Vec<_>=w.chunks().map(|c|c.pos).collect();w.relight_positions(&all);assert!(before==sample(&w),"natural depende de luz provisória");
    }
    frame_ms.sort_by(f64::total_cmp);commits.sort_by(f64::total_cmp);workers.sort_by(f64::total_cmp);
    let p95=|a:&[f64]|a[(a.len()-1)*95/100];let frame=p95(&frame_ms).max(p95(&commits));let worker=workers.last().copied().unwrap();
    fn rank95(values:&[f64])->f64{let mut v=values.to_vec();v.sort_by(f64::total_cmp);v[(v.len()*95).div_ceil(100)-1]}
    let measure=|f:fn(&CommitProfile)->f64|{let v:Vec<_>=profiles.iter().map(f).collect();rank95(&v)};
    assert_eq!(profiles.len(),11);assert!(profiles.iter().all(|p|p.success));
    println!("SPRING_COMMIT_PROFILE_OK n={} validate_p95_ms={:.4} publish_p95_ms={:.4} release_p95_ms={:.4} total_p95_ms={:.4} halo_max={} bytes_max={}",
        profiles.len(),measure(|p|p.validate_ms),measure(|p|p.publish_ms),measure(|p|p.release_ms),measure(|p|p.total_ms),
        profiles.iter().map(|p|p.halo_resident).max().unwrap(),profiles.iter().map(|p|p.halo_bytes).max().unwrap());
    println!("SPRING_ARRIVAL_TXN_OK pending_absent=1 no_consumer_before=1 abort=1 foreign=1 stale_epoch=1 stale_raw=1 resident_wins=1 ready=1 natural=10 exact_light=1 capture_frames={} capture_p95_ms={:.4} commit_p95_ms={:.4} worker_max_ms={worker:.4} frame_budget_ok={} worker_budget_ok={} test_only=1",frame_ms.len(),p95(&frame_ms),p95(&commits),u8::from(frame<=0.5),u8::from(worker<=25000.));
}


#[test]
#[ignore="bancada provider real: certificado seed0, Pending→Ready e Veto terminal"]
fn canonical_arrival_real_certified_provider_no_fallback(){
    let identity=Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
    let prepared=prepare_new_world(0).unwrap();let spawn=prepared.spawn();
    let center=ChunkPos::from_world(spawn.0,spawn.2);let veto=center.offset(3,0);
    let sources:Vec<_>=prepared.written_blocks().iter().filter_map(|&(x,y,z,b,a)|{
        (matches!(b,crate::block::STONE|crate::block::DEEPSLATE)&&a==crate::block::WATER
         &&ChunkPos::from_world(x,z)==center).then_some(IVec3::new(x,y,z))
    }).collect();assert!(!sources.is_empty());
    let provider=Provider::from_pilot(91,1,prepared).unwrap();let all_ready=provider.ready.clone();
    assert_eq!(all_ready.len(),25);
    let expected=Arc::clone(&all_ready[&center]);
    let mut partial=all_ready.clone();partial.remove(&center);
    let (mut provider_lane,publisher)=SpringLane::new(Snapshot::qa_certified(identity,0,partial.clone(),HashSet::from([veto])),1).unwrap();
    let poll=|lane:&mut SpringLane|{let start=Instant::now();loop{
        if let Some(event)=lane.poll(){break event;}
        assert!(start.elapsed()<Duration::from_secs(5));std::thread::sleep(Duration::from_millis(1));
    }};
    let mut world=World::new(0);
    let mut positions:Vec<_>=partial.keys().copied().collect();positions.sort_unstable();
    for p in positions.iter().copied(){assert!(world.insert_generated_chunk(partial[&p].as_ref().clone()));}
    world.relight_positions(&positions);
    let (x,z)=center.offset(1,0).origin();let edit=IVec3::new(x+8,210,z+8);world.set_block(edit,GLOWSTONE);
    world.relight_positions(&positions);
    let mut stream=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:2,load_budget:9});
    stream.prime_resident_only(&world,center,2);assert!(stream.plan(&mut world,center,9).load_requests.contains(&center));
    assert!(provider_lane.submit(0,center));assert!(matches!(poll(&mut provider_lane),Event::Pending(p)if p==center));
    stream.defer_load(center,false);assert!(!stream.is_loading(center)&&!active(&world,&stream,center)&&!world.contains_chunk(center));
    for _ in 0..2{assert!(provider_lane.submit(0,veto));assert!(matches!(poll(&mut provider_lane),Event::Veto(p)if p==veto));assert!(!world.contains_chunk(veto));}
    assert!(publisher.try_publish(Snapshot::qa_certified(identity,1,all_ready,HashSet::from([veto]))));
    assert!(matches!(poll(&mut provider_lane),Event::Published));stream.wake_deferred();
    assert!(stream.plan(&mut world,center,9).load_requests.contains(&center));
    assert!(provider_lane.submit(0,center));let Event::Ready(chunk)=poll(&mut provider_lane)else{panic!("certificado Ready não chegou");};
    assert!(same_raw(&chunk,&expected));assert!(!active(&world,&stream,center)&&!world.contains_chunk(center));
    let mut costs=Vec::new();let stage=detached_stage(&world,&stream,identity,1,chunk,&mut costs);let worker=stage.worker_ms;
    assert!(!world.contains_chunk(center)&&!stream.is_active(center));let (ok,profile)=stage.commit_profiled(identity,1,&mut world,&mut stream);assert!(ok);let commit=profile.total_ms;
    println!("SPRING_CERTIFIED_COMMIT_PROFILE_OK validate_ms={:.4} publish_ms={:.4} release_ms={:.4} total_ms={:.4} halo={} bytes={}",profile.validate_ms,profile.publish_ms,profile.release_ms,profile.total_ms,profile.halo_resident,profile.halo_bytes);
    assert!(active(&world,&stream,center));assert!(same_raw(world.chunk(center).unwrap(),&expected));
    assert_eq!(world.get_block(edit),GLOWSTONE);
    for &p in &sources{assert_eq!(world.get_block(p),crate::block::WATER);}
    let before=sample(&world);positions.push(center);world.relight_positions(&positions);assert!(before==sample(&world));
    let raw=crate::save::world_to_bytes(&world);let reopened=crate::save::world_from_bytes(&raw).unwrap();
    assert_eq!(reopened.get_block(edit),GLOWSTONE);for &p in &sources{assert_eq!(reopened.get_block(p),crate::block::WATER);}
    assert!(!reopened.contains_chunk(veto));
    costs.sort_by(f64::total_cmp);
    println!("SPRING_CERTIFIED_ARRIVAL_OK pending=1 veto=2 ready=1 no_fallback=1 sources={} edit=1 save_reopen=1 light_exact=1 capture_p95_ms={:.4} commit_ms={commit:.4} worker_ms={worker:.4} test_only=1",sources.len(),costs[(costs.len()-1)*95/100]);
}
