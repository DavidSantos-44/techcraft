//! Native App-owned generation/insertion and budgeted relight; no window or GPU.
use super::*;
use crate::{block::{AIR,GLOWSTONE},jobs::GenerationPool,streaming::{ChunkStreamer,StreamConfig,FrameBudget,StreamQueue},math::IVec3};
use std::{time::{Duration,Instant},sync::atomic::Ordering};

#[derive(Debug,PartialEq,Eq)]
struct State {
    positions:Vec<ChunkPos>,
    data:Vec<u8>,
    queue:Vec<ChunkPos>,
    versions:Vec<(ChunkPos,u64)>,
    save:Vec<u8>,
}

fn snapshot(app:&App)->State{
    let mut positions=app.world.chunk_positions();
    positions.sort_unstable_by_key(|p|(p.x,p.z));
    let mut data=Vec::with_capacity(positions.len()*65536*4);
    for &p in &positions{
        let c=app.world.chunk(p).unwrap();
        for &b in c.blocks(){data.extend_from_slice(&b.0.to_le_bytes());}
        data.extend_from_slice(c.sky_light());
        data.extend_from_slice(c.block_light());
    }
    let mut versions=app.mesh_version.iter().map(|(&p,&v)|(p,v)).collect::<Vec<_>>();
    versions.sort_unstable_by_key(|(p,_)|(p.x,p.z));
    State{positions,data,queue:app.mesh_queue.iter().copied().collect(),versions,save:crate::save::world_to_bytes(&app.world)}
}

fn set_route(on:bool){
    #[cfg(feature="qa-light-hybrid-stack")]
    crate::light::QA_APP_HYBRID_STACK.store(on,Ordering::Relaxed);
    #[cfg(not(feature="qa-light-hybrid-stack"))]
    let _=(on,Ordering::Relaxed);
}

struct Run{
    states:Vec<State>,
    insertion_order:Vec<ChunkPos>,
    notifications:Vec<Vec<ChunkPos>>,
    insertion_ms:Vec<f64>,
    generation_ms:Vec<f64>,
    relight_ms:Vec<f64>,
    frames:Vec<usize>,
}
fn run(on:bool,seed:u64,center:ChunkPos)->Run{
    set_route(on);
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(seed);
    app.base_seed=seed;
    app.screen=ShellScreen::Playing;
    app.config.preset=GraphicsPreset::Bonito;
    app.config.radius=6;app.config.load_budget=1;app.config.insert_budget=1;
    app.settings.preset=GraphicsPreset::Bonito;app.settings.radius=6;
    assert_eq!(app.config.settings().shadow_resolution,1280);
    assert!(app.config.settings().occlusion_culling);
    app.generation=GenerationPool::new(1);
    app.streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:1,load_budget:1});
    app.mesh_queue.clear();app.mesh_queued.clear();app.mesh_version.clear();app.mesh_next_seq=0;
    app.fluids=FluidSystem::new();
    app.relight_legacy_mesh=false;app.snapshot_probe=None;
    #[cfg(feature="experimental-mesh-sections-app")]
    {app.mesh_partial=None;}
    let(x,z)=center.origin();
    app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);
    app.player.vel=Vec3::ZERO;
    let(mut insertion_order,mut insertion_ms,mut generation_ms)=(Vec::new(),Vec::new(),Vec::new());
    let mut states=Vec::new();
    for i in 0..25{
        let old=app.world.chunk_positions();
        let t=Instant::now();
        app.plan_streaming();
        assert_eq!(app.generation.in_flight(),1);
        loop{
            let mut budget=FrameBudget::new([true,true,true],crate::streaming::STREAM_EST_FLOOR_MS);
            let n=app.insert_ready(&mut budget);
            if n!=0 {
                assert_eq!(n,1);assert_eq!(budget.units(StreamQueue::Insert),1);
                let ms=f64::from(budget.worst_ms()[0]);insertion_ms.push(ms);
                generation_ms.push((t.elapsed().as_secs_f64()*1000.-ms).max(0.));
                break;
            }
            assert!(t.elapsed()<Duration::from_secs(15));
            std::thread::sleep(Duration::from_micros(100));
        }
        assert_eq!(app.generation.in_flight(),0);
        let new=app.world.chunk_positions();
        let added=new.into_iter().filter(|p|!old.contains(p)).collect::<Vec<_>>();
        assert_eq!(added.len(),1);insertion_order.push(added[0]);
        assert_eq!(app.world.chunk_count(),i+1);
    }
    states.push(snapshot(&app));
    let(mut notifications,mut relight_ms,mut frames)=(Vec::new(),Vec::new(),Vec::new());
    let drain=|app:&mut App,notifications:&mut Vec<Vec<ChunkPos>>,relight_ms:&mut Vec<f64>,frames:&mut Vec<usize>|{
        let mut notified=Vec::new();
        let mut count=0;
        // App always services this stage, even when FluidSystem reports
        // zero: World may still hold external synchronous repair hints.
        loop{
            let t=Instant::now();
            notified.extend(app.process_fluid_relight_frame());
            relight_ms.push(t.elapsed().as_secs_f64()*1000.);
            count+=1;assert!(count<1024);
            if app.fluids.light_backlog()==0{break;}
        }
        notifications.push(notified);frames.push(count);
    };
    drain(&mut app,&mut notifications,&mut relight_ms,&mut frames);
    states.push(snapshot(&app));
    for &(sx,sz) in &[(15,8),(8,15),(15,15),(0,0)]{
        let source=IVec3::new(x+sx,230,z+sz);
        let neighbor=IVec3::new(source.x+1,230,source.z);
        assert!(app.world.is_resident(source)&&app.world.is_resident(neighbor));
        let mut edits=Vec::new();
        for dz in -1..=1{for dx in -1..=1{
            let p=IVec3::new(source.x+dx,230,source.z+dz);
            app.world.set_block_quiet(p,AIR);edits.push(p);
        }}
        app.world.set_block_quiet(source,GLOWSTONE);
        app.fluids.notify_external_voxel_light(&mut app.world,&edits);
        drain(&mut app,&mut notifications,&mut relight_ms,&mut frames);
        assert_eq!(app.world.get_light(neighbor).1,14);
        states.push(snapshot(&app));
        app.world.set_block_quiet(source,AIR);
        app.fluids.notify_external_voxel_light(&mut app.world,&[source]);
        drain(&mut app,&mut notifications,&mut relight_ms,&mut frames);
        assert_eq!(app.world.get_light(neighbor).1,0);
        states.push(snapshot(&app));
    }
    assert_eq!(app.fluids.light_backlog(),0);
    drop(app); // no generation worker may survive the route switch
    Run{states,insertion_order,notifications,insertion_ms,generation_ms,relight_ms,frames}
}

fn pct(v:&[f64],p:usize)->f64{let mut v=v.to_vec();v.sort_by(f64::total_cmp);v[(v.len()*p).div_ceil(100)-1]}
fn hash(mut h:u64,bytes:&[u8])->u64{for &b in bytes{h=(h^u64::from(b)).wrapping_mul(1099511628211);}h}

#[test]
#[ignore="serialized real App generation/insertion and relight workload"]
fn light_hybrid_app_normal_exact(){
    let mut witness=14695981039346656037;
    let(mut old_insert,mut new_insert,mut old_gen,mut new_gen,mut old_light,mut new_light)=(Vec::new(),Vec::new(),Vec::new(),Vec::new(),Vec::new(),Vec::new());
    let(mut bytes,mut notified,mut old_frames,mut new_frames)=(0,0,0,0);
    for (i,(seed,cp)) in [(7,ChunkPos::new(2,0)),(10972397103727567392,ChunkPos::new(21,-16)),(61,ChunkPos::new(0,0))].into_iter().enumerate(){
        let (a,b)=if i%2==0{(run(false,seed,cp),run(true,seed,cp))}else{let b=run(true,seed,cp);(run(false,seed,cp),b)};
        assert_eq!(a.insertion_order,b.insertion_order);
        assert_eq!(a.notifications,b.notifications);
        assert_eq!(a.states.len(),b.states.len());
        for (av,bv) in a.states.iter().zip(&b.states){
            assert_eq!(av.positions,bv.positions);assert_eq!(av.queue,bv.queue);assert_eq!(av.versions,bv.versions);
            assert!(av.data==bv.data,"block/light bytes differ");
            assert!(av.save==bv.save,"ordinary save bytes differ");
            bytes+=av.data.len();witness=hash(hash(witness,&av.data),&av.save);
        }
        notified+=a.notifications.iter().map(Vec::len).sum::<usize>();
        old_frames+=a.frames.iter().sum::<usize>();new_frames+=b.frames.iter().sum::<usize>();
        old_insert.extend(a.insertion_ms);new_insert.extend(b.insertion_ms);
        old_gen.extend(a.generation_ms);new_gen.extend(b.generation_ms);
        old_light.extend(a.relight_ms);new_light.extend(b.relight_ms);
    }
    set_route(true);
    let total=|v:&[f64]|v.iter().sum::<f64>();
    let insert_gain=1.-pct(&new_insert,50)/pct(&old_insert,50);
    let light_gain=1.-total(&new_light)/total(&old_light);
    // No timing threshold relaxation: also veto a >5% P95 hitch increase.
    let veto=cfg!(feature="qa-light-hybrid-stack")&&(insert_gain<0.08&&light_gain<0.08||insert_gain < -0.05||light_gain < -0.05
        ||pct(&new_insert,95)>1.05*pct(&old_insert,95)||pct(&new_light,95)>1.05*pct(&old_light,95));
    #[cfg(feature="qa-light-boundary-closure")]
    let mode=crate::launch_root::light_qa_modes();
    #[cfg(not(feature="qa-light-boundary-closure"))]
    let mode=(false,false);
    println!("LIGHT_HYBRID_APP_MODES closure={} direct_sky={}",u8::from(mode.0),u8::from(mode.1));
    println!("LIGHT_HYBRID_APP_EXACT_OK feature={} seed=3 chunks=75 states=30 bytes={bytes} witness={witness:016x} notifications={notified} insertion_order=1 queue_order=1 save_exact=1 backlog=0 bonito=1 radius=6 shadow=1280 headless=1",u8::from(cfg!(feature="qa-light-hybrid-stack")));
    println!("LIGHT_HYBRID_APP_TIMING insert_p50={:.5}->{:.5} insert_p95={:.5}->{:.5} insert_max={:.5}->{:.5} generation_wait_p50={:.5}->{:.5} relight_total={:.5}->{:.5} relight_p95={:.5}->{:.5} relight_max={:.5}->{:.5} frames={old_frames}->{new_frames} insert_gain={:.2}% relight_gain={:.2}% veto={}",pct(&old_insert,50),pct(&new_insert,50),pct(&old_insert,95),pct(&new_insert,95),pct(&old_insert,100),pct(&new_insert,100),pct(&old_gen,50),pct(&new_gen,50),total(&old_light),total(&new_light),pct(&old_light,95),pct(&new_light,95),pct(&old_light,100),pct(&new_light,100),100.*insert_gain,100.*light_gain,u8::from(veto));
    // Timing veto is reported separately; exactness is always a hard gate.
}

#[cfg(feature="qa-light-phase1-faces")]
#[test]
fn phase1_faces_app_budgeted_exact(){
    // Actual App frame stage with a warmed, natural resident world.
    // Wall-budget grouping may differ; order of publications and final
    // renderer queue versions/light/save must not.
    let cp=ChunkPos::new(2,0);let seed=7;
    let mut runs=Vec::new();
    for compact in [false,true]{
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(seed);app.base_seed=seed;app.screen=ShellScreen::Playing;
        app.config.preset=GraphicsPreset::Bonito;app.config.radius=6;app.settings.preset=GraphicsPreset::Bonito;app.settings.radius=6;
        assert_eq!(app.config.settings().shadow_resolution,1280);
        app.streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:1,load_budget:1});
        app.world.generate_area(cp,2);app.streamer.prime(&mut app.world,cp,2);
        let(x,z)=cp.origin();app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);
        app.fluids=if compact{FluidSystem::new_qa_phase1_faces()}else{FluidSystem::new()};
        app.relight_legacy_mesh=false;app.snapshot_probe=None;
        #[cfg(feature="experimental-mesh-sections-app")]
        {app.mesh_partial=None;}
        app.mesh_queue.clear();app.mesh_queued.clear();app.mesh_version.clear();app.mesh_next_seq=0;
        let mut edits=Vec::new();
        for dz in -2..=2{for dx in -2..=2{
            let(p,q)=cp.offset(dx,dz).origin();let at=IVec3::new(p+8,230,q+8);
            app.world.set_block_quiet(at,AIR);edits.push(at);
        }}
        let group=positions_for_light(&app.world);
        app.world.relight_positions(&group);
        let mut states=Vec::new();let mut notified=Vec::new();let mut elapsed=0.;
        for on in [true,false,true,false]{
            for &p in &edits{app.world.set_block_quiet(p,if on{GLOWSTONE}else{AIR});}
            app.fluids.notify_external_voxel_light(&mut app.world,&edits);
            let mut order=Vec::new();let mut calls=0;
            while app.fluids.light_backlog()!=0{
                let t=Instant::now();order.extend(app.process_fluid_relight_frame());elapsed+=t.elapsed().as_secs_f64()*1000.;
                calls+=1;assert!(calls<1024);
            }
            assert_eq!(order.len(),25);notified.push(order);states.push(snapshot(&app));
        }
        assert_eq!(app.fluids.light_backlog(),0);
        runs.push((states,notified,elapsed));
    }
    assert!(runs[0].0==runs[1].0,"App block/light/save/mesh queue/versions mismatch");
    assert_eq!(runs[0].1,runs[1].1);
    let bytes=runs[0].0.iter().map(|s|s.data.len()).sum::<usize>();
    println!("PHASE1_FACES_APP_OK chunks=25 rounds=4 bytes={bytes} notifications=100 queue_order=1 save_exact=1 backlog=0 old_relight_ms={:.5} new_relight_ms={:.5} bonito=1 radius=6 shadow=1280 headless=1",runs[0].2,runs[1].2);
}
#[cfg(feature="qa-light-phase1-faces")]
fn positions_for_light(w:&World)->Vec<ChunkPos>{
    let mut p=w.chunk_positions();p.sort_unstable_by_key(|c|(c.x,c.z));p
}
