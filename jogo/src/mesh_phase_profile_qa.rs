//! QA profiling of actual mesh section phases, no optimization.
use crate::{chunk::ChunkPos,meshing::{ChunkSnapshot,Mesh,Vertex,qa_mesh_snapshot_sections_profile,QaMeshPhaseProfile},world::World};
use std::time::Instant;
fn vbits(a:&Vertex,b:&Vertex)->bool{a.position.map(f32::to_bits)==b.position.map(f32::to_bits)&&a.normal.map(f32::to_bits)==b.normal.map(f32::to_bits)&&a.color.map(f32::to_bits)==b.color.map(f32::to_bits)&&a.uv.map(f32::to_bits)==b.uv.map(f32::to_bits)&&a.tile==b.tile&&a.light.map(f32::to_bits)==b.light.map(f32::to_bits)}
fn compare(a:&[Mesh],b:&[Mesh])->usize{
    assert_eq!(a.len(),b.len());let mut bytes=0;
    for(x,y)in a.iter().zip(b){
        assert!(x.indices==y.indices&&x.transparent_indices==y.transparent_indices&&x.vertices.len()==y.vertices.len()&&x.transparent_vertices.len()==y.transparent_vertices.len());
        assert!(x.vertices.iter().zip(&y.vertices).all(|(a,b)|vbits(a,b))&&x.transparent_vertices.iter().zip(&y.transparent_vertices).all(|(a,b)|vbits(a,b)));
        bytes+=(x.vertices.len()+x.transparent_vertices.len())*std::mem::size_of::<Vertex>()+(x.indices.len()+x.transparent_indices.len())*4;
    }bytes
}
#[test]
#[ignore="actual section mesh phase profile, three pairs natural29"]
fn mesh_phase_profile_natural_29(){
    let(mut w,_,_,late,_,center)=crate::spring_pilot::qa_issue152_app_inputs();
    let missing:Vec<_>=late.into_iter().filter(|(p,_)|!w.contains_chunk(*p)).map(|(_,c)|c.as_ref().clone()).collect();w.insert_chunks_batch(missing);
    let mut positions:Vec<ChunkPos>=w.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    let mut selected=positions.iter().take(25).copied().collect::<Vec<_>>();selected.extend(positions.iter().rev().take(4).copied());
    let ct=Instant::now();let snaps:Vec<_>=selected.iter().map(|p|ChunkSnapshot::capture_world(w.chunk(*p).unwrap(),&w,Some(7))).collect();let capture_ms=ct.elapsed().as_secs_f64()*1000.;
    let run=|profile|{let t=Instant::now();let out:Vec<_>=snaps.iter().map(|s|qa_mesh_snapshot_sections_profile(s,&w.registry,profile)).collect();(t.elapsed().as_secs_f64()*1000.,out)};
    let mut base=0.;let mut profile_ms=0.;let mut sum=QaMeshPhaseProfile::default();let mut bytes=0;
    for rep in 0..3{
        let((bt,a),(pt,b))=if rep%2==0{let a=run(false);let b=run(true);(a,b)}else{let b=run(true);let a=run(false);(a,b)};base+=bt;profile_ms+=pt;
        for((x,_),(y,p))in a.iter().zip(&b){bytes+=compare(x,y);for(i,bin)in p.bins.iter().enumerate(){let q=&mut sum.bins[i];q.sections+=bin.sections;q.skipped+=bin.skipped;q.non_air+=bin.non_air;q.scanned_cells+=bin.scanned_cells;q.setup_ns+=bin.setup_ns;q.mask_ns+=bin.mask_ns;q.merge_ns+=bin.merge_ns;q.shape_ns+=bin.shape_ns;q.total_ns+=bin.total_ns;}}
    }
    let total:u64=sum.bins.iter().map(|b|b.total_ns).sum();let mask:u64=sum.bins.iter().map(|b|b.mask_ns).sum();
    let sparse_mask=sum.bins[1].mask_ns+sum.bins[2].mask_ns;
    assert_eq!(sum.bins.iter().map(|b|b.sections).sum::<usize>(),29*16*3);
    assert!(mask>0&&total>0);
    for (i,b)in sum.bins.iter().enumerate(){println!("MESH_PHASE_BIN bin={i} sections={} skipped={} non_air={} scanned={} setup_ms={:.3} mask_ms={:.3} merge_ms={:.3} shape_ms={:.3} total_ms={:.3}",b.sections,b.skipped,b.non_air,b.scanned_cells,b.setup_ns as f64/1e6,b.mask_ns as f64/1e6,b.merge_ns as f64/1e6,b.shape_ns as f64/1e6,b.total_ns as f64/1e6);}
    println!("MESH_PHASE_PROFILE_OK chunks=29 sections=464 pairs=3 bytes={bytes} capture_ms={capture_ms:.3} baseline_ms={:.3} instrumented_ms={:.3} mask_share_percent={:.2} sparse_mask_share_percent={:.2} exact=1",base/3.,profile_ms/3.,100.*mask as f64/total as f64,100.*sparse_mask as f64/mask as f64);
}
