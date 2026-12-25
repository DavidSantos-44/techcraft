//! Real headless App streaming, same scheduler/workers as the window path.
use super::super::*;
use crate::block::GLOWSTONE;
use crate::streaming::STREAM_EST_FLOOR_MS;
use crate::chunk::{CHUNK_SIZE,WORLD_HEIGHT};
use crate::generation::cave_cache_test_worker_counts;
use crate::meshing::{Mesh,mesh_snapshot_sections};
use std::{fs,time::Duration,path::PathBuf};

struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}

#[derive(Default)]
struct Frames {
    samples:Vec<f64>, settled_ms:f64, peak_pending:usize, peak_gen:usize, peak_mesh:usize,
    inserts:usize, uploads:usize, snapshots:usize,
}
impl Frames {
    fn p95(&self)->f64{
        let mut v=self.samples.clone();v.sort_by(f64::total_cmp);
        v[(v.len()-1)*95/100]
    }
    fn report(&self,label:&str){
        println!("CAVE_APP_STREAM stage={label} frames={} p95_stream_cpu_ms={:.6} settle_ms={:.3} peak_pending={} peak_gen={} peak_mesh={} inserts={} uploads={} snapshots={} gpu=0",
            self.samples.len(),self.p95(),self.settled_ms,self.peak_pending,self.peak_gen,self.peak_mesh,self.inserts,self.uploads,self.snapshots);
    }
}
fn settling(app:&mut App,label:&str)->Frames {
    let began=Instant::now();let mut f=Frames::default();
    loop {
        let frame=Instant::now();
        // Same work sequence and actual FrameBudget methods as RedrawRequested.
        app.plan_streaming();
        app.collect_mesh_results();
        let eligible=[app.generation.in_flight()>0,!app.mesh_ready.is_empty(),
            !app.mesh_queue.is_empty()&&app.meshing.in_flight()<app.config.settings().mesh_in_flight];
        f.peak_pending=f.peak_pending.max(app.streamer.pending_count());
        f.peak_gen=f.peak_gen.max(app.generation.in_flight());
        f.peak_mesh=f.peak_mesh.max(app.meshing.in_flight());
        assert!(app.generation.in_flight()<=app.config.load_budget);
        assert!(app.meshing.in_flight()<=app.config.settings().mesh_in_flight);
        let order=app.stream_scheduler.begin_frame(eligible);
        let mut budget=FrameBudget::new(eligible,app.stream_scheduler.est_ms());
        let mut served=[false;3];
        for queue in order{
            let done=match queue{
                StreamQueue::Insert=>{let n=app.insert_ready(&mut budget);f.inserts+=n;n}
                StreamQueue::Upload=>{let n=app.upload_ready(&mut budget);f.uploads+=n;n}
                StreamQueue::Snapshot=>{let n=app.submit_snapshots(&mut budget);f.snapshots+=n;n}
            };
            served[queue as usize]=done>0;
        }
        app.stream_scheduler.end_frame(eligible,served,&budget);
        f.samples.push(frame.elapsed().as_secs_f64()*1000.);
        // No simulated gameplay ticks, no GPU/present or HUD; this measures
        // the real streaming stage CPU wall time, not a rendered frame.
        if app.streamer.pending_count()==0&&app.generation.in_flight()==0
            &&app.mesh_queue.is_empty()&&app.mesh_ready.is_empty()&&app.meshing.in_flight()==0 {
            break;
        }
        assert!(began.elapsed()<Duration::from_secs(120),"streaming did not settle: {label}");
        let cadence=Duration::from_micros(5556);
        if let Some(wait)=cadence.checked_sub(frame.elapsed()){std::thread::sleep(wait);}
    }
    f.settled_ms=began.elapsed().as_secs_f64()*1000.;
    assert_eq!(app.streamer.pending_count(),0);
    assert_eq!(app.generation.in_flight(),0);
    assert_eq!(app.meshing.in_flight(),0);
    assert_eq!(app.fluids.light_backlog(),0,"no queued simulation light in headless stream");
    assert!(app.streamer.active_count()>=169);
    f.report(label);
    f
}
fn center(app:&mut App,pos:ChunkPos){
    let(x,z)=pos.origin();let h=crate::generation::terrain_height(app.base_seed,x+8,z+8);
    app.player.pos=Vec3::new((x+8) as f32+0.5,(h+2) as f32,(z+8) as f32+0.5);
    app.player.vel=Vec3::new(0.,0.,0.);
}
fn world_digest(app:&App)->String{
    let mut positions:Vec<_>=app.streamer.active_positions().into_iter().collect();positions.sort_unstable();
    let mut result=Vec::new();
    for pos in positions{
        let chunk=app.world.chunk(pos).expect("active chunk resident");
        let mut bytes=Vec::with_capacity(chunk.blocks().len()*6);
        for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
            bytes.extend_from_slice(&chunk.get(x,y,z).0.to_le_bytes());
            let(s,b)=chunk.light(x,y,z);bytes.extend_from_slice(&[s,b,chunk.river_surface_current(x,y,z),
                u8::from(chunk.generated_aquifer_border(x,y,z))]);
        }}}
        result.extend_from_slice(&pos.x.to_le_bytes());result.extend_from_slice(&pos.z.to_le_bytes());
        result.extend_from_slice(crate::updater::sha256_hex(&bytes).as_bytes());
    }
    crate::updater::sha256_hex(&result)
}
fn mesh_bytes(meshes:&[Mesh],conn:&[Connectivity;SECTIONS_PER_CHUNK])->Vec<u8>{
    let mut bytes=Vec::new();
    for m in meshes{
        for (vertices,indices) in [(&m.vertices,&m.indices),(&m.transparent_vertices,&m.transparent_indices)]{
            let vertices:Vec<GpuVertex>=vertices.iter().map(GpuVertex::from).collect();
            bytes.extend_from_slice(&(vertices.len() as u64).to_le_bytes());
            bytes.extend_from_slice(bytemuck::cast_slice(&vertices));
            bytes.extend_from_slice(&(indices.len() as u64).to_le_bytes());
            for i in indices{bytes.extend_from_slice(&i.to_le_bytes());}
        }
    }
    for v in conn{bytes.extend_from_slice(&v.to_le_bytes());}
    bytes
}
// Re-request the actual worker meshes only after residency is fixed;
// hashing is deliberately outside the CPU streaming timing samples.
fn worker_mesh_digest(app:&mut App,targets:&[ChunkPos])->String{
    let mut result=Vec::new();
    for &pos in targets{
        assert!(app.streamer.is_active(pos));
        app.queue_mesh(pos);
    }
    let deadline=Instant::now()+Duration::from_secs(30);
    while app.mesh_ready.len()<targets.len(){
        let mut b=FrameBudget::new([false,false,true],STREAM_EST_FLOOR_MS);
        app.submit_snapshots(&mut b);
        app.collect_mesh_results();
        assert!(Instant::now()<deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    for &pos in targets{
        let record=app.mesh_ready.iter().find(|r|r.pos==pos).unwrap();
        assert_eq!(record.seq,app.mesh_version[&pos]);assert_eq!(record.epoch,app.stream_epoch);
        let snapshot=ChunkSnapshot::capture_world(app.world.chunk(pos).unwrap(),&app.world,Some(app.base_seed));
        let meshes=mesh_snapshot_sections(&snapshot,&app.world.registry);
        let conn=crate::occlusion::connectivity_with_summaries(&|x,y,z|snapshot.block_local(x,y,z),&app.world.registry,snapshot.section_summaries());
        let actual=mesh_bytes(&record.sections,&record.connectivity);
        assert_eq!(actual,mesh_bytes(&meshes,&conn));
        result.extend_from_slice(&pos.x.to_le_bytes());result.extend_from_slice(&pos.z.to_le_bytes());
        result.extend_from_slice(crate::updater::sha256_hex(&actual).as_bytes());
    }
    while !app.mesh_ready.is_empty(){
        assert!(app.upload_ready(&mut FrameBudget::new([false,true,false],STREAM_EST_FLOOR_MS))>0);
    }
    crate::updater::sha256_hex(&result)
}
fn fixture()->App{
    let mut app=App::build(AudioEngine::silent_for_test);
    // Fixed actual worker pools in both arms: arrival order reproducible,
    // independent of hosted VM CPU count and scheduler contention.
    app.generation=GenerationPool::new(1);
    app.meshing=MeshPool::new(1);
    app.config=Config::default();
    assert_eq!(app.config.preset,GraphicsPreset::Bonito);
    assert_eq!(app.config.radius,6);assert_eq!(app.config.settings().shadow_resolution,1280);
    assert_eq!(app.config.load_budget,8);assert_eq!(app.config.insert_budget,4);
    assert!(app.gfx.is_none());assert!(app.mesh_partial.is_none());
    assert_eq!(app.generation.worker_count(),1);assert_eq!(app.meshing.worker_count(),1);
    app
}
#[test]
#[ignore="isolated App real streaming and new menu save/reopen, no GPU"]
fn cave_stream_real(){
    let mode=usize::from(std::env::var("TECHCRAFT_PERF_CAVE_COLUMN").as_deref()==Ok("1"));
    let seed=0;let first=ChunkPos::new(-28,-17);let far=first.offset(16,0);
    let edit_chunk=first.offset(5,0);
    let(ex,ez)=edit_chunk.origin();let edit=IVec3::new(ex+8,250,ez+8);
    let temp=Temp(std::env::temp_dir().join(format!("tc-cave-stream-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    let worlds=temp.0.join("mundos");let entry=crate::shell::create_world_entry(&worlds,"QA streaming caverna",seed,"criativo").unwrap();
    let mut app=fixture();
    let(x,z)=first.origin();let h=crate::generation::terrain_height(seed,x+8,z+8);
    app.new_game(seed,GameMode::Creative,(x+8,h+2,z+8));
    app.current_world=Some(entry.clone());app.screen=ShellScreen::Playing;
    let start=cave_cache_test_worker_counts();
    let first_frame=settling(&mut app,"initial");
    assert_eq!(app.streamer.active_count(),169);assert!(first_frame.inserts>=144);
    let initial_hash=world_digest(&app);
    let initial_mesh=worker_mesh_digest(&mut app,&[first,first.offset(1,0),edit_chunk]);
    assert!(app.streamer.is_active(edit_chunk));assert_ne!(app.world.get_block(edit),GLOWSTONE);
    app.world.set_block(edit,GLOWSTONE);app.queue_affected(edit);settling(&mut app,"edit");
    center(&mut app,far);let cold=settling(&mut app,"depart");
    assert!(!app.streamer.is_active(first));assert!(!app.world.contains_chunk(first));
    assert!(!app.streamer.is_active(edit_chunk));assert!(app.world.contains_chunk(edit_chunk));
    assert_eq!(app.world.get_block(edit),GLOWSTONE);
    let cold_hash=world_digest(&app);let cold_mesh=worker_mesh_digest(&mut app,&[far,far.offset(1,0)]);
    center(&mut app,first);let returned=settling(&mut app,"return");
    assert!(app.streamer.is_active(first));assert!(app.streamer.is_active(edit_chunk));
    assert_eq!(app.world.get_block(edit),GLOWSTONE);assert!(returned.inserts>0);
    let return_hash=world_digest(&app);
    let return_mesh=worker_mesh_digest(&mut app,&[first,first.offset(1,0),edit_chunk]);
    assert!(app.save_game());
    let saved=fs::read(&entry.save_path).unwrap();
    let saved_hash=crate::updater::sha256_hex(&saved);
    drop(app);
    let mut reopened=fixture();reopened.current_world=Some(entry.clone());
    reopened.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    reopened.screen=ShellScreen::Playing;
    let reopened_frame=settling(&mut reopened,"reopen");
    assert!(reopened_frame.inserts>0);assert_eq!(reopened.world.get_block(edit),GLOWSTONE);
    assert_eq!(fs::read(&entry.save_path).unwrap(),saved);
    let reopen_hash=world_digest(&reopened);
    let reopen_mesh=worker_mesh_digest(&mut reopened,&[first,first.offset(1,0),edit_chunk]);
    let end=cave_cache_test_worker_counts();
    assert!(end[mode]-start[mode]>=first_frame.inserts+cold.inserts+returned.inserts);
    assert_eq!(end[1-mode],start[1-mode]);
    println!("CAVE_APP_IDENTICAL initial={initial_hash} initial_mesh={initial_mesh} departed={cold_hash} departed_mesh={cold_mesh} returned={return_hash} returned_mesh={return_mesh} reopened={reopen_hash} reopened_mesh={reopen_mesh}");
    println!("CAVE_APP_SAVE mode={mode} sha={saved_hash} cold_edit=1 reopened=1 untouched_on_load=1");
    println!("CAVE_APP_DISPATCH mode={mode} async_calls={} other=0 preset=Bonito radius=6 shadows=1280 load_budget=8 insert_budget=4 gen_workers=1 mesh_workers=1",end[mode]-start[mode]);
    println!("CAVE_APP_STREAM_OK mode={mode} actual_workers=1 snapshots=11 cold=1 reopens=1 gpu=0");
}
