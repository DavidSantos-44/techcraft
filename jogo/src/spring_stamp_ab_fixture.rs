//! Structural A/B: exact globally unique pinned raw stamps, no hash.
//! Raw baseline and stamped worker use identical World/Streamer states.
use crate::{block::{AIR,STONE,DIRT,WATER,GLOWSTONE},chunk::{Chunk,ChunkPos},world::World,
    math::IVec3,streaming::{ChunkStreamer,StreamConfig},generation::generate_chunk,
    spring_runtime::{Identity,PROVIDER_RECIPE},spring_arrival_txn_qa::{Lane,Stage,CommitProfile,same_raw},
    spring_departure_txn_qa::{DepartureLane,DepartureStage}};
use std::time::{Instant,Duration};
fn identity()->Identity{Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE}}
fn arr_stage(w:&World,s:&ChunkStreamer,target:Chunk,stamped:bool,ms:&mut Vec<f64>)->Stage{
    let mut lane=Lane::Idle;let start=Instant::now();let t=Instant::now();
    assert!(if stamped{lane.submit_stamped(identity(),1,w,s,target)}else{lane.submit(identity(),1,w,s,target)});
    ms.push(t.elapsed().as_secs_f64()*1000.);
    loop{let capture=lane.capturing();let t=Instant::now();lane.advance(w);if capture{ms.push(t.elapsed().as_secs_f64()*1000.);}
        if let Some(stage)=lane.take(){return stage;}assert!(start.elapsed()<Duration::from_secs(25));std::thread::sleep(Duration::from_micros(50));
    }
}
fn dep_stage(w:&World,s:&ChunkStreamer,p:ChunkPos,stamped:bool,ms:&mut Vec<f64>)->DepartureStage{
    let mut lane=DepartureLane::Idle;let start=Instant::now();let t=Instant::now();
    assert!(if stamped{lane.submit_stamped(identity(),1,w,s,p)}else{lane.submit(identity(),1,w,s,p)});
    ms.push(t.elapsed().as_secs_f64()*1000.);
    loop{let capture=lane.capturing();let t=Instant::now();lane.advance(w);if capture{ms.push(t.elapsed().as_secs_f64()*1000.);}
        if let Some(stage)=lane.take(){return stage;}assert!(start.elapsed()<Duration::from_secs(25));std::thread::sleep(Duration::from_micros(50));
    }
}
fn make_world(chunks:&[Chunk])->World{
    let mut w=World::new(0);w.insert_chunks_batch(chunks.to_vec());
    let mut positions:Vec<_>=w.chunks().map(|c|c.pos).collect();positions.sort_unstable();w.relight_positions(&positions);w
}
fn sample(w:&World)->Vec<(ChunkPos,Vec<u8>)>{
    let mut v:Vec<_>=w.chunks().map(|c|(c.pos,c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b).collect())).collect();
    v.sort_by_key(|e|e.0);v
}
fn reference_exact(w:&World){
    let mut reference=World::spring_probe_from_chunks(w.seed,w.chunks().cloned().collect());
    let mut positions:Vec<_>=reference.chunks().map(|c|c.pos).collect();positions.sort_unstable();reference.relight_positions(&positions);
    assert!(sample(w)==sample(&reference));
}
fn equal_world(a:&World,b:&World){
    assert_eq!(a.chunk_count(),b.chunk_count());
    for c in a.chunks(){let d=b.chunk(c.pos).unwrap();assert!(same_raw(c,d));assert!(c.sky_light()==d.sky_light()&&c.block_light()==d.block_light());}
}
fn arr_setup(chunks:&[Chunk],p:ChunkPos)->(World,ChunkStreamer){
    let mut w=make_world(chunks);let mut s=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:2,load_budget:9});
    s.prime_resident_only(&w,p,2);assert!(s.plan(&mut w,p,9).load_requests.contains(&p));assert!(!w.contains_chunk(p));(w,s)
}
fn dep_setup(chunks:&[Chunk],p:ChunkPos)->(World,ChunkStreamer){
    let mut w=make_world(chunks);let mut s=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:0,load_budget:9});
    s.qa_hold_departures();assert_eq!(s.prime_resident_only(&w,p,0),vec![p]);
    s.plan(&mut w,p.offset(-3,0),0);assert_eq!(s.qa_departure_pending(),Some(p));assert!(w.contains_chunk(p));(w,s)
}
fn rank95(v:&[f64])->f64{let mut v=v.to_vec();v.sort_by(f64::total_cmp);v[(v.len()*95).div_ceil(100)-1]}
fn summary(tag:&str,raw:&[CommitProfile],stamp:&[CommitProfile],captures:&[f64],workers:&[f64])->bool{
    let metric=|v:&[CommitProfile],f:fn(&CommitProfile)->f64|rank95(&v.iter().map(f).collect::<Vec<_>>());
    let (a,b)=(metric(raw,|p|p.total_ms),metric(stamp,|p|p.total_ms));
    let capture=rank95(captures);let worker=workers.iter().copied().fold(0.,f64::max);
    let accept=b<=0.5&&capture<=0.5&&worker<=25000.&&b<=a*0.85;
    println!("SPRING_STAMP_AB kind={tag} pairs={} raw_p95_ms={a:.4} stamp_p95_ms={b:.4} raw_validate={:.4} stamp_validate={:.4} raw_release={:.4} stamp_release={:.4} stamp_capture_p95_ms={capture:.4} stamp_worker_max_ms={worker:.4} accept={} exact=1",
        raw.len(),metric(raw,|p|p.validate_ms),metric(stamp,|p|p.validate_ms),metric(raw,|p|p.release_ms),metric(stamp,|p|p.release_ms),u8::from(accept));
    accept
}
#[test]
fn canonical_stamp_arrival_departure_ab(){
    let p=ChunkPos::new(10,2);let mut chunks=Vec::new();
    for dz in -2i32..=2{for dx in -2i32..=2{if dx.abs()+dz.abs()<=2&&(dx!=0||dz!=0){chunks.push(generate_chunk(0,p.offset(dx,dz)));}}}
    let target=generate_chunk(0,p);
    let mut ar=Vec::new();let mut ast=Vec::new();let mut dr=Vec::new();let mut dst=Vec::new();
    let mut ac=Vec::new();let mut aw=Vec::new();let mut dc=Vec::new();let mut dw=Vec::new();
    let mut departed=chunks.clone();departed.push(target.clone());
    for run in 0..10{
        let (mut raw,mut rs)=arr_setup(&chunks,p);let (mut stamped,mut ss)=arr_setup(&chunks,p);
        let run_arr=|w:&mut World,s:&mut ChunkStreamer,stamped:bool,cost:&mut Vec<f64>|{
            let stage=arr_stage(w,s,target.clone(),stamped,cost);let worker=stage.worker_ms;
            let (ok,profile)=stage.commit_profiled(identity(),1,w,s);assert!(ok);(profile,worker)
        };
        let (pa,pb,worker)=if run%2==0{
            let (a,_)=run_arr(&mut raw,&mut rs,false,&mut Vec::new());let (b,w)=run_arr(&mut stamped,&mut ss,true,&mut ac);(a,b,w)
        }else{
            let (b,w)=run_arr(&mut stamped,&mut ss,true,&mut ac);let (a,_)=run_arr(&mut raw,&mut rs,false,&mut Vec::new());(a,b,w)
        };ar.push(pa);ast.push(pb);aw.push(worker);
        assert!(rs.is_active(p)&&ss.is_active(p));equal_world(&raw,&stamped);reference_exact(&stamped);
        let (mut raw,mut rs)=dep_setup(&departed,p);let (mut stamped,mut ss)=dep_setup(&departed,p);
        let run_dep=|w:&mut World,s:&mut ChunkStreamer,stamped:bool,cost:&mut Vec<f64>|{
            let stage=dep_stage(w,s,p,stamped,cost);let worker=stage.worker_ms;
            let (ok,profile)=stage.commit_profiled(identity(),1,w,s);assert!(ok);(profile,worker)
        };
        let (pa,pb,worker)=if run%2==0{
            let (a,_)=run_dep(&mut raw,&mut rs,false,&mut Vec::new());let (b,w)=run_dep(&mut stamped,&mut ss,true,&mut dc);(a,b,w)
        }else{
            let (b,w)=run_dep(&mut stamped,&mut ss,true,&mut dc);let (a,_)=run_dep(&mut raw,&mut rs,false,&mut Vec::new());(a,b,w)
        };dr.push(pa);dst.push(pb);dw.push(worker);
        assert!(!raw.contains_chunk(p)&&!stamped.contains_chunk(p));equal_world(&raw,&stamped);reference_exact(&stamped);
    }
    let a=summary("arrival",&ar,&ast,&ac,&aw);let d=summary("departure",&dr,&dst,&dc,&dw);
    println!("SPRING_STAMP_AB_OK arrival_pairs=10 departure_pairs=10 exact=1 arrival_budget={} departure_budget={} test_only=1",u8::from(a),u8::from(d));
}
#[test]
fn canonical_stamp_stale_metadata_clone_fork_replace_edit_save(){
    let p=ChunkPos::new(0,0);let neighbor=p.offset(1,0);let edge=IVec3::new(16,40,0);
    let mut source=Chunk::new(neighbor);source.set(0,40,0,WATER);
    let target=Chunk::new(p);let mut costs=Vec::new();
    for mode in 0..5{
        let (mut w,mut s)=arr_setup(&[source.clone()],p);
        let stage=arr_stage(&w,&s,target.clone(),true,&mut costs);
        let original_stamp=w.chunk(neighbor).unwrap().qa_get_raw_stamp();assert!(original_stamp.is_some());
        let revision=w.external_light_revision(neighbor);
        match mode{
            0=>{w.set_block_quiet(edge,STONE);assert_ne!(w.chunk(neighbor).unwrap().qa_get_raw_stamp(),original_stamp);}
            1=>{w.ensure_chunk(neighbor).mark_generated_aquifer(0,40,0);assert_ne!(w.chunk(neighbor).unwrap().qa_get_raw_stamp(),original_stamp);}
            2=>{
                let mut left=w.chunk(neighbor).unwrap().clone();let mut right=left.clone();
                left.set(1,40,0,STONE);right.set(1,40,0,DIRT);assert_ne!(left.qa_get_raw_stamp(),right.qa_get_raw_stamp());
                *w.ensure_chunk(neighbor)=right;
            }
            3=>{*w.ensure_chunk(neighbor)=Chunk::new(neighbor);assert!(w.chunk(neighbor).unwrap().qa_get_raw_stamp().is_none());}
            _=>{w.ensure_chunk(neighbor).edited=true;assert_eq!(w.chunk(neighbor).unwrap().qa_get_raw_stamp(),original_stamp);}
        }
        assert_eq!(w.external_light_revision(neighbor),revision);
        let before=sample(&w);assert!(!stage.commit(identity(),1,&mut w,&mut s));
        assert!(!w.contains_chunk(p)&&!s.is_active(p)&&before==sample(&w));
    }
    // Same raw clone replacement (identical pinned stamp) is admissible.
    let (mut w,mut s)=arr_setup(&[source.clone()],p);let stage=arr_stage(&w,&s,target,true,&mut costs);
    let clone=w.chunk(neighbor).unwrap().clone();*w.ensure_chunk(neighbor)=clone;
    assert!(stage.commit(identity(),1,&mut w,&mut s));reference_exact(&w);
    // Same codec bytes, stamp never serialized; re-open starts untracked.
    w.set_block(edge,GLOWSTONE);let bytes=crate::save::world_to_bytes(&w);
    assert!(w.chunk(neighbor).unwrap().qa_pin_raw_stamp().is_some());assert_eq!(bytes,crate::save::world_to_bytes(&w));
    let after=crate::save::world_from_bytes(&bytes).unwrap();assert!(after.chunk(neighbor).unwrap().qa_get_raw_stamp().is_none());assert_eq!(after.get_block(edge),GLOWSTONE);
    // Departure reentry and quiet edit cannot consume stale stamp.
    for edit in [false,true]{
        let mut target=Chunk::new(p);target.set(0,79,0,GLOWSTONE);
        let (mut w,mut s)=dep_setup(&[target,source.clone()],p);let stage=dep_stage(&w,&s,p,true,&mut costs);
        if edit{w.set_block_quiet(IVec3::new(0,79,0),STONE);}else{s.plan(&mut w,p,9);assert!(s.is_active(p));}
        let before=sample(&w);assert!(!stage.commit(identity(),1,&mut w,&mut s));assert!(w.contains_chunk(p)&&before==sample(&w));
    }
    println!("SPRING_STAMP_STALE_OK quiet=1 metadata=1 clone_fork=1 replacement=1 edited=1 exact_clone=1 codec=1 departure_edit=1 departure_reentry=1");
}
